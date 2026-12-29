"""Generate APK metadata only. The fake package manager runs no Android code."""

from struct import pack
from zipfile import ZipFile, ZIP_DEFLATED


def apk(path, package="org.example.notes", abis=(), minimum=33, code=12):
    strings = [b"manifest", b"package", package.encode(), b"versionCode",
               b"http://schemas.android.com/apk/res/android", b"uses-sdk", b"minSdkVersion"]
    offsets = bytearray()
    data = bytearray()
    for text in strings:
        offsets.extend(pack("<I", len(data)))
        data.extend(bytes([len(text), len(text)]) + text + b"\0")
    data.extend(bytes(-len(data) % 4))
    first = 28 + len(offsets)
    pool = pack("<HH6I", 1, 28, first + len(data), len(strings), 0, 0x100, first, 0) + offsets + data
    none = 0xFFFFFFFF

    def start(name, fields):
        return pack("<HH5I6H", 0x102, 16, 36 + len(fields), 1, none, none, name,
                    20, 20, len(fields) // 20, 0, 0, 0) + fields

    def end(name):
        return pack("<HH5I", 0x103, 16, 24, 1, none, none, name)

    fields = pack("<IIIHBBI", none, 1, 2, 8, 0, 3, 2)
    if code is not None:
        fields += pack("<IIIHBBI", 4, 3, none, 8, 0, 0x10, code)
    sdk = pack("<IIIHBBI", 4, 6, none, 8, 0, 0x10, minimum)
    body = pool + start(0, fields) + start(5, sdk) + end(5) + end(0)
    with ZipFile(path, "w", compression=ZIP_DEFLATED) as archive:
        archive.writestr("AndroidManifest.xml", pack("<HHI", 3, 8, 8 + len(body)) + body)
        for abi in abis:
            archive.writestr(f"lib/{abi}/libexample.so", b"")
    return path


if __name__ == "__main__":
    import sys
    apk(sys.argv[1], abis=["x86_64"])
    apk(sys.argv[2], abis=["arm64-v8a"])
    apk(sys.argv[3], minimum=34)
