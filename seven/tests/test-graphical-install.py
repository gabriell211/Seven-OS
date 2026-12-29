#!/usr/bin/env python3
"""Keep the installation path independent of a terminal emulator."""
from pathlib import Path
import re

seven = Path(__file__).resolve().parents[1]
desktop = (seven / "package/seven-desktop/files/src/SystemBridge.cpp").read_text()
start = desktop.split("void SystemBridge::startSetup()", 1)[1].split("\n}", 1)[0]
assert 'if (m_session == Session::Install) launch("seven-setup");' in start
dispatch = desktop.split('if (program == "seven-setup") {', 1)[1].split("\n    }", 1)[0]
assert 'startClient(setupProgram, {"--install"})' in dispatch
assert 'setupProgram = QStringLiteral("/usr/bin/seven-setup")' in desktop
setup = seven / "package/seven-setup/files"
service = (setup / "service/seven-installer").read_text()
assert 'stdin=subprocess.PIPE, stdout=subprocess.PIPE' in service and 'stderr=subprocess.PIPE' in service
unit = (setup / "service/seven-installer.service").read_text()
assert "Type=dbus" in unit and "TTYPath=" not in unit and "StandardInput=tty" not in unit
for contents in (dispatch, start, service, unit, *(p.read_text() for p in (setup / "qml").rglob("*.qml"))):
    assert not re.search(r'\b(?:seven-terminal(?:-vte)?|xterm|foot|konsole|gnome-terminal|x-terminal-emulator)\b', contents)
tools = seven / "package/seven-system-tools/files"
assert "ConditionKernelCommandLine=seven.recovery=1" in (tools / "seven-rescue.service").read_text()
assert "ConditionPathExists=/run/seven-root/slot" in (tools / "seven-maintenance.service").read_text()
assert "seven.setup=1 console=tty12 systemd.show_status=false systemd.mask=getty@tty1.service quiet" in (seven / "make-iso.sh").read_text()
print("SEVEN_GRAPHICAL_INSTALL_ONLY_OK")
