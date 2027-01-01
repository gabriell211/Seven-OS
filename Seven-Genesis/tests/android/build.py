"""Monta quatro APKs de laboratório SevenDroid usando somente a biblioteca padrão."""
import hashlib
import io
from pathlib import Path
from struct import pack, pack_into, unpack_from
import sys
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo
import zlib

NONE = 0xffff_ffff


def words(*values):
    return pack("<" + "I" * len(values), *values)


def align(buf):
    buf.extend(bytes(-len(buf) % 4))


def dex(log, alternate=False, compressed=False):
    # IDs ordenados pelo valor UTF-16. O subconjunto usa somente ASCII.
    probe = b"Lorg/seven/math/Calc;" if alternate else b"Lorg/seven/genesis/Probe;"
    method = b"calcular" if alternate else b"run"
    message = b"Outro APK" if alternate else b"Ola do APK"
    if compressed:
        message = b"APK DEFLATE"
    obj = b"Ljava/lang/Object;"
    types = [b"I", obj, probe]
    literals = [method]
    if log:
        types += [b"Landroid/util/Log;", b"Ljava/lang/String;"]
        literals += [b"ILL", b"i", b"Seven", message]
    types.sort()
    strings = sorted(types + literals)
    n_methods = 2 if log else 1
    types_off = 0x70 + 4 * len(strings)
    proto_off = types_off + 4 * len(types)
    method_off = proto_off + n_methods * 12
    defs_off = method_off + n_methods * 8
    data_off = defs_off + 32
    entries = [
        (0, 1, 0), (1, len(strings), 0x70), (2, len(types), types_off),
        (3, n_methods, proto_off), (5, n_methods, method_off), (6, 1, defs_off),
        (0x2002, len(strings), data_off),
    ]
    data = bytearray(data_off)
    for i, value in enumerate(strings):
        pack_into("<I", data, 0x70 + i * 4, len(data))
        data.extend(bytes([len(value)]) + value + b"\x00")
    align(data)
    data[types_off:proto_off] = words(*(strings.index(t) for t in types))
    protos = words(strings.index(b"I"), 0, 0)
    methods = b""
    insns = []
    if log:
        # android.util.Log.i(String, String) devolve um inteiro que descartamos.
        entries.append((0x1001, 1, len(data)))
        protos += words(strings.index(b"ILL"), 0, len(data))
        string_type = types.index(b"Ljava/lang/String;")
        data.extend(pack("<IHH", 2, string_type, string_type))
        methods += pack("<HHI", types.index(b"Landroid/util/Log;"), 1, strings.index(b"i"))
        insns += [0x1a, strings.index(b"Seven"), 0x11a, strings.index(message),
                  0x2071, 0, 0x10]
    methods += pack("<HHI", types.index(probe), 0, strings.index(method))
    data[proto_off:method_off] = protos
    data[method_off:defs_off] = methods
    code_off = len(data)
    if alternate:
        # const/4 v0,7; const v1,5; mul-int v0,v0,v1; return v0
        insns += [0x7012, 0x114, 5, 0, 0x92, 0x100, 0x0f]
    else:
        insns += [0x13, 31 if compressed else 19, 0x113, 23, 0x90, 0x100, 0x0f]
    data.extend(pack("<HHHHII", 2, 0, 2 if log else 0, 0, 0, len(insns)))
    data.extend(pack("<" + "H" * len(insns), *insns))
    class_off = len(data)
    assert 128 <= code_off < 16384
    data.extend(bytes([0, 0, 1, 0, n_methods-1, 9, (code_off & 127) | 128, code_off >> 7]))
    align(data)
    map_off = len(data)
    entries += [(0x2001, 1, code_off), (0x2000, 1, class_off), (0x1000, 1, map_off)]
    data.extend(words(len(entries)))
    for entry in entries:
        data.extend(pack("<HxxII", *entry))
    data[:8] = b"dex\n039\x00"
    data[32:0x70] = words(len(data), 0x70, 0x12345678, 0, 0, map_off,
                            len(strings), 0x70, len(types), types_off,
                            n_methods, proto_off, 0, 0, n_methods, method_off,
                            1, defs_off, len(data) - data_off, data_off)
    data[defs_off:data_off] = words(types.index(probe), 1, types.index(obj), 0,
                                    NONE, 0, class_off, 0)
    data[12:32] = hashlib.sha1(data[32:]).digest()
    pack_into("<I", data, 8, zlib.adler32(data[12:]))
    return bytes(data)


