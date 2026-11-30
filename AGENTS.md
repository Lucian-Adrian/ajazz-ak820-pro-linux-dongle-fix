# Agent guide: Ajazz AK820 Pro 2.4G dongle stops working on Linux

Use this if a user reports: "wireless keyboard stops working after it sleeps, replugging the dongle fixes it", on Linux, with an Ajazz AK820 Pro or a `0c45:fdfd` "2.4G Dongle".

## 1. Confirm the device

```sh
lsusb | grep -i 0c45:fdfd          # expect: Microdia 2.4G Dongle
```

No match means this project does not apply.

## 2. Confirm it is this bug and not suspend or battery

- `cat /sys/bus/usb/devices/*/power/control` for the dongle shows `on` (autosuspend off) and the dongle is still listed after the keyboard dies: not an OS-side suspend issue.
- A listener on the dongle's `/dev/input/event*` nodes sees no key events while the keyboard is "dead" and typing on it, but the dongle is still enumerated.
- Replugging the dongle (not the keyboard) restores it.

## 3. Apply the fix

```sh
git clone https://github.com/Lucian-Adrian/ajazz-ak820-pro-linux-dongle-fix
cd ajazz-ak820-pro-linux-dongle-fix
./install.sh      # builds with cargo, installs 3 files with sudo
./diagnose.sh     # both vendor interfaces must show "service: active"
```

`install.sh` runs `sudo`: tell the user before running it. It installs only the three files listed in README.md and `./uninstall.sh` removes them.

## 4. Cause, in one paragraph

The dongle has two vendor HID interfaces (usage pages `0xFF60`, `0xFF59`) that no Linux program opens, so `usbhid` never polls them. The dongle queues status reports there, and when they go unread its firmware stalls the radio link until power-cycled. Holding those `hidraw` nodes open makes the kernel poll them. Windows does this implicitly.

## 5. Alternatives

- Kernel parameter `usbhid.quirks=0x0c45:0xfdfd:0x00000400` plus reboot (affects any device using this generic ID).
- Keyboard: `Fn`+`R` 3 s re-pairs, `Fn`+`Space` 10 s resets. Temporary only.

## Working on this repo

- `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check` must pass.
- No dependencies; keep it std-only.
- The daemon must never touch any node that is not both `0c45:fdfd`, product `2.4G Dongle`, and a vendor descriptor (`06 60 ff 09 61` or `06 59 ff 09 61`).
