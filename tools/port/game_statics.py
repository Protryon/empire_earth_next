#!/usr/bin/env python3
"""The statics of ee_game by directory and kind (docs/progress/rust-game1.md).

    python3 -I tools/port/game_statics.py [DIRECTORY]   # with a directory: its statics, one a line

Kinds: `lock` (a Mutex, RwLock, reentrant lock, or a type of ours with one in it), `atomic` (the same for atomics),
`once` (a OnceLock, or ui_objects.rs' OnePerRun, even when its value has locks of its own, or a constant), `thread` (thread_local). Test files, a
file's trailing test module and the items under `#[cfg(test)]` are left out. A text scan: our own types are looked up by
their names in all the crates, so two types of one name count as the worse one.
"""
import collections
import pathlib
import re
import sys

CRATES = pathlib.Path(__file__).resolve().parents[2] / "crates"
SOURCE = CRATES / "ee_game/src"
TEST_FILE = re.compile(r"tests?\.rs$|golden\.rs$|/tests/")
TEST_MODULE = re.compile(r"^#\[cfg\(test\)\]\s*\n(?:pub(?:\(\w+\))? )?mod \w+ \{", re.M)
STATIC = re.compile(r"^\s*(?:pub(?:\([a-z: ]+\))?\s+)?static\s+(\w+)\s*:\s*([^=;]+)", re.M)
STRUCT = re.compile(r"^\s*(?:pub(?:\([a-z: ]+\))?\s+)?struct\s+(\w+)[^;{(]*(\{.*?^\s*\}|\(.*?\);)", re.M | re.S)
TEST_ITEM = re.compile(r"#\[cfg\((?:test|all\(test\b[^\n]*)\)\]\s*(?:#\[[^\n]*\]\s*)*$")
LOCK = re.compile(r"\b(?:Reentrant)?Mutex\b|\bRwLock\b")
WORSE = ["once", "atomic", "lock"]


def structs() -> dict[str, str]:
    """The fields of every struct of the workspace, by name."""
    found = collections.defaultdict(str)
    for path in sorted(CRATES.rglob("src/**/*.rs")):
        for struct in STRUCT.finditer(path.read_text(encoding="utf-8")):
            found[struct[1]] += re.sub(r"//[^\n]*", "", struct[2])
    return found


def holds(type_text: str, fields: dict[str, str], seen: set[str]) -> str:
    """What a type has in itself: a lock, else an atomic, else nothing that changes (`once`)."""
    # A pointer to a function has no state.
    type_text = re.sub(r"\bfn\s*\([^()]*\)(?:\s*->\s*[^,}]*)?", "", type_text)
    if LOCK.search(type_text):
        return "lock"
    result = "atomic" if "Atomic" in type_text else "once"
    for name in set(re.findall(r"\b[A-Z]\w+", type_text)) & fields.keys() - seen:
        seen.add(name)
        result = max(result, holds(fields[name], fields, seen), key=WORSE.index)
    return result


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


def kind(before: str, type_text: str, fields: dict[str, str]) -> str:
    if in_thread_local(before):
        return "thread"
    if re.match(r"(?:std::sync::)?(?:OnceLock|OnePerRun)\b", type_text) and not LOCK.search(type_text):
        return "once"
    return holds(type_text, fields, set())


def main() -> None:
    wanted = sys.argv[1] if len(sys.argv) > 1 else None
    counts = collections.Counter()
    fields = structs()
    for path in sorted(SOURCE.rglob("*.rs")):
        name = path.relative_to(SOURCE).as_posix()
        if TEST_FILE.search(name):
            continue
        text = path.read_text(encoding="utf-8")
        cut = TEST_MODULE.search(text)
        text = text[: cut.start()] if cut else text
        directory = name.split("/")[0] if "/" in name else "(root)"
        for found in STATIC.finditer(text):
            before = text[: found.start()]
            if TEST_ITEM.search(before):
                continue
            which = kind(before, found[2], fields)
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
