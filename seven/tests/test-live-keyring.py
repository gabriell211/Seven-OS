#!/usr/bin/python3 -I
"""Offline Live keyring test. Run as a regular user with GTK's Gio and dbus-run-session."""
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

PACKAGE = Path(__file__).resolve().parents[1] / "package"
HELPER = PACKAGE / "seven-desktop/files/seven-live-keyring"
MAIL = PACKAGE / "seven-system-tools/files/seven-mail-session"
LIVE = "rdinit=/init rootfstype=ramfs seven.live=1 quiet"


def child(function, *args):
    return [sys.executable, "-I", "-c",
            f"import runpy,sys; runpy.run_path(sys.argv[1])['{function}'](*sys.argv[2:])",
            str(Path(__file__).resolve()), *args]


def start(cmdline):
    # Simulate the kernel boot parameters only in this test's private subprocess.
    from unittest.mock import patch
    main = runpy.run_path(str(HELPER))["main"]
    main.__globals__["DAEMON"] = os.environ["TEST_DAEMON"]
    with patch.object(Path, "read_text", return_value=cmdline):
        main()


def client(action):
    from gi.repository import Gio, GLib
    mail = runpy.run_path(str(MAIL))
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    collection = mail["default_collection"](bus)
    assert collection == mail["ROOT"] + "/collection/login"
    assert not mail["property_value"](bus, collection, mail["COLLECTION"], "Locked")
    mail["prepare_keyring"](bus)

    def call(*args):
        return mail["call"](bus, *args)

    root, service = mail["ROOT"], mail["SERVICE"]
    _, session = call(root, service, "OpenSession", "(sv)", "plain", GLib.Variant("s", ""))
    attrs = {"application": "seven-live-keyring-test"}
    value = b"only a fixture"
    if action == "store":
        properties = {"org.freedesktop.Secret.Item.Label": GLib.Variant("s", "Seven QA"),
                      "org.freedesktop.Secret.Item.Attributes": GLib.Variant("a{ss}", attrs)}
        item, prompt = call(collection, mail["COLLECTION"], "CreateItem", "(a{sv}(oayays)b)",
                            properties, (session, b"", value, "text/plain"), True)
        assert prompt == "/" and item != "/"
    found, locked = call(root, service, "SearchItems", "(a{ss})", attrs)
    assert len(found) == 1 and not locked
    secret = call(found[0], "org.freedesktop.Secret.Item", "GetSecret", "(o)", session)[0]
    assert bytes(secret[2]) == value
    print("CLIENT_OK", action, "unlocked login; Seven Mail ready; no prompt")


def isolated():
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

    def owner():
        return bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                             "NameHasOwner", GLib.Variant("(s)", ("org.freedesktop.secrets",)),
                             None, Gio.DBusCallFlags.NONE, 2000, None).unpack()[0]

    def skip(line):
        subprocess.run(child("start", line), check=True, timeout=5)

    assert not owner()
    for line in ["root=PARTUUID=example rootfstype=apfs", LIVE + " root=PARTUUID=example",
                 LIVE + " seven.data=PARTUUID=example", LIVE + " seven.recovery=1", LIVE + " seven.setup=1",
                 LIVE.replace("seven.live=1", "seven.live=10"), "seven.live=1"]:
        skip(line)
    assert not owner()
    print("INSTALLED_SETUP_RECOVERY_SKIP_OK", flush=True)

    data = Path(os.environ["XDG_DATA_HOME"])
    for folder in [data / "keyrings", Path.home() / ".local/share/keyrings", Path.home() / ".gnome2/keyrings"]:
        folder.mkdir(mode=0o700, parents=True)
        vault = folder / "login.keyring"
        vault.write_text("simulated existing vault")
        previous = vault.stat()
        skip(LIVE)
        assert not owner() and previous == vault.stat() and vault.read_text() == "simulated existing vault"
        vault.unlink()
    print("EXISTING_VAULT_UNTOUCHED", flush=True)

    daemon = subprocess.Popen(child("start", LIVE), stdout=subprocess.DEVNULL)
    try:
        subprocess.run(["gdbus", "wait", "--session", "--timeout", "6", "org.freedesktop.secrets"],
                       timeout=8, check=True)
        assert owner() and daemon.poll() is None
        skip(LIVE)  # Do not replace an active service.
        for action in ["store", "lookup"]:
            subprocess.run(child("client", action), check=True, timeout=8)
        assert not list((data / "keyrings").iterdir())
        runtime = Path(os.environ["XDG_RUNTIME_DIR"])
        assert len(list(runtime.glob("seven-live-*/keyrings/login.keyring"))) == 1
        print("VOLATILE_PRIVATE_VAULT_OK")
    finally:
        daemon.terminate()
        daemon.wait(timeout=5)


if __name__ == "__main__":
    if not os.getuid():
        sys.exit("Run this test as a regular user.")
    with tempfile.TemporaryDirectory(prefix="seven-ring-") as tmp:
        # Never inherit a session address, GUI display or GNOME control socket.
        env = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + tmp + "/none",
               "TEST_DAEMON": os.environ.get("TEST_DAEMON", "/usr/bin/gnome-keyring-daemon")}
        for key in ("HOME", "XDG_RUNTIME_DIR", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_DIRS"):
            env[key] = tmp + "/" + key
            os.mkdir(env[key], 0o700)
        for key in ("LD_LIBRARY_PATH", "GI_TYPELIB_PATH"):
            if key in os.environ:
                env[key] = os.environ[key]
        subprocess.run(["dbus-run-session", "--", *child("isolated")], cwd=tmp, env=env, check=True, timeout=60)
        print("SEVEN_LIVE_KEYRING_OK")
