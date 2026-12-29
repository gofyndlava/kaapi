#!/bin/sh
# Apply Kaapi's keyboard-access udev rule now, without a reboot.
udevadm control --reload-rules >/dev/null 2>&1 || true
udevadm trigger --subsystem-match=input --subsystem-match=misc >/dev/null 2>&1 || true
exit 0
