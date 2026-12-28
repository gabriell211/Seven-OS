"""Packet checks for test-guard-qemu.sh. All firewall changes stay in the guest."""

import json
import os
from pathlib import Path
import runpy
import socket
import subprocess
import time
from unittest.mock import patch

if ("seven.guardtest=1" not in Path("/proc/cmdline").read_text().split()
        or Path("/proc/1/comm").read_text().strip() != "systemd"
        or not Path("/run/netns/peer").is_file() or not __debug__):
    raise SystemExit("Run test-guard-qemu.sh to start a disposable test VM")

LOCAL = os.open("/proc/self/ns/net", os.O_RDONLY)
PEER = os.open("/run/netns/peer", os.O_RDONLY)
HOSTS = {4: {"in": "192.0.2.1", "out": "192.0.2.2", "loop": "127.0.0.1"},
         6: {"in": "2001:db8:1::1", "out": "2001:db8:1::2", "loop": "::1"}}


def endpoint(namespace, version, udp, uid=0):
    # A socket keeps its original namespace after the caller switches back.
    os.setns(namespace)
    try:
        os.seteuid(uid)
        family = socket.AF_INET if version == 4 else socket.AF_INET6
        sock = socket.socket(family, socket.SOCK_DGRAM if udp else socket.SOCK_STREAM)
        sock.settimeout(1)
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        return sock
    finally:
        os.seteuid(0)
        os.setns(LOCAL)


def check(version, direction, port, expected, udp=False, uid=0):
    address = (HOSTS[version][direction], port)
    with (endpoint(PEER if direction == "out" else LOCAL, version, udp) as server,
          endpoint(PEER if direction == "in" else LOCAL, version, udp, uid) as client):
        server.bind(address)
        if not udp:
            server.listen()
        try:
            client.connect(address)
            client.sendall(b"probe")
            if udp:
                packet, source = server.recvfrom(10)
                assert packet == b"probe"
                server.sendto(b"ok", source)
            else:
                with server.accept()[0] as connection:
                    connection.settimeout(1)
                    assert connection.recv(5, socket.MSG_WAITALL) == b"probe"
                    connection.sendall(b"ok")
            assert client.recv(2) == b"ok"
            allowed = True
        except (TimeoutError, PermissionError):
            allowed = False
    print(f"IPv{version} {direction} {'udp' if udp else 'tcp'}/{port} {'ALLOW' if allowed else 'DROP'}")
    assert allowed == expected


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def guard(*args):
    state = json.loads(run("/usr/bin/seven-guard", *args))
    assert state["active"]
    assert state["dropped"] == sum(state["drops"].values())
    return state


def test_automation():
    # Supply a synthetic NM connection, while applying real IPv4/IPv6 tables.
    # No D-Bus or external device is required in this isolated test image.
    uid = "b48a9c11-2e18-4492-92df-6fae4e52e67b"
    link = [{"uuid": uid, "name": "Lab", "device": "seven0"}]
    execute = runpy.run_path("/usr/bin/seven-guard")["execute"]
    allow = "allow in tcp 8080 192.0.2.0/24"
    with patch.dict(execute.__globals__, connections=lambda: link, monitoring=lambda: True):
        execute("rule", allow)
        assert execute("mode", "auto")["active"]
        check(4, "in", 8080, False)
        check(6, "out", 443, True)
        check(4, "out", 18602, False)
        assert execute("profile", uid + " standard")["links"] == {"seven0": "standard"}
        check(4, "in", 8080, True)
        check(6, "out", 18602, True)
        link[0]["uuid"] = "669dcf3a-e25b-4d05-81ea-6a356fd1ad31"
        assert execute("sweep")["links"] == {}
        check(4, "in", 8080, False)
        check(6, "out", 18602, False)
        link[0]["uuid"] = uid
        execute("profile", uid + " offline")
        check(6, "out", 443, False)
        check(4, "loop", 443, True)
        execute("profile", uid + " web")
        execute("mode", "standard")
        execute("remove", allow)

    guard("deny-user", "1000")
    for version in (4, 6):
        check(version, "out", 443, False, uid=1000)
        check(version, "out", 443, True)
        check(version, "loop", 443, True, uid=1000)
    guard("unblock-user", "1000")
    check(6, "out", 443, True, uid=1000)

    run("systemctl", "start", "seven-guard-watch.service")
    for _ in range(10):
        if guard("status")["monitoring"]:
            break
        time.sleep(.5)
    assert guard("temporary", "10 " + allow)["temporary"][allow]
    check(4, "in", 8080, True)
    # Check packet delivery BEFORE asking for status: only the worker can have
    # removed this rule. Allow some scheduling slack for software emulation.
    time.sleep(15)
    check(4, "in", 8080, False)
    status = guard("status")
    assert not status["temporary"] and allow not in status["rules"]
    assert any(e["operation"] == "expire" and e["value"] == allow for e in status["events"])
    guard("temporary", "600 " + allow)
    check(4, "in", 8080, True)
    run("systemctl", "stop", "seven-guard-watch.service")
    check(4, "in", 8080, False)
    assert not guard("status")["monitoring"]
    print("PASS: automatic connection profiles, UID filtering, timer and audit")


