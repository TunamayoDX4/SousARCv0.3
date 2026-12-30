"""sousarc-logs を実際の PTY に接続し、端末状態と出力を検査する。"""
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time

BINARY = sys.argv[1]
EXAMPLES = Path(__file__).resolve().parents[3] / "doc/research/server-logging/spec/fixtures.md"
CSI = re.compile(rb"\x1b\[[0-9;?]*[A-Za-z]")
PRIVATE = b"sample-private-value"


def install(path, data):
    path.unlink(missing_ok=True)
    path.write_bytes(data)
    path.chmod(0o440)


def fixture(root):
    root.chmod(0o750)
    base = root
    for name in ["var", "log", "sousarc", "content"]:
        base = base / name
        base.mkdir(mode=0o750)
    policy = {
        "version": 1, "revision": 1, "audit": False,
        "expires": "2099-03-01T00:00:00.000Z",
        "start": "2026-01-01T00:00:00.000Z",
        "end": "2099-02-01T00:00:00.000Z",
        "inputs": [{"service": "content", "files": [
            "application.log", "conn_authority.log", "error.log"
        ]}],
        "fields": "all",
    }
    install(root / "grant.json", json.dumps(policy).encode())
    rows = [line for line in EXAMPLES.read_bytes().splitlines() if line.startswith(b"{")]
    conn, conn_error, app, app_error = rows[:4]
    bad = app[:-1] + rb',"extra":"\u001b[31m' + PRIVATE + rb'\u202e"}'
    install(base / "application.log", bad + b"\n" + app + b"\n")
    install(base / "conn_authority.log", conn + b"\n")
    install(base / "error.log", conn_error + b"\n" + app_error + b"\n")
    return base


def both_roles(root):
    """配布済みの監査閲覧用データを、仮名のない v1 の行で合成する。"""
    root.chmod(0o750)
    policy = {
        "version": 1, "revision": 1, "audit": True,
        "expires": "2099-03-01T00:00:00.000Z",
        "start": "2026-01-01T00:00:00.000Z",
        "end": "2099-02-01T00:00:00.000Z", "inputs": [], "fields": "all",
    }
    base = root
    for name in ["var", "log", "sousarc"]:
        base = base / name
        base.mkdir(mode=0o750)
    index = 0
    for role, peer in [("authority", "content"), ("content", "authority")]:
        directory = base / role
        directory.mkdir(mode=0o750)
        categories = [
            ("application", "service.start", {}),
            ("db", "db.open", {"driver": "fjall"}),
            ("conn_" + peer, "connection.tls", {}),
            ("user_important_ops", "account.operation", {"operation": "account.profile"}),
            ("user_security_ops", "security.operation", {"operation": "login.finish"}),
        ]
        files = {"error.log": []}
        for category, event, extra in categories:
            lines = []
            for level in ("ERROR", "WARN", "INFO", "DEBUG", "TRACE"):
                index += 1
                row = dict(
                    schema_version=1, timestamp="2026-12-30T10:00:00.000Z",
                    service=role, category=category, projection="full", event=event,
                    level=level, log_event_id=f"{index:032x}", trace_id=f"{index:032x}",
                    span_id=f"{index:016x}", outcome="success",
                )
                if level in ("ERROR", "WARN"):
                    row.update(code="INTERNAL_ERROR", outcome="failure")
                if level == "ERROR" and (role == "authority" or not category.startswith("user_")):
                    files["error.log"].append(dict(row, projection="error"))
                lines.append(dict(row, **extra))
            files[category + ".log"] = lines
        policy["inputs"].append({"service": role, "files": list(files)})
        for name, rows in files.items():
            install(directory / name, b"".join(json.dumps(row).encode() + b"\n" for row in rows))
    install(root / "grant.json", json.dumps(policy).encode())

    with Session(root) as tty:
        tty.wait("58行")
        tty.send(b"/")
        tty.wait("開始 UTC")
        tty.send(b"ERROR\x1b[B" + b"\x1b[C" * 4 + b"\r")
        tty.wait("許可期間")
        tty.resize(130, 22)
        tty.wait("18行")
        assert "10件".encode() in CSI.sub(b"", tty.record)
        tty.send(b"q")
        tty.finish()


class Session:
    def __init__(self, root, *args, term="xterm-256color", mono=False):
        self.master, self.slave = pty.openpty()
        self.original = termios.tcgetattr(self.slave)
        self.record = bytearray()
        self.position = 0
        self.resize(120, 20)
        env = {"TERM": term, "LANG": "C.UTF-8"}
        if mono:
            env["NO_COLOR"] = "1"
        self.child = subprocess.Popen(
            [BINARY, "--root", root, *args], stdin=self.slave, stdout=self.slave,
            stderr=subprocess.PIPE, env=env, start_new_session=True
        )

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.child.poll() is None:
            self.child.kill()
        self.child.wait(timeout=3)
        self.child.stderr.close()
        os.close(self.master)
        os.close(self.slave)

    def resize(self, width, height):
        size = struct.pack("HHHH", height, width, 0, 0)
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, size)
        if hasattr(self, "child"):
            self.child.send_signal(signal.SIGWINCH)

    def read(self, timeout):
        if select.select([self.master], [], [], timeout)[0]:
            self.record.extend(os.read(self.master, 65536))
        assert len(self.record) < 2**20

    def wait(self, text):
        target = text.encode()
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            self.read(0.05)
            if target in CSI.sub(b"", self.record[self.position:]):
                self.position = len(self.record)
                return
            assert self.child.poll() is None
        raise AssertionError("表示待ちの時間超過 " + text)

    def send(self, data):
        os.write(self.master, data)

    def ready(self):
        self.wait("HTTP_5XX")
        flags = termios.tcgetattr(self.slave)[3]
        assert not flags & (termios.ECHO | termios.ICANON)
        assert b"\x1b[?2004h" in self.record and b"\x1b[?1049h" in self.record

    def finish(self, code=0, restored=True):
        assert self.child.wait(timeout=5) == code
        while select.select([self.master], [], [], 0)[0]:
            self.read(0)
        error = self.child.stderr.read()
        assert termios.tcgetattr(self.slave) == self.original
        if restored:
            for control in (b"\x1b[?2004l", b"\x1b[?1049l", b"\x1b[?25h"):
                assert control in self.record
        assert PRIVATE not in self.record and PRIVATE not in error
        assert b"\xe2\x80\xae" not in self.record
        assert b"\x1b[31m" not in self.record
        assert bool(error) == bool(code)


