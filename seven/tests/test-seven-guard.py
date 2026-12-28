"""Pure policy and transaction tests. Never run iptables on the host."""
import contextlib
import io
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch

source = Path(__file__).resolve().parents[1] / "package/seven-system-tools/files/seven-guard"
api = runpy.run_path(str(source))
change = api["change"]
rules = api["rules"]
default = api["DEFAULT"]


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
                            SNAPSHOT=state/"installed.json", iptables=fake):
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


if __name__ == "__main__":
    unittest.main()
