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
