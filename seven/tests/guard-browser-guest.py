"""Exercise the packaged WebKit extension using the Live VM's real Wayland session."""
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import subprocess
import tempfile
import threading

if (os.getuid() != 1000 or "seven.qa=install" not in Path("/proc/cmdline").read_text().split()
        or Path("/sys/class/dmi/id/product_name").read_text().strip() != "SevenOS-Disposable"):
    raise SystemExit("Only run this test in the isolated installer guest")

# This VM has no external NIC. Bind separate addresses to prove a real resource
# request works before checking that the denied origin receives none.
seen = []
gpc = set()
finished = threading.Event()


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.headers.get("Sec-GPC") == "1":
            gpc.add(self.path)
        seen.append((self.server.server_address[0], self.path))
        if self.path == "/finished":
            finished.set()
        self.send_response(200)
        if self.path == "/test":
            content = (f'<html><script src="http://127.0.0.2:{blocked.server_port}/denied"></script>'
                       f'<script src="http://127.0.0.3:{allowed.server_port}/control"></script>'
                       '<script>fetch("/finished")</script></html>').encode()
            self.send_header("Content-Type", "text/html")
        else:
            content = b"/* Seven */"
            self.send_header("Content-Type", "application/javascript")
        self.send_header("Content-Length", str(len(content)))
        self.end_headers()
        self.wfile.write(content)


def server(ip):
    instance = ThreadingHTTPServer((ip, 0), Handler)
    threading.Thread(target=instance.serve_forever, daemon=True).start()
    return instance


with tempfile.TemporaryDirectory() as home:
    profile = Path(home, ".config/seven-browser")
    profile.mkdir(parents=True)
    profile.joinpath("perfil.ini").write_text("[guard]\ndomains=127.0.0.2;\n")
    blocked = server("127.0.0.2")
    allowed = server("127.0.0.3")
    page = server("127.0.0.1")
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home + "/.config",
               GDK_BACKEND="wayland", XDG_SESSION_TYPE="wayland",
               XDG_RUNTIME_DIR="/run/seven", WAYLAND_DISPLAY="wayland-0")
    env.pop("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS", None)
    url = f"http://127.0.0.1:{page.server_port}/test"
    with subprocess.Popen(["/usr/bin/seven-browser", "--private", url], env=env) as browser:
        try:
            for _ in range(180):
                if finished.wait(1) or browser.poll() is not None:
                    break
            print("WebKit requests", seen, "GPC", sorted(gpc), flush=True)
            if (not finished.is_set() or browser.poll() is not None or
                    "/control" not in gpc or "/finished" not in gpc or
                    ("127.0.0.3", "/control") not in seen or
                    any(addr == "127.0.0.2" for addr, _ in seen)):
                raise RuntimeError("Guard browser check failed")
        finally:
            browser.terminate()
            try:
                browser.wait(8)
            except subprocess.TimeoutExpired:
                browser.kill()
print("SEVEN_GUARD_BROWSER_OK", flush=True)
