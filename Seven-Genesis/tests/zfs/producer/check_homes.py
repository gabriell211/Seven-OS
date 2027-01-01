"""Validação externa sem importar o pool. Usar zdb da mesma edição do produtor."""
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile


def verify(folder):
    path = folder.resolve(strict=True)
    image = path / "pessoas.raw"
    if (image.is_symlink() or not image.is_file() or image.stat().st_size != 128 * 1024**2
            or list(path.iterdir()) != [image]):
        raise ValueError("Use apenas o diretório oracle criado por people_checks.py")
    cmd = ["zdb", "-e", "-p", str(path)]
    report = subprocess.run(cmd + ["-bcc", "pessoas"], check=True, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT).stdout
    if "No leaks" not in report:
        raise ValueError("Verifique os mapas de espaço")
    print("OpenZFS confirmou os mapas de espaço.")
    generations = []
    with tempfile.TemporaryDirectory() as tmp:
        for index, file in enumerate(("A.s7", "B.s7")):
            dest = Path(tmp) / file
            subprocess.run(cmd + ["-r", "pessoas", "Contas/" + file, dest], check=True)
            data = dest.read_bytes()
            gen = int.from_bytes(data[8:16], "little")
            if (len(data) != 32768 or data[:8] != b"S7HOME01" or gen % 2 == index
                    or data[32:64] != hashlib.sha256(data[:32] + data[64:]).digest()
                    or data[512:517] != b"SGU1\x02" or data.count(b"projetos") != 2
                    or data.count(b"pessoal") != 1):
                raise ValueError("Conteúdo inesperado no diário de ensaio")
            generations.append(gen)
            print(file, "SHA-256 válido, geração", gen)
    if sorted(generations) != [5, 6]:
        raise ValueError("Gerações divergentes")


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
