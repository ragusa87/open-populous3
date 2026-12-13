"""Checks that splitting pop3-rev-analysis.md into docs/specs/rev/ lost nothing.

Usage: python3 tools/check_rev_split.py BASE  (BASE: a commit that still has the monolith)
1. Every line of BASE's pop3-rev-analysis.md is in docs/specs/rev/*.md as often as before; lines only in rev/ are
   printed (they should be the per-file titles and the index).
2. Every other tracked file equals its BASE version once its rev/<file>.md citations are turned back into
   pop3-rev-analysis.md, apart from file names inserted before a citation's later sections (counted per file);
   files with any other difference are printed.
"""

import collections
import difflib
import re
import subprocess
import sys
from pathlib import Path

OLD = "docs/specs/pop3-rev-analysis.md"
OLD_NAME = "pop3-rev-analysis.md"
CITE = re.compile(r"(?<!pop3-)\brev/[A-Za-z-]+\.md")


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def unrewrite(text):
    return CITE.sub(OLD_NAME, text)


def inserted_citations(before, after):
    """How many citation names `after` adds to `before`, or None if it differs in any other way."""
    a, b = re.split(r"(\s+)", before), re.split(r"(\s+)", after)
    added = 0
    for op, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
        if op == "equal":
            continue
        if op != "insert" or any(t != OLD_NAME and not t.isspace() for t in b[j1:j2]):
            return None
        added += b[j1:j2].count(OLD_NAME)
    return added


def check_lines(base):
    old = collections.Counter(git("show", f"{base}:{OLD}").splitlines())
    new = collections.Counter()
    for path in sorted(Path("docs/specs/rev").glob("*.md")):
        new.update(unrewrite(path.read_text()).splitlines())
    missing, added = old - new, new - old
    for line, n in missing.items():
        print(f"MISSING x{n}: {line}")
    for line, n in added.items():
        print(f"ADDED   x{n}: {line}")
    return len(missing), len(added)


def check_citations(base):
    changed = []
    for path in git("ls-files").split():
        if path.startswith("docs/specs/rev/") or not Path(path).is_file():
            continue
        try:
            now = unrewrite(Path(path).read_text())
            before = git("show", f"{base}:{path}")
        except (UnicodeDecodeError, subprocess.CalledProcessError):
            continue
        if now == before:
            continue
        added = inserted_citations(before, now)
        if added is None:
            changed.append(path)
        else:
            print(f"INSERTED x{added}: {path}")
    for path in changed:
        print(f"CHANGED beyond citations: {path}")
    return changed


def main(base):
    missing, added = check_lines(base)
    changed = check_citations(base)
    print(f"{missing} missing, {added} added lines, {len(changed)} files changed beyond citations")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
