#!/usr/bin/env python3
"""Regenerate crates/string/res/*.tsv from opis/string's res/*.php maps.

    python scripts/string_maps.py [--check]

Each upstream map is a PHP file `return [0xA9 => 0x28, ...];`. The port
keeps the same pairs as text (`A9<TAB>28` per line, upstream order) and
reads them with include_str!. --check fails if a committed file differs.
Needs scripts/fetch-upstream.sh opis/string first.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "upstream" / "opis" / "string" / "res"
TARGET = ROOT / "crates" / "string" / "res"
PAIR = re.compile(r"^0x([0-9A-F]+) => 0x([0-9A-F]+),$")


def convert(php: str) -> str:
    lines = []
    for line in php.splitlines():
        match = PAIR.match(line)
        if match:
            lines.append(f"{match.group(1)}\t{match.group(2)}")
        elif line not in ("<?php", "return [", "];"):
            raise ValueError(f"unexpected line: {line!r}")
    return "\n".join(lines) + "\n"


def main() -> int:
    check = "--check" in sys.argv[1:]
    status = 0
    TARGET.mkdir(parents=True, exist_ok=True)
    for name in ("ascii", "fold", "lower", "upper"):
        text = convert((SOURCE / f"{name}.php").read_text(encoding="utf-8"))
        out = TARGET / f"{name}.tsv"
        if check:
            if not out.exists() or out.read_text(encoding="utf-8") != text:
                print(f"{out} differs from upstream res/{name}.php", file=sys.stderr)
                status = 1
        else:
            out.write_text(text, encoding="utf-8", newline="\n")
    return status


if __name__ == "__main__":
    sys.exit(main())
