"""The gate of the Rust text compiler (eedata.py cppgate): build ee_data's gate tool (crates/ee_data/src/gate.rs, bin
ee_data_gate: the compiler, rules loader and content dump the game calls) and run it over data/db (--text names another
folder): every table must compile to the bytes the Python compiler (tables.py, an independent implementation) makes of
it, the whole tree must load as the game loads it, rules included, and the edited texts of parity.py must give the same
bytes or an error in both.

Two results have no Python side and are compared with recorded ones (cppgate/golden.json): which edited rules documents
of rules_parity.py are accepted, and a sweep of number strings (a digest; it does not depend on the tables). Only the
verdict on a rules document is recorded, not what it loads as, so tuning data/db does not make the record stale.

Error messages are not compared (docs/MODERNIZATION_PLAN.md A6): the game reads YAML and CSV with crates
(serde-saphyr, csv) whose messages are their own; a refused text must only be refused by both. The game's YAML is
YAML 1.2, wider than the Python subset (textio.py), which stays the stricter gate: the cases in YAML_BEYOND_SUBSET
are refused by Python only.
"""
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile

import check
import rules
import tables

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT / 'tools'))
GOLDEN = HERE / 'cppgate' / 'golden.json'
# parity cases in YAML the game reads and the Python subset refuses (an anchor)
YAML_BEYOND_SUBSET = {'y_anchor'}


def cargo_build():
    """Builds the gate tool (ee_data's bin ee_data_gate: the game's text compiler, rules loader and content dump,
    called as the game calls them) -> its path."""
    import rust_build
    if rust_build.run_cargo(['build', '--release', '-p', 'ee_data', '--bin', 'ee_data_gate']):
        sys.exit('cargo build of ee_data_gate failed')
    tool = 'ee_data_gate.exe' if sys.platform == 'win32' else 'ee_data_gate'
    return rust_build.TARGET_DIR / 'release' / tool


def sha(b):
    return hashlib.sha256(b).hexdigest()


def run(a, spec):
    out = pathlib.Path(a.out or ROOT / 'build' / 'eedata-cppgate').resolve()
    out.mkdir(parents=True, exist_ok=True)
    text = pathlib.Path(a.text).resolve() if a.text else check.DB_TEXT
    exe = cargo_build()
    golden = json.loads(GOLDEN.read_text())
    texts = check.read_texts(text, spec)
    c = tables.Content(texts, spec)
    status = 0
    for n, e in rules.check_all(texts, c, spec):
        print(f'rules {n}: {e}')
        status = 1
    with tempfile.TemporaryDirectory(prefix='eedata-') as tmp:
        tmp = pathlib.Path(tmp)
        want = tmp / 'want'
        want.mkdir()
        for n in tables.binary_tables(spec):
            (want / f'{n}.dat').write_bytes(c.build(n))
        print('--- every table: the game\'s compiler vs the Python one', flush=True)
        status |= subprocess.run([str(exe), str(text), str(want)]).returncode
        print('--- the whole tree through the game\'s loader, rules included', flush=True)
        status |= subprocess.run([str(exe), '--dump-text', str(text), str(out / 'dump_text.json')]).returncode
        status |= run_parity(exe, spec, texts, tmp / 'parity', text)
        status |= run_rules_parity(exe, texts, tmp / 'rules', text, golden['rules'])
        status |= run_floats(exe, tmp, out, golden['floats'])
    print('PASS' if status == 0 else 'FAIL')
    return status


def run_batch(exe, flag, folder, cases, textdir, ext):
    folder.mkdir(parents=True)
    for name, table, text in cases:
        (folder / f'{name}__{table}{ext(table)}').write_bytes(text)
    return subprocess.run([str(exe), flag, str(folder), str(textdir)]).returncode


def outcomes(folder, names):
    out = {}
    for name in names:
        o, e = folder / f'{name}.out', folder / f'{name}.err'
        out[name] = o.read_bytes() if o.exists() else ('E', e.read_bytes())
    return out


def run_parity(exe, spec, texts, folder, textdir):
    """Edited texts: the compiled bytes must equal the Python compiler's, or both reject the text."""
    import parity
    from binfmt import FormatError
    from textio import TextError
    cs = parity.cases(texts)
    want = {}
    for name, table, text in cs:
        try:   # an edited epochs.yaml compiles into dbtechtree
            want[name] = tables.Content(dict(texts, **{table: text}), spec).build('dbtechtree' if table == 'epochs' else table)
        except (TextError, FormatError) as e:
            want[name] = e
    print('--- parity: edited texts, the game\'s compiler vs the Python one', flush=True)
    ext = lambda t: '.yaml' if spec['tables'][t]['format'] == 'yaml' else '.csv'
    if run_batch(exe, '--batch', folder, cs, textdir, ext):
        return 1
    got = outcomes(folder, [c[0] for c in cs])
    bad = errors = 0
    show = lambda v: f'{len(v)} bytes' if isinstance(v, bytes) else f'error: {v[1]!r}'
    for name, table, _ in cs:
        w, g = want[name], got[name]
        if isinstance(w, bytes) and isinstance(g, bytes):
            ok = w == g
        elif name in YAML_BEYOND_SUBSET and isinstance(g, bytes):
            ok = True   # the Python subset refuses it, the game's YAML reads it
        else:
            ok = not isinstance(w, bytes) and not isinstance(g, bytes)
            errors += ok
        if not ok:
            bad += 1
            print(f'  {name:22s} DIFFERS  Python {f"{len(w)} bytes" if isinstance(w, bytes) else "error: " + str(w)}  |  game {show(g)}')
    print(f'{len(cs) - bad}/{len(cs)} parity cases agree with Python ({errors} rejected by both, '
          f'{len(cs) - bad - errors} accepted with identical bytes)')
    return 1 if bad else 0


