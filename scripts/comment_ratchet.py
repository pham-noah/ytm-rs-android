#!/usr/bin/env python3
"""comment_ratchet.py - the fork's own comment lines only go down.

    python3 scripts/comment_ratchet.py           check the tree against scripts/comment-baseline.json
    python3 scripts/comment_ratchet.py --write   lower the baseline to what the tree holds now

Counts comment lines per file in the fork's own files: `src/` and `android/app/src/` that
upstream does not carry. The 127 upstream files named in the baseline are theirs to change
and are left out, so picking an upstream commit never trips this. A file not in the baseline
that carries comments fails the check: add it with --write in the commit that adds the file.

The count is comment lines, not characters: a block comment spans its lines and a run of
`//` lines is one thread. The audit this came from is docs/comment-audit-2026-12-19.md.
Exit 0 pass, 1 fail.
"""

import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(ROOT, "scripts", "comment-baseline.json")
ROOTS = ("src", "android/app/src")
EXTS = (".rs", ".java")
RAW_STR = re.compile(r"(?:b|c|br|cr)?r(#*)\"")


def scan_rust(text):
    """[(kind, start, end)] - raw strings, char literals vs lifetimes, // and nested /* */."""
    i, n = 0, len(text)
    out = []
    while i < n:
        m = RAW_STR.match(text, i)
        if m and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            close = '"' + m.group(1)
            j = text.find(close, m.end())
            i = n if j < 0 else j + len(close)
            continue
        c = text[i]
        if c == '"':
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if c == "'":
            if i + 2 < n and text[i + 2] == "'" and text[i + 1] not in "\\'":
                i += 3
                continue
            if i + 1 < n and text[i + 1] == "\\":
                j = i + 1
                while j < n and j < i + 14:
                    if text[j] == "\\":
                        j += 2
                        continue
                    if text[j] == "'":
                        j += 1
                        break
                    j += 1
                i = j
                continue
            i += 1          # a lifetime ('a, 'static, '_) - step past the quote only
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            out.append(("line", i, j))
            i = j
            continue
        if text.startswith("/*", i):
            j = block_end(text, i)
            out.append(("block", i, j))
            i = j
            continue
        i += 1
    return out


def scan_java(text):
    """[(kind, start, end)] - \"\"\" text blocks, "..." and '...' literals, // and nested /* */."""
    i, n = 0, len(text)
    out = []
    while i < n:
        if text.startswith('"""', i):
            j = text.find('"""', i + 3)
            i = n if j < 0 else j + 3
            continue
        c = text[i]
        if c == '"':
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                if text[i] == "\n":
                    break
                i += 1
            continue
        if c == "'":
            i += 1
            while i < n and text[i] != "'":
                if text[i] == "\\":
                    i += 1
                i += 1
            i += 1
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            out.append(("line", i, j))
            i = j
            continue
        if text.startswith("/*", i):
            j = block_end(text, i)
            out.append(("block", i, j))
            i = j
            continue
        i += 1
    return out


def block_end(text, i):
    n = len(text)
    depth, j = 0, i
    while j < n:
        if text.startswith("/*", j):
            depth += 1
            j += 2
            continue
        if text.startswith("*/", j):
            depth -= 1
            j += 2
            if depth == 0:
                break
            continue
        j += 1
    return j


def comment_lines(text, lang):
    """Count the source lines that carry a comment (a run of // lines is one thread)."""
    out = []
    for kind, s, e in (scan_rust(text) if lang == "rust" else scan_java(text)):
        line = text.count("\n", 0, s) + 1
        endline = text.count("\n", 0, max(s, e - 1)) + 1
        standalone = text[text.rfind("\n", 0, s) + 1:s].strip() == ""
        if (kind == "line" and out and out[-1][0] == line - 1 and out[-1][1]):
            out[-1][0] = endline
        else:
            out.append([endline, standalone, line, endline])
    return sum(u[0] - u[2] + 1 for u in out)


def collect():
    files = []
    for root in ROOTS:
        for dp, dn, fn in os.walk(os.path.join(ROOT, root)):
            dn[:] = sorted(d for d in dn
                           if d not in (".git", "build", "node_modules", "target", "vendor"))
            for f in sorted(fn):
                if f.endswith(EXTS):
                    files.append(os.path.relpath(os.path.join(dp, f), ROOT).replace("\\", "/"))
    return files


def counts_now():
    out = {}
    for rel in collect():
        raw = open(os.path.join(ROOT, rel), "rb").read()
        text = raw.decode("utf-8", errors="replace").replace("\r\n", "\n")
        n = comment_lines(text, "rust" if rel.endswith(".rs") else "java")
        if n:
            out[rel] = n
    return out


def upstream_from_git():
    try:
        r = subprocess.run(["git", "-C", ROOT, "ls-tree", "-r", "--name-only", "upstream/main"],
                           capture_output=True, text=True, timeout=30)
    except Exception:
        return None
    if r.returncode != 0:
        return None
    return sorted(p for p in r.stdout.splitlines()
                  if p.endswith(EXTS) and (p.startswith("src/") or p.startswith("android/app/src/")))


def main(argv):
    write = "--write" in argv
    with open(BASELINE, encoding="utf-8") as fh:
        base = json.load(fh)
    now = counts_now()

    if write:
        fresh = upstream_from_git()
        if fresh:
            base["upstream"] = fresh
        up = set(base.get("upstream", []))
        base["counts"] = {k: v for k, v in sorted(now.items()) if k not in up}
        with open(BASELINE, "w", encoding="utf-8", newline="\n") as fh:
            json.dump(base, fh, indent=1)
            fh.write("\n")
        print("wrote scripts/comment-baseline.json: %d fork files, %d comment lines (%d upstream files left out)"
              % (len(base["counts"]), sum(base["counts"].values()), len(base.get("upstream", []))))
        return 0

    up = set(base.get("upstream", []))
    counts = base["counts"]
    fails = []
    for p in sorted(now):
        if p in up:
            continue
        if p not in counts:
            fails.append("  %s: %d comment lines, not in scripts/comment-baseline.json (--write adds it)"
                         % (p, now[p]))
        elif now[p] > counts[p]:
            fails.append("  %s: %d comment lines, baseline %d (cut %d)"
                         % (p, now[p], counts[p], now[p] - counts[p]))
    for p in sorted(counts):
        if p not in now and counts[p] > 0:
            fails.append("  %s: gone from the tree, still in the baseline (--write drops it)" % p)
    if fails:
        print("comment ratchet: FAIL")
        print("\n".join(fails))
        return 1
    print("comment ratchet: pass - %d fork files, %d comment lines, none above its baseline"
          % (len(counts), sum(counts.values())))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
