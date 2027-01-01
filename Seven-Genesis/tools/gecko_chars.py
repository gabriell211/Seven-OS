#!/usr/bin/env python3
"""Extrai referências HTML das duas tabelas locais do Gecko, sem executar C++."""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
import re
from struct import pack

ROOT = Path(__file__).resolve().parents[1] / "third_party" / "gecko"
# Os avisos de licença ficam no início dos dois arquivos originais.
SOURCES = {
    "nsHtml5NamedCharactersInclude.inc": "fa5bec8eb056c4763a2bb7df9421567e1b417baf7d6c0377993baae8c37a018b",
    "nsHtml5NamedCharacters.cpp": "3417572b8679111ae03d2445db6ac248415d7a8b62e3c7695e27bd1777865c24",
}
MACRO = re.compile(
    r"NAMED_CHARACTER_REFERENCE\(\s*(\d+),\s*"
    r"/\*\s*([A-Za-z])\s+([A-Za-z])\s*\*/\s*"
    r"(0|'[A-Za-z0-9;]'(?:\s*_\s*'[A-Za-z0-9;]')*),\s*"
    r"(\d+),\s*([01]),\s*(0x[0-9a-fA-F]+)\s*_\s*(0|0x[0-9a-fA-F]+)\s*\)"
)


def read(name):
    data = (ROOT / name).read_bytes().replace(b"\r\n", b"\n")
    if sha256(data).hexdigest() != SOURCES[name]:
        raise ValueError(f"Origem alterada, confira o conteúdo de {name}")
    return data.decode("utf-8")


def named(source):
    # O Gecko guarda as duas letras iniciais no comentário e usa o
    # marcador 0, de tamanho zero, para os quatro nomes de duas letras.
    rows = {}
    body = source.split("#define _ ,", 1)[1].split("#undef _", 1)[0]
    pos = 0
    for row in MACRO.finditer(body):
        if body[pos:row.start()].strip():
            raise ValueError(f"Registro HTML inválido após {len(rows)} nomes")
        pos = row.end()
        number, a, b, tail, size, flag, hi, lo = row.groups()
        suffix = "".join(re.findall(r"'(.)'", tail))
        key = a + b + suffix
        pair = (int(hi, 16), int(lo, 16))
        if (int(number) != len(rows) or int(size) != len(suffix)
                or int(flag) != int(tail == "0") or key in rows
                or not re.fullmatch(r"[A-Za-z]{2}[A-Za-z0-9]*;?", key)
                or len(key) > (32 if key.endswith(";") else 6)
                or not 0 < pair[0] <= 0xffff or pair[1] > 0xffff):
            raise ValueError(f"Referência HTML inválida no registro {number}")
        # Um par UTF-16 pode codificar um escalar suplementar ou dois BMP.
        pack("<HH", *pair).decode("utf-16-le", errors="strict")
        rows[key] = pair
    legacy = [key for key in rows if not key.endswith(";")]
    if (body[pos:].strip() or len(rows) != 2231 or list(rows) != sorted(rows)
            or len(legacy) != 106
            or any(rows.get(key + ";") != rows[key] for key in legacy)):
        raise ValueError("Tabela de nomes HTML incompleta ou fora de ordem")
    return rows


def windows(source):
    matches = re.findall(r"\bWINDOWS_1252_DATA\[\]\s*=\s*\{([^{}]+)\};", source)
    if len(matches) != 1:
        raise ValueError("Tabela WINDOWS_1252_DATA ausente ou duplicada")
    values = [v.strip() for v in matches[0].split(",")]
    if len(values) != 32 or not all(re.fullmatch(r"0x[0-9A-Fa-f]{4}", v) for v in values):
        raise ValueError("Tabela Windows-1252 inválida")
    return pack("<32H", *(int(v, 16) for v in values))


def generate():
    rows = named(read("nsHtml5NamedCharactersInclude.inc"))
    table = bytearray(windows(read("nsHtml5NamedCharacters.cpp")))
    names = bytearray()
    for key, pair in rows.items():
        table.extend(pack("<HHH", len(names), *pair))
        names.extend(key.encode("ascii"))
    table.extend(pack("<H", len(names)))
    table.extend(names)
    return table


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out_dir", type=Path, help="OUT_DIR da compilação")
    directory = parser.parse_args().out_dir
    data = generate()
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "gecko_chars.bin").write_bytes(data)
