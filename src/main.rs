//! ak820-keepalive: keep the Ajazz AK820 Pro 2.4G dongle alive on Linux.
//!
//! The dongle (SONiX 0c45:fdfd, product "2.4G Dongle") has two vendor HID
//! interfaces (usage pages 0xFF60 and 0xFF59) that nothing on Linux opens, so
//! usbhid never polls their interrupt endpoints. The dongle queues status
//! reports there; once they go unread its firmware stalls the radio link after
//! the keyboard sleeps, and only a replug brings it back. Holding the hidraw
//! node open makes usbhid poll it. The data read is discarded.
//!
//! Usage (started per node by udev + systemd, see ak820-keepalive@.service):
//!     ak820-keepalive run /dev/hidrawN

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

const VENDOR_ID: &str = "0c45";
const PRODUCT_ID: &str = "fdfd";
const PRODUCT_NAME: &str = "2.4G Dongle";

/// First five bytes of the two vendor report descriptors:
/// Usage Page (Vendor 0xFF60) / Usage (0x61) and Usage Page (Vendor 0xFF59) / Usage (0x61).
const VENDOR_DESCRIPTORS: [[u8; 5]; 2] = [
    [0x06, 0x60, 0xff, 0x09, 0x61],
    [0x06, 0x59, 0xff, 0x09, 0x61],
];

enum Verdict {
    /// The node is one of the dongle's two vendor interfaces: hold it open.
    Hold,
    /// Some other node (keyboard/mouse interface or a different device): do nothing.
    Skip(String),
}

fn is_vendor_descriptor(desc: &[u8]) -> bool {
    desc.len() >= 5 && VENDOR_DESCRIPTORS.iter().any(|sig| desc[..5] == sig[..])
}

fn read_attr(dir: &Path, name: &str) -> std::io::Result<String> {
    Ok(fs::read_to_string(dir.join(name))?.trim().to_string())
}

/// Decide what to do with `/dev/<name>`. Io errors are returned so the caller can
/// retry: sysfs attributes can lag a moment behind the udev "add" event.
fn classify(name: &str) -> std::io::Result<Verdict> {
    // /sys/class/hidraw/hidrawN/device -> .../<usb-device>/<usb-interface>/<hid-device>
    let hid = fs::canonicalize(format!("/sys/class/hidraw/{name}/device"))?;
    let usb: PathBuf = hid
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| std::io::Error::new(ErrorKind::NotFound, "no usb parent"))?;

    if read_attr(&usb, "idVendor")? != VENDOR_ID || read_attr(&usb, "idProduct")? != PRODUCT_ID {
        return Ok(Verdict::Skip("not a 0c45:fdfd device".into()));
    }
    if read_attr(&usb, "product")? != PRODUCT_NAME {
        return Ok(Verdict::Skip(
            "0c45:fdfd but not the '2.4G Dongle' receiver".into(),
        ));
    }
    if !is_vendor_descriptor(&fs::read(hid.join("report_descriptor"))?) {
        return Ok(Verdict::Skip(
            "keyboard/mouse interface, nothing to keep alive".into(),
        ));
    }
    Ok(Verdict::Hold)
}

fn run(node: &str) -> ExitCode {
    let name = node.rsplit('/').next().unwrap_or(node);

    let mut verdict = None;
    for _ in 0..20 {
        match classify(name) {
            Ok(v) => {
                verdict = Some(v);
                break;
            }
            Err(_) => sleep(Duration::from_millis(250)),
        }
    }
    match verdict {
        Some(Verdict::Hold) => {}
        Some(Verdict::Skip(why)) => {
            eprintln!("{name}: leaving alone ({why})");
            return ExitCode::SUCCESS;
        }
        None => {
            eprintln!("{name}: sysfs entry never became readable, giving up");
            return ExitCode::SUCCESS; // unplugged before we could look
        }
    }

    let mut file = match File::open(node) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{name}: cannot open {node}: {e}");
            return ExitCode::FAILURE;
        }
    };
    eprintln!("{name}: holding vendor interface open");

    // Reports are tiny; log the first few and then at most one per 30 s, so the
    // journal shows the link is alive (e.g. after the keyboard wakes) without noise.
    let mut buf = [0u8; 256];
    let (mut count, mut last_log) = (0u64, Instant::now());
    let result = loop {
        match file.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => {
                count += 1;
                if count <= 8 || last_log.elapsed() >= Duration::from_secs(30) {
                    last_log = Instant::now();
                    let hex: Vec<String> = buf[..n.min(16)]
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    eprintln!("{name}: report #{count} ({n} bytes): {}", hex.join(" "));
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => break Err(e),
        }
    };

    // An unplug mid-read surfaces as EIO/ENODEV before udev removes the node, so
    // give the node a moment to vanish before calling it a real failure.
    for _ in 0..10 {
        if !Path::new(node).exists() {
            eprintln!("{name}: receiver unplugged after {count} reports");
            return ExitCode::SUCCESS;
        }
        if result.is_ok() {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    match result {
        Ok(()) => eprintln!("{name}: read returned EOF after {count} reports"),
        Err(e) => eprintln!("{name}: read failed after {count} reports: {e}"),
    }
    ExitCode::FAILURE // systemd restarts us while the node still exists
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.as_slice() {
        [_, cmd, node] if cmd == "run" && is_hidraw_node(node) => run(node),
        _ => {
            eprintln!("usage: ak820-keepalive run /dev/hidrawN");
            ExitCode::from(2)
        }
    }
}

fn is_hidraw_node(node: &str) -> bool {
    node.strip_prefix("/dev/hidraw").is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::is_vendor_descriptor;

    #[test]
    fn matches_both_vendor_descriptors() {
        assert!(is_vendor_descriptor(&[
            0x06, 0x60, 0xff, 0x09, 0x61, 0xa1, 0x01
        ]));
        assert!(is_vendor_descriptor(&[0x06, 0x59, 0xff, 0x09, 0x61]));
    }

    #[test]
    fn rejects_keyboard_mouse_and_short_descriptors() {
        assert!(!is_vendor_descriptor(&[0x05, 0x01, 0x09, 0x06, 0xa1])); // keyboard
        assert!(!is_vendor_descriptor(&[0x05, 0x01, 0x09, 0x02, 0xa1])); // mouse
        assert!(!is_vendor_descriptor(&[0x05, 0x0c, 0x09, 0x01, 0xa1])); // consumer
        assert!(!is_vendor_descriptor(&[0x06, 0x60, 0xff]));
        assert!(!is_vendor_descriptor(&[]));
    }

    #[test]
    fn requires_an_exact_vendor_signature_at_the_start() {
        for signature in super::VENDOR_DESCRIPTORS {
            for len in 0..signature.len() {
                assert!(!is_vendor_descriptor(&signature[..len]));
            }

            // Every byte matters, including the usage ID and HID item tags.
            for index in 0..signature.len() {
                for bit in 0..8 {
                    let mut changed = signature;
                    changed[index] ^= 1 << bit;
                    assert!(
                        !is_vendor_descriptor(&changed),
                        "accepted altered signature {changed:02x?}"
                    );
                }
            }

            let mut prefixed = vec![0x00];
            prefixed.extend_from_slice(&signature);
            assert!(!is_vendor_descriptor(&prefixed));
        }
    }
}
