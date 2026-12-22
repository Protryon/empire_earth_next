"""ee_sim holds no locks. Run with python -I tools/port/sim_locks.py.

The simulation runs on one thread and its caller owns it. Whatever its host's threads
share, ee_game synchronizes. This check fails on a lock type (std, parking_lot,
ee_base::ts, or a crate that wraps one) named in ee_sim code that a non-test build
compiles. ALLOWED lists the files that still have one, with the number of names each
may contain. The numbers only go down: a file with fewer fails too, until its entry is
lowered or removed (docs/progress/sim-no-locks.md has each lock and its replacement).

A type of a lower crate can hold the lock instead, as ee_base's RandomStream does. The
check reads those crates, finds every type with a lock inside, however deep, and fails
where ee_sim names one that LOWER does not list. A process service that locks its own
table (ee_base's open files and debug output) is not the simulation's state and passes.

--list prints every remaining site. Aliases and macro expansions can hide a lock from
a source check, so review a new dependency or wrapper type as if it were one.
"""
import argparse
from collections import Counter
import importlib.util
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]


def load_census():
    spec = importlib.util.spec_from_file_location('sim_globals', Path(__file__).with_name('sim_globals.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


census = load_census()
SOURCE = census.CRATE + '/src/'

LOCK = re.compile(
    r'\b(?:\w*Mutex\w*|\w*RwLock\w*|ReadWriteLock|ReentrantLock\w*|ReentrantGuard|ReentrantArcGuard'
    r'|Condvar|Barrier|Semaphore|Spin[Ll]ock|ArcSwap\w*|arc_swap)\b')

ALLOWED = {
    'app/capture.rs': 3,
    'app/minimap_state.rs': 7,
    'app/sight_capture.rs': 2,
    'geom/collision.rs': 3,
    'geom/graphic_store.rs': 8,
    'geom/model_library.rs': 8,
    'tech/calamity_record.rs': 7,
    'units/audio.rs': 5,
    'units/notes/stream.rs': 5,
    'units/physics_save.rs': 2,
    'units/upgrade_media.rs': 8,
    "units/uu_note.rs": 2,
    'world/camera_targets.rs': 6,
    "world/game_hooks.rs": 5,
    'world/graphic_effects.rs': 5,
    'world/preload.rs': 5,
    'world/ui_posts.rs': 5,
    'world/view/header.rs': 4,
}


# The crates below ee_sim, and their lock-holding types that ee_sim still names. A type
# goes once ee_sim no longer names it. The sites are not counted.
CRATES = ('ee_base', 'ee_data', 'ee_models', 'ee_lua')
LOWER = {
    'ee_base::DrawNotice',
    'ee_base::Event',
    'ee_base::MessageThread',
    'ee_base::RandomStream',
    'ee_base::UnitTrace',
}

ITEM = re.compile(r'\b(struct|enum|union|type)\s+(\w+)')
PATH = re.compile(r'\b(' + '|'.join(CRATES) + r')\s*::\s*')


def lock_types(files):
    """{crate: names of its types that hold a lock, directly or through another type}."""
    held, parts = {}, {}
    for path, (text, code, spans) in files.items():
        crate = path.split('/')[1]
        for m in ITEM.finditer(code):
            if census.inside(m.start(), spans):
                continue
            end = census.end_of(code, m.end(), ';') if m[1] == 'type' else body_end(code, m.end())
            # a field that only a test build has does not count
            body = ''.join(c for i, c in enumerate(code[m.end():end], m.end()) if not census.inside(i, spans))
            if LOCK.search(body):
                held.setdefault(crate, set()).add(m[2])
            parts.setdefault(crate, []).append((m[2], set(re.findall(r'\w+', body))))
    for crate, items in parts.items():
        names = held.setdefault(crate, set())
        while True:
            more = {name for name, words in items if words & names} - names
            if not more:
                break
            names |= more
    return held


def body_end(code, start):
    """The end of a struct's or enum's fields: `;`, or the brace that closes them."""
    depth = 0
    for i in range(start, len(code)):
        if code[i] in '([{':
            depth += 1
        elif code[i] in ')]}':
            depth -= 1
            if not depth and code[i] == '}':
                return i + 1
        elif code[i] == ';' and not depth:
            return i
    return len(code)


def named(code, start):
    """The names at the end of the path or import tree that begins at `start`."""
    m = re.compile(r'(?:r#)?\w+|\*').match(code, start)
    if m:
        after = re.compile(r'\s*::\s*').match(code, m.end())
        # a type can be followed by its own functions: Path::Type::function
        yield m[0], m.start()
        if after:
            yield from named(code, after.end())
        return
    if code[start:start + 1] != '{':
        return
    depth, item = 0, True
    for i in range(start, len(code)):
        if code[i] == '{':
            depth += 1
        elif code[i] == '}':
            depth -= 1
            if not depth:
                return
        if depth == 1 and (code[i] == ',' or i == start):
            item = True
        elif depth == 1 and item and not code[i].isspace():
            item = False
            yield from named(code, i)


def lower_locks(sources, held):
    """(path, line, crate::Type) of each lock-holding type of a lower crate named in production code."""
    tests = test_modules(sources)
    for path in sorted(sources):
        if path in tests or not path.startswith(SOURCE):
            continue
        text, code, spans = sources[path]
        for m in PATH.finditer(code):
            if census.inside(m.start(), spans):
                continue
            for name, at in named(code, m.end()):
                if name == '*':
                    # a glob import names whatever the file goes on to use
                    names = sorted(held.get(m[1], set()) & set(re.findall(r'\w+', code)))
                else:
                    names = [name] if name in held.get(m[1], ()) else []
                for name in names:
                    yield path, text.count('\n', 0, at) + 1, f'{m[1]}::{name}'


def check_lower(rows, allowed):
    found = {name for _, _, name in rows}
    for path, line, name in rows:
        if name not in allowed:
            yield f'{path}:{line}: {name} holds a lock. Keep the state in the World, or synchronize in ee_game'
    for name in sorted(allowed - found):
        yield f'{name} is no longer used. Remove it from LOWER'


def prepare(files):
    sources = {}
    for path, text in files:
        code = census.clean(text)
        sources[path] = text, code, list(census.test_ranges(code, text))
    return sources


def lower_sources(root):
    """The lower crates' production files."""
    result = {}
    for crate in CRATES:
        folder = root / 'crates' / crate / 'src'
        found = prepare((p.relative_to(root).as_posix(), p.read_text(encoding='utf-8'))
                        for p in sorted(folder.rglob('*.rs')))
        tests = test_modules(found)
        result |= {path: source for path, source in found.items() if path not in tests}
    return result


def test_modules(sources):
    """Files that only a test build compiles, through any chain of modules."""
    owners = {}
    tests = {path for path in sources if census.test_file(path)}
    for path, (text, code, spans) in sources.items():
        for child, guarded in census.module_edges(path, text, code, spans):
            owners.setdefault(child, set()).add(None if guarded else path)
    while True:
        extra = {child for child, by in owners.items() if by <= tests | {None}} - tests
        if not extra:
            return tests
        tests |= extra


def locks(files):
    """(path, line, name) of each lock named in production code."""
    sources = prepare(files)
    tests = test_modules(sources)
    for path in sorted(sources):
        if path in tests or not path.startswith(SOURCE):
            continue
        text, code, spans = sources[path]
        for m in LOCK.finditer(code):
            if not census.inside(m.start(), spans):
                yield path, text.count('\n', 0, m.start()) + 1, m[0]


def check(rows, allowed):
    """One message for each file whose count differs from its entry."""
    found = Counter(path.removeprefix(SOURCE) for path, _, _ in rows)
    for path in sorted(found.keys() | allowed.keys()):
        have, limit = found[path], allowed.get(path, 0)
        if have > limit:
            yield f'{path}: {have} lock names, {limit} allowed. Synchronize in ee_game instead'
        elif have < limit:
            yield f'{path}: {have} lock names left of {limit}. Lower its entry in ALLOWED'


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--list', action='store_true', help='print every remaining site')
    args = ap.parse_args()
    files = list(census.sources(ROOT))
    rows = list(locks(files))
    lower = list(lower_locks(prepare(files), lock_types(lower_sources(ROOT))))
    if args.list:
        for path, line, name in rows + lower:
            print(f'{path}:{line}: {name}')
    problems = list(check(rows, ALLOWED)) + list(check_lower(lower, LOWER))
    for problem in problems:
        print('sim locks:', problem, file=sys.stderr)
    if problems:
        return 1
    print(f'sim locks: PASS ({len(rows)} names left in {len(ALLOWED)} files, {len(LOWER)} lower types)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
