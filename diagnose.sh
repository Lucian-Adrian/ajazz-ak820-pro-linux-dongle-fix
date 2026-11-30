#!/bin/sh
# Report whether an Ajazz AK820 Pro 2.4G dongle (0c45:fdfd) is present and
# whether the keepalive service is holding its vendor HID interfaces.
# Read-only. Paste the output into an issue if something looks wrong.
set -u

found=0
for dev in /sys/bus/usb/devices/*; do
	[ -r "$dev/idVendor" ] || continue
	[ "$(cat "$dev/idVendor"):$(cat "$dev/idProduct")" = 0c45:fdfd ] || continue
	found=1
	echo "dongle: $(basename "$dev") product='$(cat "$dev/product" 2>/dev/null)' bcdDevice=$(cat "$dev/bcdDevice" 2>/dev/null) power/control=$(cat "$dev/power/control" 2>/dev/null)"
	real=$(readlink -f "$dev")
	for h in /sys/class/hidraw/hidraw*; do
		[ -e "$h" ] || continue
		[ "$(readlink -f "$h/device/../..")" = "$real" ] || continue
		name=$(basename "$h")
		sig=$(od -An -tx1 -N5 "$h/device/report_descriptor" 2>/dev/null | tr -d ' \n')
		case $sig in
			0660ff0961) kind="vendor 0xFF60 (needs keepalive)" ;;
			0659ff0961) kind="vendor 0xFF59 (needs keepalive)" ;;
			*) kind="keyboard/mouse/consumer (not touched)" ;;
		esac
		state=$(systemctl is-active "ak820-keepalive@$name.service" 2>/dev/null)
		echo "  $name  $kind  service: ${state:-unknown}"
	done
done

if [ "$found" = 0 ]; then
	echo "No 0c45:fdfd dongle found. This project does not apply to your device (check: lsusb)."
	exit 1
fi

echo
if [ -x /usr/local/libexec/ak820-keepalive/ak820-keepalive ]; then
	echo "installed: yes"
else
	echo "installed: no (run ./install.sh)"
fi
echo "Expected when the fix is working: both vendor interfaces show 'service: active'."
