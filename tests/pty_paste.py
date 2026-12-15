"""Exercise actual terminal bracketed paste, not only a simulated stdin pipe."""
import os
import pty
import select
import subprocess
import time

master, slave = pty.openpty()
proc = subprocess.Popen(
    ["./target/release/wuj", "-q"],
    stdin=slave, stdout=slave, stderr=slave,
)
os.close(slave)
received = bytearray()

def expect(marker):
    deadline = time.monotonic() + 10
    while marker not in received:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise AssertionError(repr(received))
        ready, _, _ = select.select([master], [], [], remaining)
        if ready:
            received.extend(os.read(master, 65536))

try:
    expect(b"\x1b[?2004h")
    expect(b">>> ")
    os.write(master, "\x1b[200~定义 甲 为 １\n甲 ＝ 甲 ＋ ２\n输出 甲\n\x1b[201~\n".encode())
    expect(b"\r\n3\r\n>>> ")
    os.write(master, b"exit()\n")
    expect(b"\x1b[?2004l")
    assert proc.wait(timeout=10) == 0
finally:
    if proc.poll() is None:
        proc.kill()
        proc.wait()
    os.close(master)