def run_rules_parity(exe, texts, folder, textdir, verdicts):
    """Edited rules documents: the game must accept and refuse the ones it is recorded to (cppgate/golden.json)."""
    import rules_parity
    docs = {n: texts[n] for n in [*rules.DOCS, 'epochs', 'dbcivilization']}
    cs = rules_parity.cases(docs)
    print('--- rules: edited documents, accepted or refused as recorded', flush=True)
    if run_batch(exe, '--rules-batch', folder, cs, textdir, lambda t: '.yaml'):
        return 1
    got = {n: 'accept' if isinstance(v, bytes) else 'refuse' for n, v in outcomes(folder, [c[0] for c in cs]).items()}
    bad = [n for n in sorted({*got, *verdicts}) if got.get(n) != verdicts.get(n)]
    for n in bad:
        print(f'  {n:22s} DIFFERS  recorded {verdicts.get(n)}  |  game {got.get(n)}')
    print(f'{len(got)} rules cases ({sum(v == "refuse" for v in got.values())} refused), {len(bad)} differ')
    return 1 if bad else 0


def float_cases():
    """A sweep of float strings: edge cases and random magnitudes (seeded: the same list each run)."""
    import random
    rnd = random.Random(0xEE0)
    cases = ['0', '-0', '0.0', '-0.0', '1', '1.5', '.5', '5.', '1e2', '1E2', '1e+2', '1e-2', '0.1', '0.2', '0.3',
             '3.4028235e38', '3.4028236e38', '1e39', '-1e39', '1.17549435e-38', '1.17549434e-38', '1.4e-45', '7e-46',
             '7.1e-46', '1e-50', '-1e-50', '1e99999', '1e-99999', '0e99999', '0e-99999', '1.0e0000000000000000001',
             '16777217', '16777219', '33554434', '9007199254740993', '1.00000017881393432617187499',
             '1.00000017881393432617187500', '1.00000017881393432617187501', '2.5e-1', '4.684328e-39', '.inf', '-.inf',
             '.nan', 'inf', '-inf', 'infinity', '-infinity', 'nan', 'NaN', 'Infinity', '.INF', '0x3f800000',
             '0X3F800000', '0x7fc00001', '0xffffffff', '0x100000000', '0x', 'abc', '', ' ', '1e', '1.2.3', '+', '-',
             '.', 'e5', '-.5', '+.5', '- 1', '1 2', '0x1p3', '1_000', ' 3.5 ', '\t2.5\t']
    for _ in range(12000):
        kind = rnd.randrange(6)
        if kind == 0:
            cases.append(repr(rnd.uniform(-1e6, 1e6)))
        elif kind == 1:   # random digits with a random exponent
            digits = ''.join(rnd.choice('0123456789') for _ in range(rnd.randrange(1, 18)))
            cases.append(f'{digits}e{rnd.randrange(-60, 60)}')
        elif kind == 2:   # a float's exact decimal expansion, nearby values
            f = rnd.uniform(1e-44, 1e38) if rnd.random() < 0.5 else 10 ** rnd.uniform(-44, 38)
            cases.append(format(f, '.25e'))
        elif kind == 3:
            cases.append(f'{rnd.randrange(0, 10**9)}.{rnd.randrange(0, 10**9):09d}')
        elif kind == 4:   # just past float boundaries: 2^k +- tiny
            k = rnd.randrange(-149, 128)
            cases.append(format(2.0 ** k * (1 + rnd.choice((-1, 1)) * 2 ** -rnd.randrange(23, 30)), '.40g'))
        else:
            cases.append(str(rnd.randrange(-2**31, 2**31)))
    return cases


def run_floats(exe, tmp, out, want):
    """The float sweep: the output (bits and messages) must have the recorded digest."""
    cases = float_cases()
    infile = tmp / 'floats.in'
    infile.write_text('\n'.join(cases), encoding='ascii', newline='\n')  # a CR would make every case no number
    outfile = out / 'floats.txt'
    if subprocess.run([str(exe), '--floats', str(infile), str(outfile)]).returncode:
        return 1
    digest = sha(outfile.read_bytes())
    ok = digest == want
    print(f'float sweep: {len(cases)} strings: {"as recorded" if ok else f"DIFFERS (sha256 {digest})"}', flush=True)
    return 0 if ok else 1
