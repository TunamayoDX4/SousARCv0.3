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


ACCESS = "ログを読めません。配備ルート、対象と読取権限を確認してください。\n".encode()
ROWS = [line for line in EXAMPLES.read_bytes().splitlines() if line.startswith(b"{")]


def install(path, data):
    path.unlink(missing_ok=True)
    path.write_bytes(data)
    path.chmod(0o600)


def role_dir(root, role):
    directory = root / "var/log/sousarc" / role
    directory.mkdir(parents=True)
    directory.chmod(0o700)
    return directory


def fixture(root):
    base = role_dir(root, "content")
    conn, conn_error, app, app_error = ROWS[:4]
    bad = app[:-1] + rb',"extra":"\u001b[31m' + PRIVATE + rb'\u202e"}'
    install(base / "application.log", bad + b"\n" + app + b"\n")
    install(base / "conn_authority.log", conn + b"\n")
    install(base / "error.log", conn_error + b"\n" + app_error + b"\n")
    return base


def both_roles(root):
    """両役割の6種類と5段階の重大度を合成する。"""
    index = 0
    for role, peer in [("authority", "content"), ("content", "authority")]:
        directory = role_dir(root, role)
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
        for name, rows in files.items():
            install(directory / name, b"".join(json.dumps(row).encode() + b"\n" for row in rows))

    with Session(root) as tty:
        tty.wait("58行")
        tty.send(b"/")
        tty.wait("開始 UTC")
        tty.send(b"ERROR")
        tty.wait("5字")
        tty.send(b"\x1b[B" + b"\x1b[C" * 4)
        tty.send(b"\r")
        tty.wait("level")
        tty.resize(130, 22)
        tty.wait("18行")
        assert "10件".encode() in CSI.sub(b"", tty.record)
        tty.send(b"q")
        tty.finish()


class Session:
    def __init__(self, root, *args, term="xterm-256color", mono=False, cwd=None):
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
            stderr=subprocess.PIPE, env=env, start_new_session=True, cwd=cwd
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
        # 差分描画で飛ばされた空白セルを除いて照合する。
        target = text.encode().replace(b" ", b"")
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            self.read(0.05)
            if target in CSI.sub(b"", self.record[self.position:]).replace(b" ", b""):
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

    def finish(self, code=0, restored=True, diagnostic=None):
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
        if diagnostic is not None:
            assert error == diagnostic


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
        # 休止中も実体の交替を検出して新しい表示を取り込む。
        tty.wait("10:00:00.015")
        tty.send(b"f")
        tty.wait("追従")
        tty.resize(80, 14)
        tty.wait("10:00:00.007")
        frame = CSI.sub(b"", tty.record)
        assert "5行".encode() in frame and "3件".encode() in frame
        assert b"\x1b[38;5;1;" in tty.record
        tty.send(b"f")
        tty.wait("休止")
        base.chmod(0o750)
        tty.finish(1, diagnostic=ACCESS)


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
        tty.finish(1, restored=False, diagnostic=ACCESS)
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


def too_many_files(root):
    base = fixture(root)
    # 保存世代だけで上限に達し、固定名を含めると超過する。
    for serial in range(1, 16_385):
        (base / f"db.20261230.{serial:06}.log").touch(mode=0o600)
    message = "保存世代を含むファイル数が上限を超えました。--role や --file で対象を絞ってください。\n"
    with Session(root) as tty:
        tty.finish(1, diagnostic=message.encode())
    with Session(root, "--file", "application.log") as tty:
        tty.ready()
        tty.send(b"q")
        tty.finish()


def roots(directory):
    root = directory / "deploy"
    base = fixture(root)
    for path, cwd in [(".", root), ("./deploy", directory), (root, None)]:
        with Session(path, "--role", "content", "--file", "application.log", cwd=cwd) as tty:
            tty.ready()
            tty.send(b"?")
            tty.wait("全世代")
            tty.send(b"q")
            tty.finish()
    link = directory / "linked"
    link.symlink_to(root)
    for path in (link, directory / "empty"):
        with Session(path) as tty:
            tty.finish(1, restored=False, diagnostic=ACCESS)
            assert not tty.record
    (base / "application.log").chmod(0o644)
    with Session(root, "--file", "application.log") as tty:
        tty.finish(1, diagnostic=ACCESS)
        assert b"HTTP_5XX" not in tty.record


def first_run(root):
    base = role_dir(root, "content")
    with Session(root, "--file", "application.log") as tty:
        tty.wait("未作成")
        tty.send(b"f")
        tty.wait("待機")
        install(base / "application.log", ROWS[2] + b"\n")
        tty.wait("HTTP_5XX")
        tty.send(b"q")
        tty.finish()
    install(base / "db.log", b"")
    install(base / "error.log", b"broken\n")
    (base / "conn_authority.log").symlink_to(base / "application.log")
    with Session(root) as tty:
        tty.ready()
        tty.send(b"i")
        tty.wait("未配備 authority")
        tty.resize(125, 22)
        tty.wait("破損あり")
        frame = CSI.sub(b"", tty.record).replace(b" ", b"")
        assert "空2contentdb.log".encode() in frame
        assert "読取不能2contentconn_authority.log".encode() in frame
        assert "未作成2contentuser_important_ops.log".encode() in frame
        assert "不正な行".encode() in frame
        tty.send(b"q")
        tty.finish()


