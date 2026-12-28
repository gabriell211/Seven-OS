#!/usr/bin/env bash
# Native GTK/WebKit test. Use a regular account with a private X11 display and D-Bus session.
set -Eeuo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
temp="$(mktemp -d)"
trap 'rm -rf -- "$temp"' EXIT
prefix="$temp/prefix"
export HOME="$temp/home" XDG_RUNTIME_DIR="$temp/runtime" LC_ALL=C.UTF-8
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share" XDG_CACHE_HOME="$HOME/.cache"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR"

cmake -S "$root/package/seven-browser/files" -B "$temp/build" -G Ninja \
    -DSEVEN_BROWSER_TESTS=ON -DCMAKE_INSTALL_PREFIX="$prefix"
cmake --build "$temp/build" --parallel "${JOBS:-2}"
ctest --test-dir "$temp/build" --output-on-failure --no-tests=error
cmake --install "$temp/build"
install -Dm644 "$root/package/seven-desktop/files/icons/seven-browser.svg" \
    "$prefix/share/icons/hicolor/scalable/apps/seven-browser.svg"
test -s "$prefix/share/seven-browser/style.css"
test -s "$prefix/share/seven-browser/horizonte.jpg"
"$prefix/bin/seven-browser" --version

export GDK_BACKEND=x11 NO_AT_BRIDGE=1 GSETTINGS_BACKEND=memory LIBGL_ALWAYS_SOFTWARE=1
export WEBKIT_DISABLE_DMABUF_RENDERER=1 XDG_DATA_DIRS="$prefix/share:/usr/local/share:/usr/share"
unset WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS
timeout --kill-after=5s 120s xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' \
    dbus-run-session -- python3 -u - "$prefix/bin/seven-browser" <<'PY'
from configparser import ConfigParser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import sys
from threading import Thread
import time


requests = []


class Page(BaseHTTPRequestHandler):
    def do_GET(self):
        requests.append(self.path)
        origin = f"http://localhost:{self.server.server_port}"
        if self.path.startswith("/redirect-"):
            self.send_response(302)
            self.send_header("Location", origin + "/blocked-via" + self.path)
            self.end_headers()
            return
        if self.path == "/permitted" or self.path.startswith("/blocked"):
            self.send_response(200)
            self.send_header("Content-Type", "application/javascript")
            self.end_headers()
            return
        if self.path not in ("/first", "/second", "/private"):
            self.send_error(404)
            return
        # Synchronous scripts complete or fail before the title appears.
        page = self.path[1:]
        scripts = (f'<script src="{origin}/permitted"></script>' if page == "first" else
                   f'<script src="{origin}/blocked-{page}"></script><script src="/redirect-{page}"></script>')
        html = f"<!doctype html>{scripts}<title>Seven CI {page}</title>".encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(html)))
        self.end_headers()
        self.wfile.write(html)


def xdo(*args):
    return subprocess.check_output(["xdotool", *args], timeout=5, text=True).strip()


def key(shortcut):
    xdo("key", "--clearmodifiers", shortcut)


def window(title, private=False):
    expected = title + " — Seven Browser" + (" · Privada" if private else "")
    deadline = time.monotonic() + 25
    while time.monotonic() < deadline:
        if browser.poll() is not None:
            raise RuntimeError(f"Browser exited early with status {browser.returncode}")
        result = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(browser.pid)],
                                timeout=5, capture_output=True, text=True)
        titles = {}
        for wid in result.stdout.splitlines():
            # A popup or closed private window can disappear during this query.
            try:
                titles[wid] = xdo("getwindowname", wid)
            except subprocess.CalledProcessError:
                continue
            if titles[wid] == expected:
                xdo("windowfocus", "--sync", wid)
                return
        time.sleep(0.1)
    raise TimeoutError(f"Expected {expected!r}, found {titles!r}")


def navigate(port, page):
    key("ctrl+l")
    xdo("type", "--delay", "20", f"http://127.0.0.1:{port}/{page}")
    key("Return")
    window("Seven CI " + page, private=page == "private")


def private_window(port=None):
    key("ctrl+shift+n")
    window("Nova aba", private=True)
    if port:
        navigate(port, "private")
    key("ctrl+w")
    window("Seven CI second" if port else "Nova aba")


browser = subprocess.Popen([sys.argv[1]])
try:
    window("Nova aba")
    probe = subprocess.run(["bwrap", "--unshare-user", "--unshare-pid", "--unshare-net",
                            "--ro-bind", "/", "/", "--proc", "/proc", "--dev", "/dev",
                            "--", "/bin/true"], timeout=10)
    if probe.returncode == 0:
        with ThreadingHTTPServer(("127.0.0.1", 0), Page) as server:
            Thread(target=server.serve_forever, daemon=True).start()
            try:
                navigate(server.server_port, "first")
                if "/permitted" not in requests:
                    raise RuntimeError("The unfiltered localhost test resource was not reachable")
                key("ctrl+shift+g")
                time.sleep(0.3)
                xdo("type", "--delay", "30", "localhost")
                key("Return")
                deadline = time.monotonic() + 5
                profile_file = Path(os.environ["XDG_CONFIG_HOME"]) / "seven-browser" / "perfil.ini"
                while not profile_file.exists() or "domains=localhost;" not in profile_file.read_text():
                    if time.monotonic() > deadline:
                        raise RuntimeError("Seven Guard did not save the domain")
                    time.sleep(0.1)
                key("Escape")
                key("ctrl+t")
                window("Nova aba")
                key("ctrl+Tab")
                window("Seven CI first")
                key("ctrl+Tab")
                window("Nova aba")
                key("ctrl+w")
                window("Seven CI first")
                navigate(server.server_port, "second")
                key("ctrl+d")
                private_window(server.server_port)
                key("ctrl+l")
                xdo("type", "--delay", "20", f"http://localhost:{server.server_port}/blocked-navigation")
                key("Return")
                window("Bloqueado pelo Seven Guard")
                if any(path.startswith("/blocked") for path in requests):
                    raise RuntimeError(f"Seven Guard allowed a blocked request: {requests}")
                if not {"/redirect-second", "/redirect-private"}.issubset(requests):
                    raise RuntimeError(f"Missing redirect coverage: {requests}")
                print("PASS: Seven Guard blocked direct requests, scripts and redirects, including private tabs")
            finally:
                server.shutdown()
    else:
        print("SKIP: sandboxed navigation requires bubblewrap user namespaces")
        key("ctrl+t")
        key("ctrl+w")
        window("Nova aba")
        private_window()

    key("ctrl+w")
    if browser.wait(timeout=10) != 0:
        raise RuntimeError(f"Browser failed on exit with status {browser.returncode}")
    print("PASS: native window, private browsing window and tab shortcuts")
    if probe.returncode == 0:
        profile = ConfigParser(interpolation=None)
        profile.read(Path(os.environ["XDG_CONFIG_HOME"]) / "seven-browser" / "perfil.ini")
        origin = f"http://127.0.0.1:{server.server_port}"
        if profile["favorites"]["uri0"] != origin + "/second":
            raise RuntimeError("Ctrl+D did not save the active URL")
        history = {url for key, url in profile["history"].items() if key.startswith("uri")}
        if history != {origin + "/first", origin + "/second"}:
            raise RuntimeError(f"Expected only non-private visits in history, found {history}")
        print("PASS: sandboxed WebKit navigation, tab switching, bookmarks and private history")
finally:
    if browser.poll() is None:
        browser.kill()
        browser.wait()
PY
