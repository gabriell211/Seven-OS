"""Pure policy and transaction tests. Never run iptables on the host."""
import contextlib
import io
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import types
import unittest
from unittest.mock import patch

source = Path(__file__).resolve().parents[1] / "package/seven-system-tools/files/seven-guard"
api = runpy.run_path(str(source))
change = api["change"]
rules = api["rules"]
default = api["DEFAULT"]
home = "246880ac-9f67-4c9f-8ab2-8429dc44e129"
work = "2487e50f-bf86-47ad-a01c-7e42ea4d3861"


class Policy(unittest.TestCase):
    def test_validation(self):
        for bad in ("", "*", "0.0.0.0/0", "::/0", "::1", "127.0.0.1", "10.0.0.3/24",
                    "2001:db8::%eth1", "localhost", "1.2.3.4\nCOMMIT", None):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                change(default, "block", bad)
        for bad in ("allow in tcp 80 *", "allow out tcp 80 192.0.2.1", "deny in tcp 0 *",
                    "deny in udp 65536 *", "deny in tcp 4:22 *", "deny in tcp 80 * eth+",
                    "deny in tcp 80 * lo", "deny in tcp 80 * -j", "deny out udp 1 *\nCOMMIT -j DROP",
                    "deny in tcp 80 * en0;id", "deny in icmp 80 *", "DROP"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                change(default, "rule", bad)

    def test_addresses(self):
        policy = change(default, "block", "2001:0db8::1")
        self.assertEqual(change(policy, "block", "2001:db8::1/128"), policy)
        self.assertEqual(change(policy, "unblock", "2001:db8::1"), default)
        self.assertFalse(any("2001:db8" in r for r in rules(policy, 4)["SG_IN"]))
        self.assertIn("-s 2001:db8::1/128 -j DROP", rules(policy, 6)["SG_IN"])
        for n in range(63):
            policy = change(policy, "block", f"192.0.2.{n}")
        with self.assertRaises(ValueError):
            change(policy, "block", "192.0.2.65")

    def test_order(self):
        policy = change(default, "rule", "allow in tcp 443 192.0.2.0/24 eth0")
        policy = change(policy, "rule", "deny in tcp 443 *")
        policy = change(policy, "block", "192.0.2.10")
        port = "-i eth0 -s 192.0.2.0/24 -p tcp --dport 443 -j RETURN"
        deny = "-p tcp --dport 443 -j DROP"
        chain = rules(policy, 4)["SG_IN"]
        self.assertLess(chain.index("-s 192.0.2.10/32 -j DROP"), chain.index(deny))
        self.assertLess(chain.index(deny), chain.index(port))
        self.assertLess(chain.index(deny), chain.index("-m conntrack --ctstate ESTABLISHED,RELATED -j RETURN"))
        self.assertNotIn(port, rules(policy, 6)["SG_IN"])
        self.assertIn(deny, rules(policy, 6)["SG_IN"])
        web = rules(change(policy, "mode", "web"), 4)
        self.assertNotIn(port, web["SG_IN"])
        self.assertIn(deny, web["SG_IN"])
        self.assertEqual(web["SG_FWD"][-1], "-j DROP")
        self.assertEqual(rules(change(policy, "mode", "offline"), 6),
                         {"SG_IN": ["-i lo -j RETURN", "-j DROP"],
                          "SG_OUT": ["-o lo -j RETURN", "-j DROP"], "SG_FWD": ["-j DROP"]})

    def test_forwarding(self):
        for family in (4, 6):
            chain = rules(default, family)["SG_FWD"]
            self.assertEqual(chain[-1], "-j DROP")
            self.assertEqual("-i waydroid0 -s 192.168.240.0/24 -j RETURN" in chain, family == 4)
            for mode in ("offline", "web"):
                self.assertEqual(rules(change(default, "mode", mode), family)["SG_FWD"], ["-j DROP"])

    def test_no_flush(self):
        batch = api["batch"](default, 4, [("-A INPUT -j SG_IN", 20), ("-A INPUT -j OTHER", 10)])
        self.assertIn("-D INPUT -j SG_IN\n-I INPUT 1 -j SG_IN", batch)
        self.assertNotIn("OTHER", batch)
        self.assertNotIn("-F", batch)

    def test_migration_and_export(self):
        self.assertEqual(api["validate"]({"mode": "standard", "blocked": []}), default)
        policy = change(default, "temporary", "60 198.51.100.42")
        policy = change(policy, "temporary", "60 allow in tcp 80 192.0.2.0/24")
        policy = change(policy, "deny-user", "1001")
        policy = change(policy, "rule", "deny out tcp 80 *")
        exported = api["portable"](policy)
        self.assertEqual(exported["rules"], ["deny out tcp 80 *"])
        self.assertEqual(exported["blocked"], [])
        self.assertEqual(exported["denied_uids"], [1001])
        self.assertTrue(api["imported"](json.dumps(exported), True)["locked"])
        for bad in ({}, dict(exported, locked=False), dict(exported, temporary={}),
                    dict(exported, denied_uids=[True]), dict(exported, profiles={home: "bad"}),
                    dict(exported, rules=["allow in tcp 80 *"])):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                api["imported"](json.dumps(bad), False)

    def test_connection_discovery(self):
        # Simulate NetworkManager's real D-Bus property layout. A connection
        # still activating and a stale device reference must not gain trust.
        profile = {"Uuid": home, "Id": "Casa\n", "State": 2, "Vpn": False, "Devices": ["/dev1"]}
        device = {"IpInterface": "enp1s0", "State": 100, "ActiveConnection": "/net"}
        class Bus:
            def get_name_owner(self, name):
                return ":1.4"

            def call_blocking(self, owner, path, interface, op, signature, args, timeout):
                if op == "Get":
                    return ["/net"]
                return profile if path == "/net" else device

        dbus = types.SimpleNamespace(SystemBus=Bus, PROPERTIES_IFACE="org.freedesktop.DBus.Properties")
        with patch.dict(sys.modules, dbus=dbus):
            self.assertEqual(api["read_connections"](), [{"name": "Casa", "device": "enp1s0", "uuid": home}])
            for item, fields in ((device, {"State": 70}), (device, {"ActiveConnection": "/stale"}),
                                 (device, {"IpInterface": "eth+"}), (profile, {"State": 1}),
                                 (profile, {"Vpn": True}), (profile, {"Uuid": "Casa"})):
                with patch.dict(item, fields):
                    self.assertEqual(api["read_connections"](), [])

    def test_scoped_auto(self):
        active = [{"device": "wlan0", "uuid": home}, {"device": "eth0", "uuid": work}]
        policy = change(default, "mode", "auto")
        policy = change(policy, "profile", home + " standard")
        policy = change(policy, "profile", work + " offline")
        policy = change(policy, "rule", "allow in tcp 1234 192.0.2.0/24")
        policy = change(policy, "rule", "allow in tcp 2345 192.0.2.0/24 eth0")
        policy = change(policy, "deny-user", "1001")
        for version in (4, 6):
            scoped = rules(api["runtime"](policy, active), version)
            for chain, direction in (("SG_IN", "-i"), ("SG_OUT", "-o"), ("SG_FWD", "-i"), ("SG_FWD", "-o")):
                self.assertIn(f"{direction} eth0 -j DROP", scoped[chain])
            out = scoped["SG_OUT"]
            self.assertLess(out.index("-m owner --uid-owner 1001 -j DROP"), out.index("-o wlan0 -j RETURN"))
            self.assertEqual(out[-1], "-j DROP")
            self.assertFalse(any("--dport 2345" in line for line in scoped["SG_IN"]))
            self.assertEqual([line for line in scoped["SG_IN"] if "--dport 1234" in line],
                             ["-i wlan0 -s 192.0.2.0/24 -p tcp --dport 1234 -j RETURN"] if version == 4 else [])
            lost = rules(api["runtime"](policy, None), version)
            self.assertNotIn("-o wlan0 -j RETURN", lost["SG_OUT"])
            self.assertFalse(any("--dport 1234" in line for line in lost["SG_IN"]))
        for bad in ("0", "-1", "4294967295", "root", "1 2", "12\nCOMMIT"):
            with self.assertRaises(ValueError):
                change(default, "deny-user", bad)

    def test_deadlines(self):
        command = "allow in tcp 443 192.0.2.0/24"
        with patch.dict(change.__globals__, uptime=lambda: 5, boot_id=lambda: home), patch("time.time", return_value=500):
            policy = change(default, "temporary", "60 " + command)
            self.assertEqual(api["prune"](policy), [])
            self.assertEqual(change(policy, "remove", command), default)
            for operation, value in (("rule", command), ("temporary", "0 " + command),
                                     ("temporary", "604801 " + command), ("temporary", "10 allow in udp 53 *")):
                with self.assertRaises(ValueError):
                    change(policy, operation, value)
            with self.assertRaises(ValueError):
                change(change(default, "rule", command), "temporary", "60 " + command)
        for boot, wall, elapsed in ((home, 560, 15), (home, 400, 65), (work, 499, 1)):
            test = api["validate"](policy)
            with patch.dict(change.__globals__, uptime=lambda: elapsed, boot_id=lambda: boot), patch("time.time", return_value=wall):
                self.assertEqual(api["prune"](test), [command])
                self.assertEqual(test, default)
        self.assertEqual(api["prune"](policy, seal=True), [command])

    def test_transactions(self):
        # Stand in for legacy save/restore, including a failed IPv6 commit.
        live = {4: "", 6: ""}
        commits = []
        def fake(version, action, *args, data=None):
            if action == "save":
                return live[version]
            self.assertIn("--noflush", args)
            if "--test" not in args:
                if version == 6 and "-d 2001:db8" in data:
                    raise subprocess.CalledProcessError(1, "restore")
                commits.append(version)
                live[version] = "\n".join("[2:100] " + line.replace("-I ", "-A ").replace(" 1 -j SG_", " -j SG_")
                                          for line in data.splitlines() if line.startswith(("-A ", "-I ")))

        execute = api["execute"]
        with tempfile.TemporaryDirectory() as tmp, patch("os.geteuid", return_value=0), \
                contextlib.redirect_stderr(io.StringIO()):
            state = Path(tmp)
            with patch.dict(execute.__globals__, STATE=state, POLICY=state/"policy.json",
                            SNAPSHOT=state/"installed.json", iptables=fake, connections=lambda: None):
                self.assertTrue(execute("apply")["active"])
                rule = "deny out udp 123 *"
                result = execute("rule", rule, 1000)
                self.assertEqual(result["hits"][rule], 4)
                self.assertEqual(result["drops"]["OUTPUT"], 4)
                before = live.copy()
                with self.assertRaises(subprocess.CalledProcessError):
                    execute("block", "2001:db8::1")
                self.assertEqual(commits[-3:], [4, 4, 6])
                self.assertEqual(live, before)
                self.assertTrue(execute("status")["active"])
                self.assertEqual(json.loads((state/"policy.json").read_text())["blocked"], [])
                live[4] = live[4].replace("--dport 123", "--dport 124")
                self.assertFalse(execute("status")["active"])
                self.assertTrue(execute("mode", "standard")["active"])
                execute("lock")
                self.assertTrue(execute("status", actor=1000)["locked"])
                with self.assertRaises(ValueError):
                    execute("remove", rule, 1000)
                execute("unlock")
                self.assertEqual(execute("remove", rule, 1000)["rules"], [])
                for operation, value in (("deny-user", "1001"), ("import", "{}"), ("seal", ""),
                                         ("temporary", "60 192.0.2.1")):
                    with self.assertRaises(ValueError):
                        execute(operation, value, 1000)
                execute("lock")
                before = live.copy()
                data = json.dumps(dict(api["portable"](default), mode="web"))
                self.assertEqual(execute("check", data)["mode"], "web")
                self.assertEqual(live, before)
                self.assertTrue(execute("import", data)["locked"])
                self.assertEqual(execute("export")["mode"], "web")
                for index in range(70):
                    api["audit"](0, "test", str(index))
                self.assertEqual(len(api["history"]()), 64)
                self.assertEqual(api["history"]()[0]["value"], "69")


if __name__ == "__main__":
    unittest.main()