def main():
    tables = ("iptables-legacy", "ip6tables-legacy")
    for version, tool in zip((4, 6), tables):
        run(tool, "-N", "EXTERNAL")
        run(tool, "-A", "OUTPUT", "-j", "EXTERNAL")
        check(version, "in", 8080, True)
        check(version, "out", 123, True, udp=True)
    run("systemctl", "start", "seven-guard.service")
    assert guard("apply")["mode"] == "standard"
    for version in (4, 6):
        check(version, "in", 8080, False)
        check(version, "out", 18602, True)
    assert guard("status")["drops"]["INPUT"] >= 2
    allow = "allow in tcp 8080 192.0.2.0/24"
    deny = "deny in tcp 8080 *"
    block = "deny out udp 123 *"
    tls = "deny out tcp 443 2001:db8:1::/64 seven0"
    guard("rule", allow)
    check(4, "in", 8080, True)
    check(6, "in", 8080, False)
    check(4, "in", 8080, False, udp=True)
    assert guard("status")["hits"][allow] >= 1
    guard("rule", deny)
    check(4, "in", 8080, False)
    assert guard("status")["hits"][deny] >= 1
    guard("remove", deny)
    guard("block", "192.0.2.0/24")
    check(4, "in", 8080, False)
    guard("unblock", "192.0.2.0/24")
    guard("rule", block)
    guard("rule", tls)
    for mode in ("standard", "web", "offline"):
        guard("mode", mode)
        check(4, "in", 8080, mode == "standard")
        for version in (4, 6):
            check(version, "out", 123, False, udp=True)
            check(version, "out", 53, mode != "offline", udp=True)
            check(version, "out", 443, version == 4 and mode != "offline")
            check(version, "out", 18602, mode == "standard")
            check(version, "loop", 8080, True)
        if mode != "offline":
            assert guard("status")["hits"][block] >= 2
    guard("mode", "standard")
    for rule in (allow, block, tls):
        guard("remove", rule)
    assert guard("status")["rules"] == []
    for version, tool in zip((4, 6), tables):
        check(version, "in", 8080, False)
        check(version, "out", 443, True)
        check(version, "out", 123, True, udp=True)
        # Alter a rule without changing the rule count. Reapplying must repair it.
        run(tool, "-R", "SG_OUT", "2", "-j", "DROP")
        assert not json.loads(run("seven-guard", "status"))["active"]
        check(version, "out", 443, False)
        guard("mode", "standard")
        check(version, "out", 443, True)
        assert "-A OUTPUT -j EXTERNAL" in run(tool, "-S").splitlines()
    test_automation()
    print("PASS: Seven Guard IPv4, IPv6, rule priority, counters and integrity")


if __name__ == "__main__":
    main()
