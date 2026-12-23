#!/usr/bin/env python3
"""The statics of ee_game by directory and kind (docs/progress/rust-game1.md).

    python3 -I tools/port/game_statics.py [DIRECTORY]   # with a directory: its statics, one a line

Kinds: `lock` (a Mutex, RwLock, reentrant lock, or a type of ours around one), `atomic`, `once` (set once: OnceLock or
a constant table), `thread` (thread_local). Test files and a file's trailing test module are left out. A text scan: a
type that hides its lock behind another name counts as `lock`.
"""
import collections
import pathlib
import re
import sys

SOURCE = pathlib.Path(__file__).resolve().parents[2] / "crates/ee_game/src"
TEST_FILE = re.compile(r"tests?\.rs$|golden\.rs$|/tests/")
TEST_MODULE = re.compile(r"^#\[cfg\(test\)\]\s*\n(?:pub(?:\(\w+\))? )?mod \w+ \{", re.M)
STATIC = re.compile(r"^\s*(?:pub(?:\([a-z: ]+\))?\s+)?static\s+(\w+)\s*:\s*([^=;]+)", re.M)


def in_thread_local(before: str) -> bool:
    start = before.rfind("thread_local!")
    if start < 0:
        return False
    depth = 0
    for char in before[start:]:
        depth += (char in "{(") - (char in "})")
        if depth == 0 and char in "})":
            return False
    return depth > 0


def kind(before: str, type_text: str) -> str:
    if in_thread_local(before):
        return "thread"
    if "Atomic" in type_text:
        return "atomic"
    locked = re.search("Mutex|RwLock", type_text)
    if not locked and re.search(r"OnceLock|LazyLock<GeVector|^u32$", type_text.strip()):
        return "once"
    return "lock"


def main() -> None:
    wanted = sys.argv[1] if len(sys.argv) > 1 else None
    counts = collections.Counter()
    for path in sorted(SOURCE.rglob("*.rs")):
        name = path.relative_to(SOURCE).as_posix()
        if TEST_FILE.search(name):
            continue
        text = path.read_text(encoding="utf-8")
        cut = TEST_MODULE.search(text)
        text = text[: cut.start()] if cut else text
        directory = name.split("/")[0] if "/" in name else "(root)"
        for found in STATIC.finditer(text):
            which = kind(text[: found.start()], found[2])
            counts[directory, which] += 1
            if directory == wanted:
                print(f"{which:7}{name}: {found[1]}: {' '.join(found[2].split())}")
    kinds = ["lock", "atomic", "once", "thread"]
    print(f"{'':14}" + "".join(f"{k:>8}" for k in kinds))
    for directory in sorted({d for d, _ in counts}):
        print(f"{directory:14}" + "".join(f"{counts[directory, k]:8}" for k in kinds))
    print(f"{'total':14}" + "".join(f"{sum(n for (_, w), n in counts.items() if w == k):8}" for k in kinds))


if __name__ == "__main__":
    main()