def navigation(root):
    with Session(root, "--no-color") as tty:
        tty.ready()
        tty.send(b"/")
        tty.wait("検索語")
        tty.send(b"\x1b[200~" + PRIVATE + b"\ninvalid\x1b[201~")
        tty.wait("貼付を拒否")
        tty.send(b"qf")
        tty.wait("2字")
        tty.send(b"\x1b")
        tty.wait("詳細")
        tty.send(b"\r")
        tty.wait("caused_by")
        tty.send(b"\r")
        tty.wait("証明書の対象名が一致しない")
        tty.resize(32, 20)
        tty.wait("ERROR")
        tty.send(b"\x1b")
        tty.wait("caused_by")
        tty.send(b"\x03")
        tty.finish()
        assert b"\x1b[38;5;" not in tty.record

    with Session(root, "--file", "application.log", mono=True) as tty:
        tty.ready()
        tty.send(b"\r")
        tty.wait("閲覧範囲に参照先なし")
        tty.send(b"q")
        tty.finish()
        assert b"\x1b[38;5;" not in tty.record


def follow(root, base):
    with Session(root) as tty:
        tty.ready()
        tty.send(b"f")
        tty.wait("待機")
        tty.send(b"f")
        tty.wait("休止")
        path = base / "application.log"
        row = json.loads(path.read_bytes().splitlines()[1])
        row["log_event_id"] = "a" * 32
        row["timestamp"] = "2026-12-30T10:00:00.015Z"
        path.rename(base / "application.20261230.000001.log")
        install(path, json.dumps(row).encode() + b"\n")
        tty.send(b"f")
        tty.wait("追従")
        tty.wait("10:00:00.007")
        tty.resize(80, 14)
        tty.wait("10:00:00.015")
        assert b"\x1b[38;5;1;" in tty.record
        tty.send(b"f")
        tty.wait("休止")
        (root / "grant.json").unlink()
        tty.finish(1)


def interrupt(root, base):
    path = base / "application.log"
    row = path.read_bytes().splitlines()[1] + b"\n"
    install(path, row * 40000)
    with Session(root) as tty:
        tty.wait("読込中")
        tty.send(b"\x1b")
        tty.wait("しました")
        tty.send(b"n")
        tty.wait("40003行")
        tty.send(b"q")
        tty.finish()


def failures(root):
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        with Session(root) as tty:
            tty.ready()
            tty.child.send_signal(sig)
            tty.finish()
    with Session(root, term="dumb") as tty:
        tty.finish(1, restored=False)
        assert not tty.record
    with Session(root, "--role", "authority") as tty:
        tty.finish(1, restored=False)
        assert not tty.record
    with Session(root) as tty:
        tty.ready()
        # 初回描画後に端末の送信を停止し、次の書き込みを EAGAIN にする。
        os.set_blocking(tty.slave, False)
        termios.tcflow(tty.slave, termios.TCOOFF)
        try:
            tty.send(b"?")
            tty.finish(1, restored=False)
        finally:
            termios.tcflow(tty.slave, termios.TCOON)


def retention(root, mode):
    base = root / "var/log/sousarc"
    with Session(root, "--no-color") as tty:
        tty.ready()
        if mode == "paused":
            tty.send(b"f")
            tty.wait("待機")
            tty.send(b"f")
            tty.wait("休止")
        tty.send(b"\r")
        tty.wait("閲覧範囲に参照先なし")
        # The first directory remains in place past its deadline.
        # Even without input, the old detail must disappear.
        tty.wait("未作成")
        (base / "content").rename(base / ".content/old")
        (base / ".content/next").rename(base / "content")
        empty = "追記待ち" if mode == "paused" else "該当0件"
        tty.wait(empty)
        tty.send(b"\x1b")
        tty.send(b"\r")
        tty.resize(110, 22)
        tty.wait(empty)
        tty.send(b"q")
        tty.finish()
        assert b"HTTP_5XX" not in tty.record[tty.position:]


def main():
    if len(sys.argv) == 4:
        retention(Path(sys.argv[3]), sys.argv[2])
        return
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        base = fixture(root)
        navigation(root)
        failures(root)
        follow(root, base)
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        interrupt(root, fixture(root))
    with tempfile.TemporaryDirectory() as directory:
        both_roles(Path(directory))


if __name__ == "__main__":
    main()
