#!/usr/bin/env python3
"""Pure-Python Markdown standard checker for OpenQB.

Checks:
- LF line endings and final newline
- No trailing spaces or literal tabs
- At most one H1 heading per file (outside code fences)
- Fenced code blocks specify a language
- Consistent '-' unordered list markers
- Tables have equal column counts on every row (unescaped '|' delimiters)
- Blank lines around headings, lists, tables, and fenced code blocks
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXCLUDE_PARTS = {"target", ".git", "node_modules"}
LIST_ITEM_RE = re.compile(r"^\s*(?:-|\d+[.)])\s+")


def count_table_columns(line: str) -> int:
    s = line.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|") and not s.endswith(r"\|"):
        s = s[:-1]
    cols = 1
    i = 0
    while i < len(s):
        if s[i] == "\\" and i + 1 < len(s):
            i += 2
            continue
        if s[i] == "|":
            cols += 1
        i += 1
    return cols


def is_table_line(line: str) -> bool:
    s = line.strip()
    return s.startswith("|") and s.endswith("|") and len(s) >= 3


def is_list_line(line: str) -> bool:
    return bool(LIST_ITEM_RE.match(line))


def check_markdown_text(text: str, label: str) -> list[str]:
    issues: list[str] = []
    if "\r" in text:
        issues.append(f"{label}: contains CR (CRLF) line endings; use LF")
    if text and not text.endswith("\n"):
        issues.append(f"{label}: missing final newline")

    lines = text.splitlines()
    in_fence = False
    h1_count = 0
    table_cols: int | None = None
    in_list = False

    for idx, line in enumerate(lines, start=1):
        stripped = line.lstrip()
        if stripped.startswith("```"):
            if not in_fence:
                if idx > 1 and lines[idx - 2].strip() != "" and not in_list:
                    issues.append(f"{label}:{idx}: missing blank line before code fence")
                lang = stripped[3:].strip()
                if not lang:
                    issues.append(f"{label}:{idx}: fenced code block missing language")
                in_fence = True
            else:
                in_fence = False
                if idx < len(lines) and lines[idx].strip() != "" and not in_list:
                    issues.append(f"{label}:{idx}: missing blank line after code fence")
            continue

        if in_fence:
            continue

        if line.endswith(" ") or line.endswith("\t"):
            issues.append(f"{label}:{idx}: trailing whitespace")
        if "\t" in line:
            issues.append(f"{label}:{idx}: literal tab character")

        if re.match(r"^# ", line):
            h1_count += 1
        if re.match(r"^#{1,6} ", line):
            in_list = False
            if idx > 1 and lines[idx - 2].strip() != "":
                issues.append(f"{label}:{idx}: missing blank line before heading")
            if idx < len(lines) and lines[idx].strip() != "":
                issues.append(f"{label}:{idx}: missing blank line after heading")

        if re.match(r"^(\s*)[*+]\s+", line):
            issues.append(f"{label}:{idx}: use '-' for unordered list markers")

        if is_table_line(line):
            in_list = False
            if table_cols is None:
                if idx > 1 and lines[idx - 2].strip() != "":
                    issues.append(f"{label}:{idx}: missing blank line before table")
                table_cols = count_table_columns(line)
            else:
                cols = count_table_columns(line)
                if cols != table_cols:
                    issues.append(
                        f"{label}:{idx}: table row has {cols} columns, expected {table_cols}"
                    )
            if idx < len(lines) and not is_table_line(lines[idx]) and lines[idx].strip() != "":
                issues.append(f"{label}:{idx}: missing blank line after table")
            continue
        else:
            table_cols = None

        if is_list_line(line):
            if not in_list:
                if idx > 1 and lines[idx - 2].strip() != "":
                    issues.append(f"{label}:{idx}: missing blank line before list")
                in_list = True
        elif line.strip() == "":
            in_list = False
        elif in_list:
            # Indented continuation line belongs to current list item; non-indented non-blank text ends list without blank line.
            if not line.startswith("  ") and not line.lstrip().startswith("```"):
                issues.append(f"{label}:{idx}: missing blank line after list")
                in_list = False

    if h1_count > 1:
        issues.append(f"{label}: found {h1_count} H1 headings (expected at most 1)")
    return issues


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Check Markdown files against OpenQB rules.")
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("files", nargs="*", type=Path)
    args = parser.parse_args(argv)

    if args.files:
        targets = args.files
    else:
        targets = [
            p
            for p in sorted(args.root.rglob("*.md"))
            if not any(part in EXCLUDE_PARTS for part in p.parts)
        ]

    all_issues: list[str] = []
    for path in targets:
        try:
            rel = path.relative_to(args.root)
        except ValueError:
            rel = path
        text = path.read_bytes().decode("utf-8")
        all_issues.extend(check_markdown_text(text, str(rel)))

    if all_issues:
        for issue in all_issues:
            print(issue, file=sys.stderr)
        print(f"\nFound {len(all_issues)} Markdown issue(s) across {len(targets)} file(s).", file=sys.stderr)
        return 1
    print(f"Markdown check passed across {len(targets)} file(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
