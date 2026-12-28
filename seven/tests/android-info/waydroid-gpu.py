"""Test the staged Waydroid GPU selector without requiring GPU or Binder devices.

Run with the path to usr/lib/waydroid/tools/helpers/gpu.py after applying the
Waydroid patches. Only that module is loaded, with entirely fake sysfs inputs.
"""
from io import BytesIO
from pathlib import Path
import runpy
import sys
from types import ModuleType, SimpleNamespace
from unittest.mock import patch


def select(cards, explicit=None):
    nodes = {f"renderD{i + 128}": card for i, card in enumerate(cards)}
    tools = ModuleType("tools")
    tools.config = SimpleNamespace(load=lambda args: {"waydroid": {"drm_device": explicit}})
    tools.helpers = ModuleType("tools.helpers")
    tools.helpers.props = ModuleType("tools.helpers.props")
    modules = {"tools": tools, "tools.helpers": tools.helpers, "tools.helpers.props": tools.helpers.props}
    with patch.dict(sys.modules, modules):
        gpu = runpy.run_path(sys.argv[1])

    def matches(pattern):
        if pattern == "/dev/dri/renderD*":
            return ["/dev/dri/" + name for name in nodes]
        if pattern.endswith("/virtio*/features"):
            return [pattern.replace("virtio*", "virtio0")]
        return []

    def read(path, mode):
        assert mode == "rb"
        _, driver, bits = nodes[Path(path).parts[4]]
        if bits is None or ("virtio0" in path) != (driver == "virtio-pci"):
            raise FileNotFoundError(path)
        return BytesIO(bits)

    def driver(args, dev):
        return nodes[dev][1]

    with patch.dict(gpu["getDriNode"].__globals__, {"getKernelDriver": driver}), \
            patch("glob.glob", matches), patch("builtins.open", read), patch("os.path.exists", return_value=True):
        return gpu["getDriNode"](None)[0]


two_d = ("qemu", "virtio-pci", b"010000000000000000000000000011001")
three_d = ("virgl", "virtio-pci", b"1100")
intel = ("intel", "i915", None)
assert select([]) == ""
assert select([two_d]) == ""
assert select([("virtio", "virtio_gpu", b"0")]) == ""
assert select([three_d]) == "/dev/dri/renderD128"
assert select([two_d, intel]) == "/dev/dri/renderD129"
assert select([("unknown", "virtio-pci", None)]) == "/dev/dri/renderD128"
assert select([two_d], explicit="/dev/dri/renderD128") == "/dev/dri/renderD128"
print("Waydroid virtual 2D, VirGL, native acceleration and explicit DRM selection passed.")
