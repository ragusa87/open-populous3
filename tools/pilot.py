#!/usr/bin/env python3
"""Send a control script (docs: crates/game-client/src/control.rs) to a game run with --control[=ip:port].

pilot.py <ip:port> [script]   (script from stdin when omitted); prints the game's replies until `bye`.
The address is the TCP one the game listens on (127.0.0.1:7777 for a bare --control), not a file path.
"""
import socket
import sys


def main() -> None:
    host, _, port = sys.argv[1].rpartition(":")
    script = open(sys.argv[2]).read() if len(sys.argv) > 2 else sys.stdin.read()
    lines = [l.strip() for l in script.splitlines() if l.strip() and not l.strip().startswith("#")]
    s = socket.create_connection((host.strip("[]"), int(port)))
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
