"""Offline tests of the same privileged provisioning code, confined to a temporary directory."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import runpy
import tempfile
from types import SimpleNamespace
from unittest.mock import patch
from zipfile import ZipFile

script = Path(__file__).resolve().parents[2] / "package/seven-android/files/runtime/seven-android-prepare"
api = runpy.run_path(str(script))
env = api["prepare"].__globals__


def rejection(expected, action, *args):
    try:
        action(*args)
    except api["Failure"] as exc:
        assert str(exc) == expected
    else:
        raise AssertionError(expected)


def archive(name):
    stream = BytesIO()
    data = (name + " contents").encode()
    with ZipFile(stream, "w") as output:
        output.writestr(name + ".img", data)
    binary = stream.getvalue()
    meta = api["Image"](name, name, len(binary), sha256(binary).hexdigest(), len(data), sha256(data).hexdigest())
    return binary, meta


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    store = root / "store"
    store.mkdir()
    env.update(STORE=store, RUN=root)
    data, system = archive("system")
    other, vendor = archive("vendor")
    env["IMAGES"] = (system, vendor)
    source = root / "source"
    source.write_bytes(data[:-1])
    rejection("hash", api["extract"], source, system, root)
    source.write_bytes(data)
    rejection("hash", api["extract"], source, system._replace(name="../outside"), root)
    rejection("hash", api["extract"], source, system._replace(raw_digest="0" * 64), root)
    assert not (root / "system.img").exists()
    redirect = api["Redirects"]().redirect_request
    for url in ("http://downloads.sourceforge.net/project/test", "https://foreign.invalid/"):
        rejection("network", redirect, None, None, None, None, None, url)
    with patch("shutil.disk_usage", return_value=SimpleNamespace(free=0)):
        rejection("space", api["provision"])
    partial = store / ".seven-staging/system.zip"
    partial.write_bytes(data[:11])
    requests = []

    def reply(request, timeout):
        assert timeout > 0
        start = int(request.headers["Range"].split("=")[1].split("-")[0])
        requests.append(start)
        body = data if request.full_url.endswith("system") else other
        stream = BytesIO(body[start:])
        stream.status = 206
        stream.headers = {"Content-Range": f"bytes {start}-{len(body)-1}/{len(body)}"}
        return stream

    with patch("urllib.request.build_opener", return_value=SimpleNamespace(open=reply)), \
            patch("shutil.disk_usage", return_value=SimpleNamespace(free=8 * 1024**3)):
        api["provision"]()
        api["provision"]()
    assert requests == [11, 0]
    assert not partial.exists()
    disk = store / "images/system.img"
    assert disk.read_bytes() == b"system contents"
    disk.write_bytes(b"preserve")
    rejection("existing", api["provision"])
    assert disk.read_bytes() == b"preserve"
print("Android digest, extraction, redirects, free space, resume and preservation checks passed.")

# Cross-check ownership of preparation, the exact command and the final
# readiness marker without touching a system Waydroid installation.
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    state = root / "state"
    store = root / "store"
    filesystems = root / "filesystems"
    filesystems.write_text("nodev\tbinder\n")
    paths = {"/proc/filesystems": filesystems, "/etc/waydroid-extra/images": root / "foreign"}
    env.update(STATE=state, STORE=store, RUN=root, Path=paths.__getitem__)
    ready = state / ".seven-ready"
    config = state / "waydroid.cfg"
    with patch.dict(env, provision=lambda: None), patch("subprocess.run") as command:
        def initialize(args, check, timeout):
            assert args == ["/usr/bin/waydroid", "init", "-f"] and check and timeout == 120
            assert not ready.exists()
            import configparser
            cfg = configparser.ConfigParser()
            cfg.read(config)
            assert not cfg.getboolean("waydroid", "auto_adb")
            assert not cfg.getboolean("waydroid", "mount_overlays")
            properties = cfg["properties"]
            assert properties["persist.waydroid.multi_windows"] == "true"
            assert properties["service.adb.listen_addrs"].startswith("localfilesystem:")
            cfg["waydroid"]["images_path"] = str(store / "images")
            with config.open("w") as stream:
                cfg.write(stream)
            (state / "rootfs").mkdir()
            (state / "lxc/waydroid").mkdir(parents=True)
            (state / "lxc/waydroid/config").write_text("configured")
            (state / "waydroid_base.prop").write_text("\n".join(f"{k}={v}" for k, v in properties.items()))
            (store / "images").mkdir()
            for image in env["IMAGES"]:
                (store / "images" / (image.name + ".img")).touch()

        state.mkdir()
        config.write_text("preserve")
        rejection("existing", api["prepare"])
        assert config.read_text() == "preserve" and not ready.exists()
        config.unlink()
        command.side_effect = initialize
        api["prepare"]()
        api["prepare"]()
        assert ready.read_text() == "seven-android-1" and command.call_count == 1
print("Android preparation, fixed paths, multi-window settings and idempotence checks passed.")
