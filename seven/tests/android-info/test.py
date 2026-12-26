"""Build APK fixtures locally. No Android tools, network or device required."""

import json
from pathlib import Path
from struct import pack
import subprocess
import sys
import warnings
from zipfile import ZipFile, ZIP_DEFLATED, ZIP_STORED

PROBE = Path(sys.argv[1])
APK = PROBE.parent / "Teste local (á).apk"
NONE = 0xFFFFFFFF
PACKAGE = "org.example.Test_1"
VERSION = "1.4 · prévia"


def axml(package=PACKAGE, version=VERSION, utf8=True, major=0, reference=False):
    strings = ["manifest", "package", package, "versionName", version,
               "versionCode", "versionCodeMajor", "http://schemas.android.com/apk/res/android"]
    offsets = bytearray()
    data = bytearray()

    def length(n):
        return bytes([n]) if n < 128 else pack(">H", n | 0x8000)

    for text in strings:
        offsets += pack("<I", len(data))
        wide = text.encode("utf-16le")
        units = len(wide) // 2
        if utf8:
            encoded = text.encode()
            data += length(units) + length(len(encoded)) + encoded + b"\0"
        else:
            data += pack("<H", units) + wide + b"\0\0"
    data += bytes(-len(data) % 4)
    start = 28 + len(offsets)
    pool = pack("<HH6I", 1, 28, start + len(data), len(strings), 0,
                0x100 if utf8 else 0, start, 0) + offsets + data

    def attribute(ns, name, kind, value):
        return pack("<IIIHBBI", ns, name, value if kind == 3 else NONE, 8, 0, kind, value)

    attrs = attribute(NONE, 1, 3, 2) + attribute(7, 5, 0x10, 42)
    attrs += attribute(7, 3, 1, 0x7F010001) if reference else attribute(7, 3, 3, 4)
    if major:
        attrs += attribute(7, 6, 0x11, major)
    begin = pack("<HH5I6H", 0x102, 16, 36 + len(attrs), 1, NONE, NONE, 0,
                 20, 20, len(attrs) // 20, 0, 0, 0)
    end = pack("<HH5I", 0x103, 16, 24, 1, NONE, NONE, 0)
    body = pool + begin + attrs + end
    return pack("<HHI", 3, 8, len(body) + 8) + body


def write_apk(*manifests, compression=ZIP_DEFLATED):
    with ZipFile(APK, "w", compression=compression) as apk:
        apk.comment = b"Seven OS"
        apk.writestr("lib/x86_64/libfirst.so", b"one")
        for manifest in manifests:
            apk.writestr("AndroidManifest.xml", manifest)
        apk.writestr("lib/x86_64/libsecond.so", b"two")
        apk.writestr("lib/arm64-v8a/libthird.so", b"three")
        apk.writestr("lib/invalid/test/not-an-abi.so", b"")
        apk.writestr("lib/../wrong.so", b"")
        apk.writestr("assets/lib/armeabi/libexample.so", b"")


def inspect(valid, path=APK):
    result = subprocess.run([PROBE, path], capture_output=True, text=True, timeout=5)
    if result.returncode != (0 if valid else 1):
        raise AssertionError((path, result))
    return json.loads(result.stdout) if valid else None


def valid(version=VERSION, code=42):
    actual = inspect(True)
    expected = dict(packageName=PACKAGE, versionCode=str(code), versionName=version,
                    abis=["arm64-v8a", "x86_64"], size=APK.stat().st_size)
    if actual != expected:
        raise AssertionError((actual, expected))


inspect(False)  # Missing file
inspect(False, APK.parent)
manifest = axml()
write_apk(manifest)
valid()
write_apk(axml(utf8=False, major=2), compression=ZIP_STORED)
valid(code=(2 << 32) + 42)
write_apk(axml(reference=True))
valid(version="")
long_version = "á" * 140
write_apk(axml(version=long_version))
valid(version=long_version)

write_apk()
inspect(False)
with warnings.catch_warnings():
    warnings.filterwarnings("ignore", "Duplicate name")
    write_apk(manifest, manifest)
inspect(False)
for package in ["", "single", ".x.y", "org..a", "org.1a", "a.b;", "a.b/", "a.b\n",
                "a.b\0c", "a.b-é", "a.ы", "../foo.apk", "org." + "x" * 252]:
    write_apk(axml(package))
    inspect(False)
for broken in [b"", b"<manifest/>", manifest[:7], manifest[:-1], bytes(4194305),
               axml(version="v1\u202eexe"), axml(version="a" * 1025)]:
    write_apk(broken)
    inspect(False)
for at, patch in [(12, 0), (16, NONE), (36, NONE), (len(manifest) - 24 + 20, 1)]:
    write_apk(manifest[:at] + pack("<I", patch) + manifest[at + 4:])
    inspect(False)
write_apk(manifest, compression=ZIP_STORED)
original = APK.read_bytes()
APK.write_bytes(original.replace(PACKAGE.encode(), PACKAGE.lower().encode()))
inspect(False)  # CRC mismatch even though the replacement name is valid
for cut in [1, len(original) // 2, len(original) - 1]:
    APK.write_bytes(original[:cut])
    inspect(False)
with APK.open("wb") as oversized:
    oversized.truncate(2 * 1024**3 + 1)
inspect(False)
print("APK metadata, AXML bounds, package validation and malformed archive tests passed.")
for filename in sys.argv[2:]:
    print(filename, inspect(True, Path(filename)))
