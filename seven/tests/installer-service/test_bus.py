# SPDX-License-Identifier: MIT
"""Run under dbus-run-session. Substitute the destructive operations, never the bus."""

import json
import os
import subprocess
import sys
import time
from types import SimpleNamespace

import dbus
from dbus.mainloop.glib import DBusGMainLoop
from test_service import CONFIRM, DIGEST, DISK, SEQ, SIZE, service


encrypted = "--protected" in sys.argv


def start_service():
    DBusGMainLoop(set_as_default=True)
    service.pwd = SimpleNamespace(getpwnam=lambda user: SimpleNamespace(pw_uid=os.getuid()))
    service.live = lambda: True
    service.protected = lambda: encrypted
    fields = {"encryption": "luks2"} if encrypted else {}
    service.probe = lambda: ({**fields, "layout": "apfs", "size": SIZE, "disks": [
        {"path": DISK, "seq": SEQ, "reason": ""}
    ]}, ("mock-media", (), (), DIGEST))

    def fake_query(*args):
        assert args == ("/usr/bin/systemctl", "--no-block", "reboot")
        return ""

    def fake_process(command, **kwargs):
        if encrypted:
            fd, = kwargs["pass_fds"]
            assert command == [service.HELPER, "--progress-encrypted", DISK, SEQ, str(fd)]
            assert os.pread(fd, 129, 0) == b"synthetic123"
        else:
            assert command == [service.HELPER, "--progress", DISK, SEQ]
        assert kwargs["env"]["SEVEN_EXPECTED_SHA256"] == DIGEST
        code = """
import sys, time
assert sys.stdin.readline().rstrip() == sys.argv[1]
print("SEVEN_PROGRESS write", flush=True)
time.sleep(.1)
print("1048576 bytes copied", file=sys.stderr, flush=True)
time.sleep(.7)
print("SEVEN_PROGRESS sync", flush=True)
print("SEVEN_PROGRESS done", flush=True)
"""
        return subprocess.Popen([sys.executable, "-I", "-c", code, CONFIRM], **kwargs)

    service.subprocess = SimpleNamespace(Popen=fake_process, PIPE=subprocess.PIPE)
    service.query = fake_query
    service.serve(dbus.SessionBus())


def interface(connection):
    return dbus.Interface(connection.get_object(service.NAME, service.OBJECT), service.NAME)


def test_calls():
    first = dbus.SessionBus(private=True)
    second = dbus.SessionBus(private=True)
    for _ in range(100):
        if first.name_has_owner(service.NAME):
            break
        time.sleep(.05)
    assert first.name_has_owner(service.NAME)
    a, b = interface(first), interface(second)
    assert json.loads(a.Status())["stage"] == "idle"
    assert "error" in json.loads(b.Reboot())
    assert json.loads(a.Inspect())["layout"] == "apfs"
    assert json.loads(b.Start(DISK, SEQ, CONFIRM))["stage"] == "failed"
    if encrypted:
        assert json.loads(a.Start(DISK, SEQ, CONFIRM))["stage"] == "failed"
        assert json.loads(a.Inspect())["encryption"] == "luks2"
        read, write = os.pipe()
        os.write(write, b"synthetic123")
        os.close(write)
        try:
            result = a.StartEncrypted(DISK, SEQ, CONFIRM, dbus.types.UnixFd(read))
            assert json.loads(result)["stage"] == "verify", result
        finally:
            os.close(read)
    else:
        assert json.loads(a.Start(DISK, SEQ, CONFIRM))["stage"] == "verify"
    first.close()
    assert json.loads(b.Start(DISK, SEQ, CONFIRM))["stage"] == "failed"
    saw_write = False
    for _ in range(100):
        state = json.loads(b.Status())
        if state["stage"] == "done":
            break
        assert state["stage"] != "failed", state
        saw_write |= state["stage"] == "write" and state["written"] == 1048576
        time.sleep(.03)
    assert saw_write and state == service.status("done", DISK, SIZE, SIZE), state
    assert json.loads(b.Reboot()) == {"stage": "done"}
    second.close()
    print("Private D-Bus installation test passed")


if __name__ == "__main__":
    if "--service" in sys.argv:
        start_service()
    else:
        with subprocess.Popen([sys.executable, "-B", __file__, "--service", *sys.argv[1:]]) as child:
            try:
                test_calls()
            finally:
                child.terminate()
