#!/usr/bin/env python3
"""Run the dedicated Age of AI voice/persona Lua tests.

  python -I tests/llm/run.py

The repository builds Lua as a Rust dependency, but the test only needs a Lua 5.4/5.5 or LuaJIT interpreter on PATH.
When none is there the test is skipped (exit 0) so a machine without a standalone Lua still passes its gates.
"""
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
TEST = ROOT / "tests" / "llm" / "voice_test.lua"


def main():
    for name in ("lua", "lua5.5", "lua5.4", "luajit"):
        exe = shutil.which(name)
        if exe:
            print(f"llm tests: {exe} {TEST.relative_to(ROOT)}")
            return subprocess.run([exe, str(TEST)], cwd=ROOT).returncode
    print("llm tests: no standalone Lua on PATH - skipped")
    return 0


if __name__ == "__main__":
    sys.exit(main())
