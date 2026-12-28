#!/usr/bin/env python3
"""Offline Seven Mail tests. All sockets listen only on loopback. No mail leaves the test."""
from contextlib import contextmanager
from email.message import EmailMessage
import os
from pathlib import Path
import runpy
import socket
import smtplib
import ssl
import subprocess
import tempfile
import threading
import unittest
from unittest.mock import patch

source = Path(__file__).resolve().parents[1] / "package/seven-mail/files/seven-mail"
mail = runpy.run_path(str(source))
Draft = mail["Draft"]
MailError = mail["MailError"]


def config(port, starttls=False, host="localhost"):
    return mail["account"]("alice@seven.test", "", "local-fixture", host, str(port),
                           host, str(port), starttls)


class Content(unittest.TestCase):
    def test_mailto(self):
        parse = mail["open_target"]
        self.assertEqual(parse("mailto:a+b@seven.test?subject=Ol%C3%A1&body=Dia%0D%0Anoite"),
                         Draft("a+b@seven.test", "Olá", "Dia\nnoite"))
        for invalid in ("mailto:a@seven.test?bcc=b@seven.test", "mailto:a@seven.test?attach=file:///tmp/test",
                        "mailto:a@seven.test?subject=abc%0aBcc:b@seven.test",
                        "mailto:a@seven.test?subject=b&subject=c", "mailto:%0D%0A@seven.test",
                        "mailto:a@seven.test?subject=%GG", "mailto:a@seven.test?body=%00",
                        "mailto:a@seven.test,b@seven.test", "file://seven.test/file.eml", "/tmp/file.eml.exe",
                        "https://seven.test/file.eml", "file:///tmp/a%00.eml", "file:relative.eml", "relative.eml"):
            with self.subTest(invalid=invalid), self.assertRaises((MailError, ValueError)):
                parse(invalid)
        self.assertEqual(parse("file:///tmp/A%20B.EML"), Path("/tmp/A B.EML"))

    def test_local_draft(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, HOME=tmp):
            draft = Draft("a@seven.test", "Privado", "Olá")
            mail["save_draft"](draft)
            path = mail["draft_path"]()
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            self.assertEqual(path.parent.stat().st_mode & 0o777, 0o700)
            self.assertEqual(mail["load_draft"](), draft)
            self.assertNotIn("password", path.read_text())
            link = Path(tmp) / "link.eml"
            link.symlink_to(path)
            with self.assertRaises(OSError):
                mail["read_local"](link, 10000)
            with self.assertRaises(MailError):
                mail["read_local"](path, 1)

    def test_plain_preview(self):
        msg = EmailMessage()
        msg["From"] = "Example <alice@seven.test>"
        msg["Reply-To"] = "bob@seven.test"
        msg.set_content('<html><head><style>hidden</style></head><body>Hello '
                        '<img src="https://seven.test/image"><script>danger()</script>'
                        '<a href="https://seven.test/">world</a></body></html>', subtype="html")
        msg.add_attachment(b"local", maintype="application", subtype="octet-stream", filename="../note.txt")
        with patch("socket.create_connection", side_effect=AssertionError("no network")):
            parsed = mail["parse_letter"](msg.as_bytes())
        self.assertEqual(parsed.body, "Hello world")
        self.assertEqual(parsed.reply, "bob@seven.test")
        self.assertEqual(parsed.files[0][1], b"local")
        self.assertNotIn("/", parsed.files[0][0])

    def test_envelope(self):
        cfg = config(8443)
        self.assertNotIn("local-fixture", repr(cfg))
        for draft in (Draft("bob@seven.test\nCc: alice@seven.test"),
                      Draft("bob@seven.test", "Subject\r\nBcc: alice@seven.test")):
            with self.assertRaises(MailError):
                mail["prepare"](cfg, draft, [])
        with self.assertRaises(MailError):
            mail["prepare"](cfg, Draft("bob@seven.test"), [("x", b"")]*11)
        with self.assertRaises(MailError):
            config(8443, host="https://seven.test")
        self.assertTrue(mail["tls"]().check_hostname)
        self.assertEqual(mail["tls"]().verify_mode, ssl.CERT_REQUIRED)