def xml():
    # XML binário Android. Índices da tabela em ordem de utilização.
    pool = bytearray()
    offsets = bytearray()
    strings = [
        b"minSdkVersion", b"targetSdkVersion", b"android",
        b"http://schemas.android.com/apk/res/android", b"manifest", b"package",
        b"org.seven.genesis", b"uses-sdk", b"application",
    ]
    for name in strings:
        offsets.extend(words(len(pool)))
        pool.extend(bytes([len(name)] * 2) + name + b"\0")
    align(pool)
    origin = 28 + len(offsets)
    body = bytearray(pack("<HHI", 1, 28, origin + len(pool)))
    body.extend(words(len(strings), 0, 0x100, origin, 0) + offsets + pool)
    body.extend(pack("<HHI", 0x180, 8, 16) + words(0x0101020c, 0x01010270))
    body.extend(pack("<HHI", 0x100, 16, 24) + words(1, NONE, 2, 3))

    def start(name, attr=b""):
        body.extend(pack("<HHI", 0x102, 16, 36 + len(attr)))
        body.extend(words(1, NONE, NONE, name))
        body.extend(pack("<6H", 20, 20, len(attr) // 20, 0, 0, 0) + attr)

    def end(name):
        body.extend(pack("<HHI", 0x103, 16, 24) + words(1, NONE, NONE, name))

    def sdk(name, value):
        return words(3, name, NONE) + pack("<HBBI", 8, 0, 0x10, value)

    start(4, words(NONE, 5, 6) + pack("<HBBI", 8, 0, 3, 6))
    start(7, sdk(0, 28) + sdk(1, 37))
    end(7)
    start(8)
    end(8)
    end(4)
    body.extend(pack("<HHI", 0x101, 16, 24) + words(1, NONE, 2, 3))
    return pack("<HHI", 3, 8, len(body) + 8) + body


def build(log, alternate=False, compressed=False):
    dest = io.BytesIO()
    with ZipFile(dest, "w") as apk:
        for name, data in [("AndroidManifest.xml", xml()), ("classes.dex", dex(log, alternate, compressed))]:
            info = ZipInfo(name)
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            pad = -(dest.tell() + 30 + len(name)) % 4
            if pad:
                info.extra = pack("<HH", 0xbeef, pad) + bytes(pad)
            info.compress_type = ZIP_DEFLATED if compressed else ZIP_STORED
            apk.writestr(info, data)
    with ZipFile(dest) as apk:
        assert apk.testzip() is None
        data = apk.read("classes.dex")
        assert unpack_from("<I", data, 8)[0] == zlib.adler32(data[12:])
        assert data[12:32] == hashlib.sha1(data[32:]).digest()
    return dest.getvalue()


if __name__ == "__main__":
    for name, log in (("prova.apk", False), ("saida.apk", True), ("normal.apk", True), ("deflate.apk", True)):
        output = Path(__file__).with_name(name)
        contents = build(log, name == "normal.apk", name == "deflate.apk")
        if sys.argv[1:] == ["--check"]:
            if output.read_bytes() != contents:
                raise SystemExit(f"{name} não confere com os fontes")
        elif not sys.argv[1:]:
            output.write_bytes(contents)
        else:
            raise SystemExit("Uso: python3 tests/android/build.py [--check]")
        print(hashlib.sha256(contents).hexdigest(), output.name)
