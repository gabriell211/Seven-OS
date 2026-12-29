#!/usr/bin/python3
"""Exercise the actual shortcut writer in a private desktop directory."""
import ast
from contextlib import suppress
from pathlib import Path
import sys
import tempfile

from gi.repository import GLib

tree = ast.parse(Path(sys.argv[1]).read_text())
helpers = {"updateDesktopFile", "glib_key_file_has_value", "glib_key_file_prepend_string_list",
           "glib_key_file_get_string_list", "prepend_list"}
nodes = [f for f in ast.walk(tree) if isinstance(f, ast.FunctionDef) and f.name in helpers]
assert "updateDesktopFile" in {f.name for f in nodes}
with tempfile.TemporaryDirectory() as root:
    apps = Path(root)
    ns = dict(apps_dir=apps, waydroid_data_icons_dir=apps, system_apps=["com.google.android.gms"],
              GLib=GLib, suppress=suppress)
    exec(compile(ast.Module(body=nodes, type_ignores=[]), "<waydroid>", "exec"), ns)
    def refresh(package):
        ns["updateDesktopFile"](dict(packageName=package, name="Teste",
                                    categories=["android.intent.category.LAUNCHER"]))
    service = "com.google.android.gms"
    icon = apps / ("waydroid." + service + ".desktop")
    refresh(service)
    assert not icon.exists()
    icon.write_text("[Desktop Entry]\nNoDisplay=false\n")
    refresh(service)
    assert not icon.exists()
    refresh("org.example.test")
    assert "waydroid app launch org.example.test" in (apps / "waydroid.org.example.test.desktop").read_text()
    print("SEVEN_GMS_LAUNCHER_EXCLUDED_OK")
