#!/usr/bin/env python3
"""Loopback-only SMTP sink for local development; stores messages as .eml files."""

import argparse
import os
from pathlib import Path
import socketserver
import sys
import tempfile


class SMTPHandler(socketserver.StreamRequestHandler):
    def reply(self, line):
        self.wfile.write(line + b"\r\n")
        self.wfile.flush()

    def handle(self):
        self.reply(b"220 localhost development SMTP sink")
        sender = False
        recipients = False
        while True:
            line = self.rfile.readline(65537)
            if not line:
                return
            if len(line) > 65536:
                self.reply(b"500 Line too long")
                return
            command, _, argument = line.strip().partition(b" ")
            command = command.upper()
            if command in (b"EHLO", b"HELO"):
                self.reply(b"250 localhost")
            elif command == b"MAIL" and argument.upper().startswith(b"FROM:"):
                sender, recipients = True, False
                self.reply(b"250 OK")
            elif command == b"RCPT" and argument.upper().startswith(b"TO:"):
                if sender:
                    recipients = True
                    self.reply(b"250 OK")
                else:
                    self.reply(b"503 Need MAIL first")
            elif command == b"DATA":
                if not recipients:
                    self.reply(b"503 Need RCPT first")
                    continue
                self.reply(b"354 End data with <CRLF>.<CRLF>")
                self.receive_message()
                sender, recipients = False, False
            elif command == b"RSET":
                sender, recipients = False, False
                self.reply(b"250 OK")
            elif command == b"NOOP":
                self.reply(b"250 OK")
            elif command == b"QUIT":
                self.reply(b"221 Bye")
                return
            else:
                self.reply(b"502 Command not implemented")

    def receive_message(self):
        path = None
        try:
            with tempfile.NamedTemporaryFile(dir=self.server.output_dir, prefix=".smtp-", delete=False) as message:
                path = Path(message.name)
                while True:
                    line = self.rfile.readline(65537)
                    if not line:
                        return
                    if len(line) > 65536:
                        self.reply(b"552 Line too long")
                        return
                    if line in (b".\r\n", b".\n"):
                        break
                    message.write(line[1:] if line.startswith(b"..") else line)
            # The random, exclusively-created filename remains unique after publication.
            final = path.with_name(path.name[1:] + ".eml")
            os.link(path, final)
            self.reply(b"250 Message accepted")
        except OSError:
            self.reply(b"451 Could not save message")
        finally:
            if path is not None:
                path.unlink(missing_ok=True)


class SMTPServer(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True

    def handle_error(self, request, client_address):
        # The default handler prints the peer address and a traceback.
        print("SMTP test connection failed", file=sys.stderr)


class Options(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Usage: test-smtp.py --port PORT --out DIR\n")


def main():
    parser = Options(prog="test-smtp.py", description=__doc__)
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if not 1 <= args.port <= 65535:
        parser.error("--port must be between 1 and 65535")
    args.out.mkdir(parents=True, exist_ok=True, mode=0o700)
    if args.out.is_symlink() or not args.out.is_dir():
        parser.error("invalid output directory")
    # Only the process owner may publish or replace test mail.
    if os.name == "posix":
        meta = args.out.stat()
        if meta.st_uid != os.geteuid() or meta.st_mode & 0o022:
            parser.error("unsafe output directory")
    with SMTPServer(("127.0.0.1", args.port), SMTPHandler) as server:
        server.output_dir = args.out
        print("SMTP test sink ready", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    try:
        main()
    except Exception:
        print("SMTP test sink failed", file=sys.stderr)
        sys.exit(1)