class LocalTLS(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        key, cert = Path(tmp.name) / "key.pem", Path(tmp.name) / "cert.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                        "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
                        "-keyout", key, "-out", cert], capture_output=True, check=True)
        cls.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        cls.context.load_cert_chain(cert, key)
        cls.cert = str(cert)

    @contextmanager
    def server(self, protocol, implicit=True):
        failures = []
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen(1)
            listener.settimeout(5)

            def run():
                try:
                    with listener.accept()[0] as conn:
                        conn.settimeout(5)
                        if implicit:
                            with self.context.wrap_socket(conn, server_side=True) as encrypted:
                                protocol(encrypted)
                        else:
                            protocol(conn)
                except ssl.SSLError as exc:
                    if "ALERT_BAD_CERTIFICATE" not in str(exc) and "ALERT_UNKNOWN_CA" not in str(exc):
                        failures.append(exc)
                except BaseException as exc:
                    failures.append(exc)

            thread = threading.Thread(target=run, daemon=True)
            thread.start()
            with patch.dict(os.environ, SSL_CERT_FILE=self.cert):
                yield listener.getsockname()[1]
            thread.join(timeout=7)
            self.assertFalse(thread.is_alive())
            if failures:
                raise failures[0]

    def imap(self, conn):
        headers = b"From: bob@seven.test\r\nSubject: Inbox\r\n\r\n"
        conn.sendall(b"* OK loopback\r\n")
        with conn.makefile("rb") as stream:
            while line := stream.readline():
                tag, command, *args = line.strip().split()
                if command == b"CAPABILITY":
                    conn.sendall(b"* CAPABILITY IMAP4rev1\r\n")
                elif command == b"LOGIN":
                    self.assertIn(b"alice@seven.test", line)
                elif command == b"EXAMINE":
                    conn.sendall(b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] ok\r\n")
                elif command in (b"FETCH", b"UID"):
                    self.assertIn(b"BODY.PEEK", line)
                    data = headers if command == b"FETCH" else headers + b"Hello"
                    conn.sendall(b"* 1 FETCH (UID 23 BODY[] {%d}\r\n" % len(data) + data + b")\r\n")
                elif command == b"LOGOUT":
                    conn.sendall(b"* BYE goodbye\r\n" + tag + b" OK logout\r\n")
                    return
                else:
                    self.fail("Unexpected IMAP command")
                conn.sendall(tag + b" OK complete\r\n")

    def test_read_only_inbox(self):
        with self.server(self.imap) as port:
            messages = mail["latest"](config(port))
        uid, validity, item = messages[0]
        self.assertEqual((uid, validity, item.subject), (b"23", b"9", "Inbox"))
        with self.server(self.imap) as port:
            full = mail["fetch"](config(port), uid, validity)
        self.assertEqual(full.body, "Hello")
        with self.server(self.imap) as port, self.assertRaises(MailError):
            mail["fetch"](config(port), uid, b"stale")

    def test_wrong_hostname_rejected(self):
        with self.server(self.imap) as port, self.assertRaises(ssl.SSLCertVerificationError):
            mail["latest"](config(port, host="127.0.0.1"))

    def smtp_data(self, conn):
        with conn.makefile("rb") as stream:
            self.assertTrue(stream.readline().upper().startswith(b"EHLO "))
            conn.sendall(b"250-localhost\r\n250 AUTH PLAIN\r\n")
            self.assertTrue(stream.readline().startswith(b"AUTH PLAIN "))
            conn.sendall(b"235 authenticated\r\n")
            self.assertIn(b"alice@seven.test", stream.readline())
            conn.sendall(b"250 ok\r\n")
            self.assertIn(b"bob@seven.test", stream.readline())
            conn.sendall(b"250 ok\r\n")
            self.assertEqual(stream.readline().strip().upper(), b"DATA")
            conn.sendall(b"354 continue\r\n")
            data = bytearray()
            while (line := stream.readline()) and line != b".\r\n":
                data.extend(line)
            self.assertNotIn(b"local-fixture", data)
            self.received = mail["parse_letter"](bytes(data))
            conn.sendall(b"250 accepted\r\n")

    def smtp(self, conn):
        conn.sendall(b"220 loopback\r\n")
        if self.starttls:
            with conn.makefile("rb") as stream:
                self.assertTrue(stream.readline().upper().startswith(b"EHLO "))
                conn.sendall(b"250-localhost\r\n250 STARTTLS\r\n")
                self.assertEqual(stream.readline().strip().upper(), b"STARTTLS")
                conn.sendall(b"220 secure\r\n")
            with self.context.wrap_socket(conn, server_side=True) as encrypted:
                self.smtp_data(encrypted)
        else:
            self.smtp_data(conn)

    def test_submit_tls(self):
        for self.starttls in (True, False):
            self.received = None
            with self.server(self.smtp, implicit=not self.starttls) as port:
                cfg = config(port, self.starttls)
                draft = Draft("bob@seven.test", "Assunto", "Olá")
                mail["send"](cfg, mail["prepare"](cfg, draft, [("dados.txt", b"abc")]))
            self.assertEqual(self.received.body.strip(), draft.body)
            self.assertEqual(self.received.files, (("dados.txt", b"abc"),))

    def test_no_cleartext_login(self):
        def unavailable(conn):
            conn.sendall(b"220 loopback\r\n")
            with conn.makefile("rb") as stream:
                self.assertTrue(stream.readline().upper().startswith(b"EHLO "))
                conn.sendall(b"250-localhost\r\n250 AUTH PLAIN\r\n")
                self.assertEqual(stream.readline(), b"")
        with self.server(unavailable, implicit=False) as port, self.assertRaises(smtplib.SMTPNotSupportedError):
            mail["send"](config(port, True), EmailMessage())


if __name__ == "__main__":
    unittest.main()
