"""ee_sim holds no locks. Run with python -I tools/port/sim_locks.py.

The simulation runs on one thread and its caller owns it. Whatever its host's threads
share, ee_game synchronizes. This check fails on a lock type (std, parking_lot,
ee_base::ts, or a crate that wraps one) named in ee_sim code that a non-test build
compiles. ALLOWED lists the files that still have one, with the number of names each
may contain. The numbers only go down: a file with fewer fails too, until its entry is
lowered or removed (docs/progress/sim-no-locks.md has each lock and its replacement).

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
    'ai/names_db.rs': 3,
    'ai/next_state.rs': 1,
    'ai/trace_line.rs': 3,
    'app/capture.rs': 3,
    'app/ghosts.rs': 1,
    'app/minimap.rs': 2,
    'app/minimap_state.rs': 7,
    'app/sight_capture.rs': 2,
    'astar/path_search.rs': 1,
    'astar/pm.rs': 1,
    'astar/pm_capture.rs': 1,
    'geom/collision.rs': 3,
    'geom/graphic_store.rs': 8,
    'geom/model_library.rs': 8,
    'tech/calamity_record.rs': 7,
    'terrain/field.rs': 1,
    'units/audio.rs': 5,
    'units/notes.rs': 1,
    'units/notes/stream.rs': 5,
    'units/physics_save.rs': 2,
    'units/upgrade_media.rs': 8,
    'units/uu_gather_tree.rs': 1,
    'units/uu_note.rs': 3,
    'world/camera_targets.rs': 6,
    'world/effects.rs': 8,
    'world/game_hooks.rs': 5,
    'world/game_log.rs': 7,
    'world/graphic_effects.rs': 5,
    'world/map.rs': 2,
    'world/preload.rs': 5,
    'world/ui_posts.rs': 5,
    'world/view/header.rs': 4,
}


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
    sources = {}
    for path, text in files:
        code = census.clean(text)
        sources[path] = text, code, list(census.test_ranges(code, text))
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
    rows = list(locks(census.sources(ROOT)))
    if args.list:
        for path, line, name in rows:
            print(f'{path}:{line}: {name}')
    problems = list(check(rows, ALLOWED))
    for problem in problems:
        print('sim locks:', problem, file=sys.stderr)
    if problems:
        return 1
    print(f'sim locks: PASS ({len(rows)} names left in {len(ALLOWED)} files)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
