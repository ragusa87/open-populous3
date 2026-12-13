"""Checks that splitting pop3-rev-analysis.md into docs/specs/rev/ lost nothing.

Usage: python3 tools/check_rev_split.py BASE  (BASE: a commit that still has the monolith)
1. Every line of BASE's pop3-rev-analysis.md is in docs/specs/rev/*.md as often as before; lines only in rev/ are
   printed (they should be the per-file titles and the index).
2. Every other tracked file equals its BASE version once its rev/<file>.md citations are turned back into
   pop3-rev-analysis.md; files that still differ are printed.
"""

import collections
import re
import subprocess
import sys
from pathlib import Path

OLD = "docs/specs/pop3-rev-analysis.md"
CITE = re.compile(r"(?<!pop3-)\brev/[A-Za-z-]+\.md")


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def unrewrite(text):
    return CITE.sub("pop3-rev-analysis.md", text)


def main(base):
    old = collections.Counter(git("show", f"{base}:{OLD}").splitlines())
    new = collections.Counter()
    for path in sorted(Path("docs/specs/rev").glob("*.md")):
        new.update(unrewrite(path.read_text()).splitlines())
    missing, added = old - new, new - old
    for line, n in missing.items():
        print(f"MISSING x{n}: {line}")
    for line, n in added.items():
        print(f"ADDED   x{n}: {line}")
    changed = []
    for path in git("ls-files").split():
        if path.startswith("docs/specs/rev/") or not Path(path).is_file():
            continue
        try:
            now = Path(path).read_text()
            before = git("show", f"{base}:{path}")
        except (UnicodeDecodeError, subprocess.CalledProcessError):
            continue
        if unrewrite(now) != before:
            changed.append(path)
    for path in changed:
        print(f"CHANGED beyond citations: {path}")
    print(f"{len(missing)} missing, {len(added)} added lines, {len(changed)} files changed beyond citations")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
