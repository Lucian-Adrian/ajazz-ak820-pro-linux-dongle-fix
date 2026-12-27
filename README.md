# Ajazz AK820 Pro on Linux: fix the 2.4G dongle that stops working after the keyboard sleeps

[![CI](https://github.com/Lucian-Adrian/ajazz-ak820-pro-linux-dongle-fix/actions/workflows/ci.yml/badge.svg)](https://github.com/Lucian-Adrian/ajazz-ak820-pro-linux-dongle-fix/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Symptom:** you use an **Ajazz AK820 Pro** (or another keyboard with the same SONiX/Microdia `0c45:fdfd` "2.4G Dongle") on Linux. After a few minutes idle the keyboard falls asleep and **never wakes up**: keypresses do nothing, while the mouse, monitor and everything else keep working. The only cure is unplugging and replugging the dongle (or rebooting).

**Fix:** `ak820-keepalive`, a tiny Rust daemon that keeps the dongle's two unused vendor HID interfaces open so the kernel keeps reading them. Install it once; it starts automatically whenever the dongle is plugged in. No kernel parameters, no reboot, no kernel module.

```sh
git clone https://github.com/Lucian-Adrian/ajazz-ak820-pro-linux-dongle-fix
cd ajazz-ak820-pro-linux-dongle-fix
./install.sh            # needs cargo (https://rustup.rs) and sudo
./diagnose.sh           # shows whether the fix is active
```

If you do not have cargo: `sudo dnf install cargo` (Fedora), `sudo apt install cargo` (Debian, Ubuntu), `sudo pacman -S rust` (Arch), or use [rustup](https://rustup.rs).

Remove it with `./uninstall.sh`.

## Is this your problem?

All of these are true:

- `lsusb` lists `0c45:fdfd Microdia 2.4G Dongle`.
- The keyboard works after plugging in or rebooting, then stops after idling. The dongle is still listed in `lsusb`, `xinput` and `libinput list-devices`, and there are no errors in `dmesg`.
- It is **not** a low battery, a power-switch issue, USB autosuspend or system suspend. The dongle's `power/control` is `on` and the rest of the system stays awake.
- Replugging the dongle fixes it at once.

Run `./diagnose.sh` to check the first point and see whether the fix is running.

## Why it happens

The dongle exposes five HID interfaces. Three are the keyboard, mouse and consumer-control/system-control interfaces. The other two are vendor interfaces (usage pages `0xFF60` and `0xFF59`) with no keyboard function. Nothing on Linux opens them, and the kernel's `usbhid` driver only polls an interface while some program has it open.

The dongle queues status reports on those interfaces (for example `55 fc 04 ...`). When they are never read, the dongle's firmware stalls the radio link, typically after the keyboard has slept, and only a power cycle restarts it. Windows reads every HID interface continuously, so it does not happen there.

This root cause was first documented by [druby-luke/ak820-dongle-linux-fix](https://github.com/druby-luke/ak820-dongle-linux-fix), which uses a shell script. This project is an independent Rust implementation of the same idea.

## What this project installs

| File | Purpose |
|---|---|
| `/usr/local/libexec/ak820-keepalive/ak820-keepalive` | the daemon (about 300 KB) |
| `/etc/udev/rules.d/70-ak820-keepalive.rules` | starts one service per `hidraw` node of the dongle |
| `/etc/systemd/system/ak820-keepalive@.service` | runs the daemon sandboxed: no network, no capabilities, read-only access to one device node |

How it decides what to touch: the daemon opens a node only if the USB IDs are `0c45:fdfd`, the product string is exactly `2.4G Dongle`, **and** the node's HID report descriptor starts with the vendor usage page `0xFF60` or `0xFF59`. Keyboard, mouse and other devices' nodes are left alone and their services exit immediately by design. It exits cleanly when the dongle is unplugged and starts again on replug, including when the dongle moves to a different USB port.

Check it any time:

```sh
systemctl list-units 'ak820-keepalive@*'     # two services stay "running", the rest exit by design
journalctl -u 'ak820-keepalive@*' -b         # "holding vendor interface open", plus a sample of reports
```

## Developed and run on

- Debian 13, kernel 6.12, Ajazz AK820 Pro with its 2.4G receiver `0c45:fdfd` (`bcdDevice 1.38`), systemd and udev.

Other distros use the same kernel interfaces (`hidraw`, udev, systemd) and should work. If you try it on another distro, kernel or Ajazz model, please open an issue with the output of `./diagnose.sh`.

## Alternatives

- The same effect from a kernel parameter: add `usbhid.quirks=0x0c45:0xfdfd:0x00000400` (`HID_QUIRK_ALWAYS_POLL`) to your kernel command line and reboot. It matches on USB ID only, so it also affects any other device that reuses this generic SONiX ID.
- On the keyboard itself, `Fn`+`R` held for 3 s re-pairs the dongle and `Fn`+`Space` held for 10 s resets the keyboard. This revives the link once but does not prevent it from stalling again.
- Plug the dongle into a USB 2.0 port or an extension cable near the keyboard to reduce radio dropouts. This helps with range but is a different problem from the stall described above.

## Building and testing

```sh
cargo test      # unit tests for descriptor matching and CLI integration tests
cargo build --release
```

There are no dependencies beyond the Rust standard library.

## For AI agents and scripts

See [AGENTS.md](AGENTS.md) and [llms.txt](llms.txt) for a short diagnostic procedure and exact commands.

## Keywords

Ajazz AK820 Pro, AK820, Linux, 2.4G wireless dongle, keyboard stops working after sleep, keyboard not waking up, dongle needs replug, SONiX, Microdia, `0c45:fdfd`, usbhid, hidraw, udev, systemd, Debian, Ubuntu, Fedora, Arch, CachyOS, Bazzite.

## License

MIT, see [LICENSE](LICENSE).
