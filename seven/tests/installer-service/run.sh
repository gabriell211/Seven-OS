#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
python3 -B test_service.py
if command -v dbus-run-session >/dev/null && /usr/bin/python3 -B -c 'import dbus, gi' 2>/dev/null; then
    dbus-run-session -- /usr/bin/python3 -B test_bus.py
    dbus-run-session -- /usr/bin/python3 -B test_bus.py --protected
else
    echo 'Private D-Bus test skipped (requires dbus-run-session, python3-dbus and python3-gi).'
fi
