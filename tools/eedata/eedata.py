"""eedata: the game's tables and rules as text (CSV / YAML): the gates over data/db and the code generated for them.

  python -I tools/eedata/eedata.py check [--text DIR]               the data gate (check.py): the generated code is
                                    current, data/db holds every table and rules document and nothing else, and all
                                    of it compiles and validates, and no name that mods may use is gone
  python -I tools/eedata/eedata.py cppgate [--text DIR] [--out DIR]
                                    the game's text compiler (crates/ee_data, its ee_data_gate program) against the
                                    Python one: every table, edited texts, rules documents and numbers (cppgate.py)
  python -I tools/eedata/eedata.py specs [--check]                  regenerate tools/eedata/specs.json
  python -I tools/eedata/eedata.py cppgen [--check]                 regenerate the dbworld constants (Rust)
  python -I tools/eedata/eedata.py rustgen [--check]                regenerate the table specs (Rust)
  python -I tools/eedata/eedata.py rulesgen [--check]               regenerate the rules code (Rust)
  python -I tools/eedata/eedata.py modnames [--accept-breaks]       freeze the names that mods may use (modnames.py)
  python -I tools/eedata/eedata.py extra TEXTDIR OUT [--units N] [--effects] [--epoch] [--front-epoch]
                                    [--options] [--rules-demo] [--civ]
                                    a scratch copy of the text tables with content past the original caps (the cap
                                    tests: extra.py)
  python -I tools/eedata/eedata.py doc epochs TEXTDIR [OUT.md]   a readable table of epochs.yaml (docgen.py)

--text defaults to the repository's data/db, the source of the tables: edit them there. The text carries only what the
game reads: fields nothing reads are not in it (the compiler writes zero or the spec's default), nor are empty rows
(holes: the compiler writes the table's hole record).
"""
import argparse
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import specgen    # noqa: E402

ROOT = HERE.parent.parent


def outside_repo(p):
    p = pathlib.Path(p).resolve()
    # build/ is git-ignored (scratch output): allowed; the rest of the repository is not
    if p.is_relative_to(ROOT) and not p.is_relative_to(ROOT / 'build'):
        sys.exit(f'{p} is inside the repository: scratch output goes to build/ or outside it')
    return p


def cmd_specs(a):
    new = specgen.dumps(specgen.generate())
    if a.check:
        ok = specgen.SPECS.read_bytes() == new
        print('specs.json is ' + ('up to date' if ok else 'STALE: run eedata.py specs'))
        sys.exit(0 if ok else 1)
    specgen.SPECS.write_bytes(new)
    print(f'-> {specgen.SPECS}')


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter, epilog=__doc__)
    sub = ap.add_subparsers(dest='cmd', required=True)

    p = sub.add_parser('check')
    p.add_argument('--text', help='the folder of text tables (default: the repository\'s data/db)')
    p = sub.add_parser('specs')
    p.add_argument('--check', action='store_true')
    p = sub.add_parser('cppgen')
    p.add_argument('--check', action='store_true')
    p = sub.add_parser('rustgen')
    p.add_argument('--check', action='store_true')
    p = sub.add_parser('rulesgen')
    p.add_argument('--check', action='store_true')
    p = sub.add_parser('modnames')
    p.add_argument('--accept-breaks', action='store_true', help='also take names off the list that the game lost')
    p = sub.add_parser('extra')
    p.add_argument('text')
    p.add_argument('out')
    p.add_argument('--units', type=int, default=0)
    p.add_argument('--effects', action='store_true')
    p.add_argument('--epoch', action='store_true')
    p.add_argument('--front-epoch', action='store_true')
    p.add_argument('--options', action='store_true')
    p.add_argument('--rules-demo', action='store_true')
    p.add_argument('--civ', action='store_true')
    p = sub.add_parser('doc')
    p.add_argument('what', choices=['epochs'])
    p.add_argument('text')
    p.add_argument('out', nargs='?')
    p = sub.add_parser('cppgate')
    p.add_argument('--text', help='the folder of text tables (default: the repository\'s data/db)')
    p.add_argument('--out', help='output folder (default build/eedata-cppgate)')
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding='utf-8', errors='replace')
    spec = specgen.load()
    if a.cmd == 'check':
        import check
        sys.exit(check.run(a, spec))
    if a.cmd == 'cppgen':
        import cppgen
        sys.exit(cppgen.run(a, spec))
    if a.cmd == 'rustgen':
        import rustgen
        sys.exit(rustgen.run(a, spec))
    if a.cmd == 'rulesgen':
        import rulesgen
        sys.exit(rulesgen.run(a))
    if a.cmd == 'modnames':
        import modnames
        sys.exit(modnames.run(a, spec))
    if a.cmd == 'doc':
        import docgen
        if a.out:
            outside_repo(a.out)
        sys.exit(docgen.run(a))
    if a.cmd == 'extra':
        import extra
        outside_repo(a.out)
        sys.exit(extra.run(a))
    if a.cmd == 'cppgate':
        import cppgate
        sys.exit(cppgate.run(a, spec))
    cmd_specs(a)


if __name__ == '__main__':
    main()
