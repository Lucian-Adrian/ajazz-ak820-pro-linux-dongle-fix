#!/bin/sh
# Remove everything install.sh put on the system.
set -eu

sudo systemctl stop 'ak820-keepalive@*.service' 2>/dev/null || true
sudo rm -f /usr/local/libexec/ak820-keepalive/ak820-keepalive \
	/etc/systemd/system/ak820-keepalive@.service \
	/etc/udev/rules.d/70-ak820-keepalive.rules
sudo rmdir /usr/local/libexec/ak820-keepalive 2>/dev/null || true
sudo systemctl daemon-reload
sudo udevadm control --reload
echo "uninstalled"
