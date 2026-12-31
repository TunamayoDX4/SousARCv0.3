"""Exercise the same raw-mode guard and panic boundary as the viewer."""
import os
import pty
import subprocess
import sys
import termios

master, slave = pty.openpty()
try:
    before = termios.tcgetattr(slave)
    child = subprocess.run(
        [sys.argv[1], "--exact", "terminal::tests::panic_restores_tty_and_discards_payload",
         "--nocapture"],
        env={"TERM": "xterm", "RUST_BACKTRACE": "full", "SOUSARC_TEST_LOG_TTY_PANIC": "1"},
        stdin=slave, stdout=slave, stderr=subprocess.PIPE, timeout=10, check=False,
    )
    os.set_blocking(master, False)
    transcript = os.read(master, 65536)
    ok = (
        child.returncode == 0
        and child.stderr == "sousarc-logs: 内部障害\n".encode()
        and before == termios.tcgetattr(slave)
        and b"private-panic-marker" not in transcript
        and b"\x1b[?1049h" in transcript
        and b"\x1b[?1049l" in transcript
        and b"\x1b[?25h" in transcript
    )
finally:
    os.close(master)
    os.close(slave)
sys.exit(0 if ok else 1)
