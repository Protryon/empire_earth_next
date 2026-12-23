#!/usr/bin/env python3
"""Checks which symbol file (.pdb) a Windows exe asks for: `python -I tools/exe_pdb.py EXE NAME`.

A debugger, a dump's reader and the game's own fault report look for the symbols by the name recorded in the exe, so
they are found beside it only under that name. Prints the name; fails when it is not NAME.
"""

import pathlib
import re
import sys

# the CodeView record: "RSDS", the GUID (16 bytes), the age (4), the path
RECORD = re.compile(rb"RSDS.{20}([^\0]{1,1024}\.pdb)\0", re.DOTALL)


def main(exe, expected):
    record = RECORD.search(pathlib.Path(exe).read_bytes())
    name = record.group(1).decode("utf-8", "replace") if record else None
    print(f"{exe}: symbols {name}")
    return None if name == expected else f"exe_pdb: {exe} asks for {name}, not {expected}"


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
