#!/usr/bin/env python3
"""Send a control script (docs: crates/game-client/src/control.rs) to a game run with POP3_CONTROL=<socket>.

pilot.py <socket> [script]   (script from stdin when omitted); prints the game's replies until `bye`.
"""
import socket
import sys


def main() -> None:
    path = sys.argv[1]
    script = open(sys.argv[2]).read() if len(sys.argv) > 2 else sys.stdin.read()
    lines = [l.strip() for l in script.splitlines() if l.strip() and not l.strip().startswith("#")]
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect(path)
    s.sendall(("\n".join(lines + ["bye"]) + "\n").encode())
    buf = b""
    while True:
        chunk = s.recv(4096)
        if not chunk:
            break
        buf += chunk
        while b"\n" in buf:
            line, buf = buf.split(b"\n", 1)
            print(line.decode(), flush=True)
            if line == b"bye":
                return


if __name__ == "__main__":
    main()
