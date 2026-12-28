"""Minimal binary Android manifest and ABI paths. No executable code."""

from struct import pack
import sys
from zipfile import ZipFile, ZIP_DEFLATED

strings = [b"manifest", b"package", b"org.exemplo.calculadora", b"versionName",
           b"1.2.3", b"http://schemas.android.com/apk/res/android", b"uses-sdk", b"minSdkVersion", b"targetSdkVersion"]
offsets = bytearray()
data = bytearray()
for text in strings:
    offsets.extend(pack("<I", len(data)))
    data.extend(bytes([len(text), len(text)]) + text + b"\0")
data.extend(bytes(-len(data) % 4))
first = 28 + len(offsets)
pool = pack("<HH6I", 1, 28, first + len(data), len(strings), 0, 0x100, first, 0) + offsets + data
none = 0xFFFFFFFF
start = pack("<HH5I6H", 0x102, 16, 76, 1, none, none, 0, 20, 20, 2, 0, 0, 0)
package = pack("<IIIHBBI", none, 1, 2, 8, 0, 3, 2)
version = pack("<IIIHBBI", 5, 3, 4, 8, 0, 3, 4)
end = pack("<HH5I", 0x103, 16, 24, 1, none, none, 0)
for path, abi, minimum in zip(sys.argv[1:], ["x86_64", "arm64-v8a", "x86_64"], [33, 26, 34], strict=True):
    sdk = pack("<HH5I6H", 0x102, 16, 76, 1, none, none, 6, 20, 20, 2, 0, 0, 0)
    sdk += pack("<IIIHBBI", 5, 8, none, 8, 0, 0x10, 36)
    sdk += pack("<IIIHBBI", 5, 7, none, 8, 0, 0x10, minimum)
    sdk += pack("<HH5I", 0x103, 16, 24, 1, none, none, 6)
    body = pool + start + package + version + sdk + end
    with ZipFile(path, "w", compression=ZIP_DEFLATED) as apk:
        apk.writestr("AndroidManifest.xml", pack("<HHI", 3, 8, 8 + len(body)) + body)
        apk.writestr(f"lib/{abi}/libexample.so", b"")
