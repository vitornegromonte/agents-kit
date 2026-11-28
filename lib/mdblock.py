#!/usr/bin/env python3
"""Read and write the agent-kit managed block in a markdown file (stdlib only).

Usage:
  mdblock.py get FILE                 print module names listed in the block
  mdblock.py has-import FILE          exit 0 if the block contains '@AGENTS.md'
  mdblock.py set FILE [--dry-run]     replace/append/create the block; lines on stdin
Prints one of: created, appended, updated, unchanged (for `set`).
Bytes outside the markers are never touched.
"""
import os
import re
import sys

START = b"<!-- agent-kit:start -->"
END = b"<!-- agent-kit:end -->"
HEADER = b"# Project instructions"
NOTES = b"## Project notes"


def read(path):
    try:
        with open(path, "rb") as fh:
            return fh.read()
    except FileNotFoundError:
        return None


def find_block(data, path):
    if data is None:
        return None
    s = data.find(START)
    if s < 0:
        if END in data:
            sys.exit("error: %s has an end marker without a start marker" % path)
        return None
    e = data.find(END, s + len(START))
    if e < 0:
        sys.exit("error: %s has a start marker without an end marker" % path)
    return s + len(START), e


def block_lines(path):
    data = read(path)
    span = find_block(data, path)
    if span is None:
        return []
    return data[span[0]:span[1]].decode("utf-8", "replace").splitlines()


def main(argv):
    if len(argv) < 3:
        sys.exit(__doc__)
    cmd, path = argv[1], argv[2]
    if cmd == "get":
        for line in block_lines(path):
            m = re.match(r"^@\.agents/([^/\s]+)/AGENT\.md\s*$", line)
            if m:
                print(m.group(1))
        return 0
    if cmd == "has-import":
        return 0 if any(l.strip() == "@AGENTS.md" for l in block_lines(path)) else 1
    if cmd != "set":
        sys.exit(__doc__)
    dry = "--dry-run" in argv[3:]
    lines = [l for l in sys.stdin.read().split("\n") if l != ""]
    inner = b"\n" + (("\n".join(lines) + "\n").encode() if lines else b"")
    data = read(path)
    span = find_block(data, path)
    if data is None:
        new = HEADER + b"\n\n" + START + inner + END + b"\n\n" + NOTES + b"\n"
        status = "created"
    elif span is None:
        base = data if (not data or data.endswith(b"\n")) else data + b"\n"
        new = base + (b"\n" if base else b"") + START + inner + END + b"\n"
        status = "appended"
    else:
        new = data[:span[0]] + inner + data[span[1]:]
        status = "unchanged" if new == data else "updated"
    if status != "unchanged" and not dry:
        tmp = path + ".agent-kit-tmp"
        with open(tmp, "wb") as fh:
            fh.write(new)
        if data is not None:
            os.chmod(tmp, os.stat(path).st_mode & 0o7777)
        os.replace(tmp, path)
    print(status)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