def retention(root, mode):
    base = fixture(root)
    authority = role_dir(root, "authority")
    install(authority / "db.log", ROWS[4] + b"\n")
    with Session(root, "--no-color") as tty:
        tty.ready()
        # Content の詳細で参照履歴を作ってから読取権を失わせる。
        tty.send(b"\x1b[B")
        tty.send(b"\r")
        tty.wait("caused_by")
        tty.send(b"\r")
        tty.wait("証明書の対象名が一致しない")
        if mode != "static":
            tty.send(b"f")
            tty.wait("待機")
            if mode == "paused":
                tty.send(b"f")
                tty.wait("休止")
        cutoff = len(tty.record)
        base.chmod(0o750)
        tty.wait("db.operation")
        tty.send(b"\x1b")
        tty.send(b"i")
        tty.wait("読取不能")
        tty.send(b"\x1b")
        tty.wait("db.operation")
        tty.resize(130, 22)
        tty.wait("db.operation")
        current = CSI.sub(b"", tty.record[cutoff:])
        assert b"HTTP_5XX" not in current
        assert b"TLS_SERVER_NAME_MISMATCH" not in current
        assert "証明書の対象名が一致しない".encode() not in current
        authority.chmod(0o750)
        tty.finish(1, diagnostic=ACCESS)


def partial_role(root):
    base = fixture(root)
    authority = role_dir(root, "authority")
    install(authority / "user_important_ops.log", ROWS[11] + b"\n")
    authority.chmod(0o750)
    with Session(root) as tty:
        tty.ready()
        tty.send(b"i")
        tty.wait("読取不能 1 authority")
        tty.send(b"q")
        tty.finish()
        assert b"DB_UNAVAILABLE" not in tty.record
    with Session(root, "--role", "authority") as tty:
        tty.finish(1, restored=False, diagnostic=ACCESS)
    authority.chmod(0o700)
    base.chmod(0o750)
    with Session(root, "--role", "authority", "--file", "user_important_ops.log") as tty:
        tty.wait("DB_UNAVAILABLE")
        tty.send(b"\r")
        tty.wait("log_event_id")
        tty.send(b"q")
        tty.finish()
        audit = json.loads(ROWS[11])
        for key in ("actor_hash", "key_id"):
            assert audit[key].encode() not in tty.record
            assert key.encode() not in tty.record


def generations(root):
    base = role_dir(root, "content")
    archive = base / "application.20261230.000001.log"
    install(archive, ROWS[2] + b"\n")
    event = dict(
        schema_version=1, service="content", category="application", projection="full",
        event="service.start", timestamp="2026-12-30T10:01:00.000Z", level="INFO",
        trace_id="1" * 32, span_id="1" * 16,
    )
    lines = []
    for index in range(4095):
        event["log_event_id"] = f"{index + 1:032x}"
        lines.append(json.dumps(event).encode() + b"\n")
    newest = json.loads(ROWS[2])
    newest.update(timestamp="2026-12-30T10:02:00.000Z", log_event_id="f" * 32,
                  code="INTERNAL_ERROR")
    lines.append(json.dumps(newest).encode() + b"\n")
    install(base / "application.log", b"".join(lines))
    with Session(root, "--file", "application.log") as tty:
        tty.wait("INTERNAL_ERROR")
        assert b"HTTP_5XX" not in tty.record
        frame = CSI.sub(b"", tty.record)
        assert "直近".encode() in frame and "未走査あり".encode() in frame
        tty.send(b"i")
        tty.wait("未走査 2 content application.20261230.000001.log")
        tty.send(b"\x1b")
        tty.wait("INTERNAL_ERROR")
        tty.send(b"n")
        tty.wait("1件")
        tty.resize(125, 21)
        tty.wait("HTTP_5XX")
        tty.send(b"/")
        tty.wait("走査範囲 直近")
        tty.send(b"\t" * 5 + b"\x1b[C")
        tty.wait("全世代")
        tty.send(b"\r")
        tty.wait("4096行")
        tty.send(b"\x1b[F")
        tty.resize(130, 22)
        tty.wait("HTTP_5XX")
        tty.send(b"/")
        tty.wait("走査範囲 全世代")
        tty.send(b"\x1b[D\x1b[A2026-12-30T10:00:00.015Z\x1b[A2026-12-30T10:00:00.014Z")
        tty.wait("期間指定")
        tty.send(b"\r")
        tty.wait("1件")
        tty.send(b"q")
        tty.finish()
        assert b"2026-12-30T10:00:00.015Z" not in tty.record


def main():
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        base = fixture(root)
        navigation(root)
        failures(root)
        follow(root, base)
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        interrupt(root, fixture(root))
    for exercise in (both_roles, roots, first_run, partial_role, generations, too_many_files):
        with tempfile.TemporaryDirectory() as directory:
            exercise(Path(directory))
    for mode in ("static", "following", "paused"):
        with tempfile.TemporaryDirectory() as directory:
            retention(Path(directory), mode)


if __name__ == "__main__":
    main()
