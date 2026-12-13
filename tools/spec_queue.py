"""Prints every open backlog item waiting on a spec session (`[spec]`), in full, grouped by file.

Usage: python3 tools/spec_queue.py [ROOT]  (`just spec-queue`)
Reads docs/todo/*.md and docs/plans/*.md. Items run over several lines; a plain grep would cut them.
"""

import re
import sys
from pathlib import Path

ITEM = re.compile(r"^(\s*)- \[ \] ")


def items(text):
    """The open `- [ ]` items of a Markdown text, each as (line number, its lines joined)."""
    found, current, indent = [], None, 0
    for number, line in enumerate(text.splitlines(), 1):
        start = ITEM.match(line)
        continues = (
            current is not None and line.strip() and len(line) - len(line.lstrip()) > indent and not start
        )
        if continues:
            current[1].append(line)
            continue
        if current is not None:
            found.append((current[0], "\n".join(current[1])))
            current = None
        if start:
            current, indent = (number, [line]), len(start.group(1))
    if current is not None:
        found.append((current[0], "\n".join(current[1])))
    return found


def spec_items(text):
    return [(number, item) for number, item in items(text) if "[spec]" in item]


def queue(root):
    paths = sorted((root / "docs/todo").glob("*.md")) + sorted((root / "docs/plans").glob("*.md"))
    return [(path.relative_to(root), found) for path in paths if (found := spec_items(path.read_text()))]


def main(root):
    total = 0
    for path, found in queue(root):
        print(f"## {path}")
        for number, item in found:
            print(f"{path}:{number}\n{item}\n")
        total += len(found)
    print(f"{total} [spec] items")


if __name__ == "__main__":
    main(Path(sys.argv[1] if len(sys.argv) > 1 else "."))
