"""The data gate (eedata.py check): the repository's data/db, the source of the game's tables and rules.

(a) generated code: specs.json equals what specgen.py makes from the sources now, the generated Rust what cppgen.py,
    rustgen.py and rulesgen.py make, and every struct's size equals its static_assert (or the size its source states,
    for the one without one).
(b) files: data/db holds every table and rules document, and nothing else (no binary form, no stray file).
(c) content: every table compiles (each field known and in range, each reference an id of its table) and every rules
    document validates.
(d) mods: every name that mods may use is still there and names the same (modnames.py, mod_names.txt).
"""
import collections
import pathlib
import time

import binfmt
import modnames
import rules
import specgen
import tables
from textio import TextError

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
DB_TEXT = ROOT / 'data' / 'db'


def read_texts(folder, spec):
    """{table or rules document: text bytes} of a folder of text tables"""
    out = {}
    for n in [*spec['tables'], *rules.DOCS]:
        p = pathlib.Path(folder) / f'{n}{tables.text_ext(spec, n)}'
        if p.is_file():
            out[n] = p.read_bytes()
    return out


def check_generated(spec):
    """(a) -> ok"""
    import cppgen
    import rulesgen
    import rustgen
    ok = True
    made = [(specgen.SPECS, specgen.dumps(specgen.generate()), 'specs'),
            (cppgen.WORLD_OUT, cppgen.generate_world(spec), 'cppgen'),
            (rustgen.OUT, rustgen.generate(spec), 'rustgen')] + [(o, new, 'rulesgen') for o, new in rulesgen.outputs()]
    for out, new, cmd in made:
        if not out.exists() or out.read_bytes() != new:
            print(f'(a) FAIL {out.name} is stale: run eedata.py {cmd}')
            ok = False
    sizes = 0
    for s in spec['structs'].values():
        want, how = s['size_check'] or (None, None)
        if how is None:
            continue
        sizes += 1
        if want != s['size']:
            print(f'(a) FAIL {s["name"]}: layout {s["size"]} bytes, {how} says {want}')
            ok = False
    if ok:
        print(f'(a) {len(made)} generated files are current, {sizes} struct sizes match their sources')
    return ok


def check_files(folder, spec):
    """(b) -> ok"""
    want = {f'{n}{tables.text_ext(spec, n)}' for n in [*spec['tables'], *rules.DOCS]}
    have = {p.name for p in folder.iterdir()} if folder.is_dir() else set()
    for n in sorted(want - have):
        print(f'(b) FAIL {folder / n}: missing')
    for n in sorted(have - want):
        print(f'(b) FAIL {folder / n}: neither a table nor a rules document')
    if want == have:
        print(f'(b) {folder}: {len(want)} files, every table and rules document')
    return want == have


def check_content(texts, spec):
    """(c) -> ok"""
    c = tables.Content(texts, spec)
    names = tables.binary_tables(spec)
    good = 0
    for n in names:
        try:
            c.build(n)
            good += 1
        except (TextError, binfmt.FormatError) as e:   # the place is in the message
            print(f'(c) FAIL {n}: {e}')
    bad = []
    if good == len(names):   # the rules name rows of the tables
        bad = rules.check_all(texts, c, spec)
        for n, e in bad:
            print(f'(c) FAIL {n}.yaml: {e}')
    print(f'(c) {good}/{len(names)} tables compile' +
          (f', {len(rules.DOCS)} rules documents and the epochs\' media validate' if good == len(names) and not bad else ''))
    return good == len(names) and not bad


def run(a, spec):
    t0 = time.time()
    folder = pathlib.Path(a.text).resolve() if a.text else DB_TEXT
    ok = check_generated(spec)
    ok &= check_files(folder, spec)
    texts = read_texts(folder, spec)
    good = check_content(texts, spec)
    ok &= good and modnames.check(texts, spec)
    fields, size = collections.Counter(), collections.Counter()
    for s in spec['structs'].values():
        for f in s['fields']:
            fields[f['cls']] += 1
            size[f['cls']] += binfmt.SIZES[f['type']] * f['count']
    print('fields by class (all record layouts): ' + ', '.join(
        f'{k} {fields[k]} ({size[k]:,d} B)' for k in ('named', 'label', 'unused', 'pad')))
    print(f'{"PASS" if ok else "FAIL"} in {time.time() - t0:.0f} s')
    return 0 if ok else 1
