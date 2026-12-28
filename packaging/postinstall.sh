#!/bin/sh
# lime isn't enabled here: it needs its configuration and passwords first.
if [ -d /run/systemd/system ]; then
    systemctl daemon-reload || true
    systemctl try-restart lime.service || true
fi
