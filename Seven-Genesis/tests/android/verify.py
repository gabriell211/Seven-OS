"""Conferência opcional com Androguard 4.1.3, executada fora da VM."""
from pathlib import Path

from androguard.core.apk import APK
from androguard.core.dex import DEX
from loguru import logger


def check(apk_file):
    apk = APK(str(apk_file))
    if (
        not apk.is_valid_APK()
        or apk.get_package() != "org.seven.genesis"
        or apk.get_min_sdk_version() != "28"
        or apk.get_target_sdk_version() != "37"
    ):
        raise SystemExit("Manifesto inesperado")
    print(apk.get_package(), apk.get_min_sdk_version(), apk.get_target_sdk_version())
    alt = apk_file.name == "normal.apk"
    compressed = apk_file.name == "deflate.apk"
    cls, = DEX(apk.get_dex()).get_classes()
    method, = cls.get_methods()
    if (
        cls.get_name() != ("Lorg/seven/math/Calc;" if alt else "Lorg/seven/genesis/Probe;")
        or method.get_name() != ("calcular" if alt else "run")
        or method.get_descriptor() != "()I"
        or method.get_access_flags() != 9
    ):
        raise SystemExit("Método inesperado")
    print(cls.get_name(), method.get_name(), method.get_descriptor())
    decoded = [(i.get_name(), i.get_output()) for i in method.get_instructions()]
    for name, operands in decoded:
        print(name, operands)
    expected = [
        ("const/16", "v0, 31" if compressed else "v0, 19"),
        ("const/16", "v1, 23"),
        ("add-int", "v0, v0, v1"),
        ("return", "v0"),
    ]
    if apk_file.name == "saida.apk" or compressed:
        expected = [
            ("const-string", 'v0, "Seven"'),
            ("const-string", 'v1, "APK DEFLATE"' if compressed else 'v1, "Ola do APK"'),
            ("invoke-static", "v0, v1, Landroid/util/Log;->i(Ljava/lang/String; Ljava/lang/String;)I"),
        ] + expected
    if alt:
        expected = [
            ("const-string", 'v0, "Seven"'),
            ("const-string", 'v1, "Outro APK"'),
            ("invoke-static", "v0, v1, Landroid/util/Log;->i(Ljava/lang/String; Ljava/lang/String;)I"),
            ("const/4", "v0, 7"), ("const", "v1, 5"),
            ("mul-int", "v0, v0, v1"), ("return", "v0")]
    if decoded != expected:
        raise SystemExit("Código Dalvik inesperado")


if __name__ == "__main__":
    logger.remove()
    check(Path(__file__).with_name("prova.apk"))
    check(Path(__file__).with_name("saida.apk"))
    check(Path(__file__).with_name("normal.apk"))
    check(Path(__file__).with_name("deflate.apk"))
