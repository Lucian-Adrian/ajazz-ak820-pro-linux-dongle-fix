#!/bin/sh
# Build ak820-keepalive as the current user and install it with sudo.
# Needs: cargo (https://rustup.rs), systemd, udev. Undo with ./uninstall.sh.
set -eu
cd "$(dirname "$0")"

BIN=/usr/local/libexec/ak820-keepalive/ak820-keepalive
UNIT=/etc/systemd/system/ak820-keepalive@.service
RULE=/etc/udev/rules.d/70-ak820-keepalive.rules

command -v cargo >/dev/null || { echo "cargo not found: install Rust from https://rustup.rs" >&2; exit 1; }

cargo test --release --quiet
cargo build --release --quiet
sudo install -D -m 755 target/release/ak820-keepalive "$BIN"
sudo install -m 644 ak820-keepalive@.service "$UNIT"
sudo install -m 644 70-ak820-keepalive.rules "$RULE"
# On SELinux systems (Fedora, Bazzite) give the new files their default labels.
if command -v restorecon >/dev/null; then
	sudo restorecon -R "$(dirname "$BIN")" "$UNIT" "$RULE" || true
fi
sudo systemctl daemon-reload
sudo udevadm control --reload
# Re-fire "add" for an already-plugged-in dongle so it starts without a replug.
for h in /sys/class/hidraw/hidraw*; do
	[ -e "$h" ] || continue
	usb=$(readlink -f "$h/device/../..")
	[ "$(cat "$usb/idVendor" 2>/dev/null):$(cat "$usb/idProduct" 2>/dev/null)" = 0c45:fdfd ] && sudo udevadm trigger --action=add "$h"
done
sudo udevadm settle || true
echo "installed; run ./diagnose.sh to check"
