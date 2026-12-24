"""Handles and record ids made from a bare number. Run with python -I tools/port/handle_numbers.py [-v].

A handle comes from the table that issued it. Code that makes one with `UnitHandle::from_u64(n)` or
`GoalId::from_raw(n)` can name a unit that is gone, or no unit at all, and the compiler cannot see it.
Only a save, a message, a fuzz target or the table itself has a reason to. This counts the places in all
crates, by crate, apart for code that only tests compile; -v lists those of the game.
docs/progress/typed-handles.md has the last count.
"""
import collections
import importlib.util
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
MAKE = re.compile(r'\b(\w+(?:Handle|Id|Ref|Key))::(?:from_u64|from_raw|list|known)\b')


def load_locks():
    spec = importlib.util.spec_from_file_location('sim_locks', Path(__file__).with_name('sim_locks.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


locks = load_locks()


def places(files):
    """(is it test code, path, line, type, source line) of each place."""
    prepared = locks.prepare(files)
    tests = locks.test_modules(prepared)
    for path, (text, code, spans) in prepared.items():
        for m in MAKE.finditer(code):
            line = code.count('\n', 0, m.start())
            yield (path in tests or locks.census.inside(m.start(), spans), path, line + 1, m[1],
                   text.split('\n')[line].strip())


def main(argv):
    files = ((p.relative_to(ROOT).as_posix(), p.read_text(encoding='utf-8'))
             for p in sorted((ROOT / 'crates').rglob('*.rs')))
    found = list(places(files))
    for test in False, True:
        crates = collections.Counter(row[1].split('/')[1] for row in found if row[0] == test)
        print('tests' if test else 'game', sum(crates.values()), dict(sorted(crates.items())))
    if '-v' in argv:
        for test, path, line, _, source in found:
            if not test:
                print(f'{path}:{line}: {source}')


if __name__ == '__main__':
    main(sys.argv[1:])
