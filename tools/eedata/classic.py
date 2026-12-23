"""classic: what *The Art of Conquest* changed in the tables of the original *Empire Earth* (docs/CLASSIC_MOD.md).

  python -I tools/eedata/classic.py compare SOURCE [SOURCE ...] [--out DIR]
        the original game's tables against data/db. A SOURCE is the original's Data/data.ssa, a folder of its db files
        (*.dat), or a folder of its tables as text in the converter's old format 2 (numbers for references); a table
        is taken from the first source that has it. Writes to DIR (default build/classic): summary.md, and
        differences.csv with every field that differs (of a list, the entries only that game has).
        Both hold the game's data: they are never committed.
  python -I tools/eedata/classic.py mod SOURCE [--out DIR]
        the mod that makes data/db the original game's, from the original's data.ssa or its db files, into DIR
        (default mods/Empire Earth Classic, which is committed). LEFT lists what it leaves as it is.
  python -I tools/eedata/classic.py check SOURCE [--mod DIR]
        data/db with the mod against the original: every difference that LEFT does not list is told, and fails it.
        It runs the mod with ee_mods (cargo build --release -p ee_mods first)
  python -I tools/eedata/classic.py selftest
        the reader and the comparison on tables made from data/db, in the original's layouts

Rows are matched by their number (a technology by its mID), as the game and its mods know them. The records of the
original are older revisions of Art of Conquest's: OLDER lists every difference.
"""
import argparse
import collections
import copy
import csv
import json
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import binfmt     # noqa: E402
import ssa        # noqa: E402
import tables     # noqa: E402
from textio import parse_yaml   # noqa: E402

ROOT = HERE.parent.parent
TECHS = 'dbtechtree'
NEVER = 'never'

# The original's records where they differ from Art of Conquest's: the size, the fields it lacks, how far the fields
# from one offset (of Art of Conquest's record) up to another lie before theirs, and its own fields.
OLDER = {
    'EEUnitClassRecord': dict(
        size=1948, lacks=['mCanMoveInSpace', 'mPackedType', 'mRemainsType', 'mHasSpecialAttack'],
        moved=[(748, 750, 1), (898, 899, 1), (1156, 1960, 8)], own=[('mPopLimitBonus', 800, 's32', 1)]),
    'EETechTreeRecord': dict(
        size=264, lacks=['mAvailableWithEpoch', 'mResearchedWithEpoch', 'mTitleID'], moved=[(252, 268, 4)], own=[]),
    'EEEventEffect': dict(size=68, lacks=['mRunOnLoad'], moved=[], own=[]),
    'EECivilizationCategoryEntry': dict(size=416, lacks=[], moved=[], own=[], counts={'mLevels': 37}),
}


class ClassicError(Exception):
    pass


def older_spec(spec, changes=OLDER):
    """The specs with the original's record layouts: the fields the game reads, at their places."""
    out = copy.deepcopy(spec)
    out['holes'] = {}   # {table: an empty row's values}
    for name, d in changes.items():
        st = out['structs'][name]
        fields = []
        for f in binfmt.exported(st['fields']):
            if f['name'] in d['lacks']:
                continue
            f['off'] -= next((by for a, b, by in d['moved'] if a <= f['off'] < b), 0)
            f['count'] = d.get('counts', {}).get(f['name'], f['count'])
            fields.append(f)
        for n, off, typ, count in d['own']:
            fields.append(dict(name=n, member=n, off=off, type=typ, count=count, cls='named', comment=''))
        st['size'], st['fields'] = d['size'], sorted(fields, key=lambda f: f['off'])
    for name in tables.binary_tables(spec):
        tspec = spec['tables'][name]
        st = spec['structs'][tspec['struct']]
        hole, own = {}, {}
        _put_record(hole, binfmt.exported(st['fields']), binfmt.hole_record(tspec, st))
        old = binfmt.exported(out['structs'][tspec['struct']]['fields'])
        _put_record(own, old, bytes(out['structs'][tspec['struct']]['size']))
        out['holes'][name] = {f: hole.get(f, 0) for f in own}
    return out


# ---- the db files ----

def parse(name, data, spec):
    """A db file -> [(epoch or None, place, record, lead strings, list)]; an epoch's own record has the place None."""
    tspec = spec['tables'][name]
    size, kind = spec['structs'][tspec['struct']]['size'], tspec['container']
    at, out = 0, []

    def take(n):
        nonlocal at
        if at + n > len(data):
            raise ClassicError(f'{name}: the file ends at byte {len(data)}, inside a record')
        at += n
        return data[at - n:at]

    def u32():
        return struct.unpack('<I', take(4))[0]

    def ints():
        n = u32()
        return list(struct.unpack(f'<{n}i', take(4 * n)))

    if kind in ('count', 'lead'):
        # (dbrandommap's file has a group's count in front of the rows' count)
        if name == 'dbrandommap' and len(data) >= 8 and len(data) == 8 + size * struct.unpack_from('<I', data, 4)[0]:
            at = 4
        strings = binfmt.lead_count(tspec) if kind == 'lead' else 0
        for i in range(u32()):
            lead = [take(u32()) for _ in range(strings)]
            out.append((None, i, take(size), lead, []))
    elif kind == 'fixed':
        if len(data) % size:
            raise ClassicError(f'{name}: {len(data)} bytes are not a multiple of its {size}-byte record')
        out = [(None, i, take(size), [], []) for i in range(len(data) // size)]
    elif kind == 'events':
        while at < len(data):
            out.append((None, len(out), take(size), [], ints()))
    elif kind == 'techtree':
        epoch = 0
        while at < len(data):
            n = u32()
            out.append((epoch, None, take(size), [], ints()))
            out += [(epoch, i, take(size), [], ints()) for i in range(n)]
            epoch += 1
    else:
        raise ClassicError(f'{name}: unknown container {kind}')
    if at != len(data):
        raise ClassicError(f'{name}: {len(data) - at} bytes are left after the last record')
    return out


def empty_record(rows):
    """The record of the empty rows: the converter left the same bytes in all of them, most of them 0xCC."""
    count = collections.Counter(rec for _, _, rec, lead, lst in rows if not any(lead) and not lst)
    for rec, n in count.most_common(1):
        if n >= 2 and (rec.count(0xCC) >= 4 or n * 10 >= len(rows)):
            return rec
    return None


def lead_names(tspec):
    out = []
    for n in tspec.get('lead', []):
        base, _, count = n.rstrip(']').partition('[')
        out += [f'{b}[{k}]' if count else b for b in base.split('|') for k in range(int(count or 1))] \
            if '|' not in base else [f'{b}[{k}]' for k in range(int(count)) for b in base.split('|')]
    return out


def text_of(raw):
    return raw.split(b'\0')[0].decode('cp1252' if not _is_utf8(raw.split(b'\0')[0]) else 'utf-8')


def _is_utf8(raw):
    try:
        raw.decode('utf-8')
        return True
    except UnicodeDecodeError:
        return False


def from_file(name, data, spec):
    """A db file -> {key: {field: value}} of its rows that are not empty (_key)."""
    tspec = spec['tables'][name]
    fields = binfmt.exported(spec['structs'][tspec['struct']]['fields'])
    rows = parse(name, data, spec)
    empty = empty_record(rows)
    leads = lead_names(tspec)
    named = tables._row_names(spec, name)
    out = {}
    for epoch, place, rec, lead, lst in rows:
        if (rec == empty and not any(lead) and not lst) or (named and place not in named):
            continue
        row = {}
        _put_record(row, fields, rec)
        if row == spec['holes'][name] and not any(lead) and not lst:
            continue
        row.update({n: text_of(s) for n, s in zip(leads, lead)})
        if 'list' in tspec:
            row[tspec['list'][0]] = lst
        _add(out, name, epoch, place, row)
    return out


def _put_record(row, fields, rec):
    for f in fields:
        v = binfmt.field_value(f, rec)
        _put(row, f['name'], text_of(v[0]) if f['type'] == 'str' else v)


def _put(row, name, v):
    """Arrays by their elements, floats as their 32 bits."""
    if isinstance(v, (list, tuple)):
        for i, x in enumerate(v):
            _put(row, f'{name}[{i}]', x)
    else:
        row[name] = v


def _add(out, name, epoch, place, row):
    if epoch is not None:
        row['(epoch)'] = epoch
    key = ('epoch', epoch) if epoch is not None and place is None else row['mID'] if name == TECHS else place
    if key in out:
        raise ClassicError(f'{name}: two rows have the number {key}')
    out[key] = row


# ---- the tables as text, format 2 ----

def _value(f, s):
    s = str(s)
    if f['type'] == 'str':
        return s
    if f['type'] in ('f32', 'pair_f32'):
        return struct.unpack('<I', struct.pack('<f', float(s)))[0]
    return int(s, 0)


def from_text(name, text, spec):
    """A table's text in format 2, whose references are numbers -> as from_file."""
    tspec = spec['tables'][name]
    fields = {f['name']: f for f in binfmt.exported(spec['structs'][tspec['struct']]['fields'])}
    lst, leads = tspec.get('list', [None])[0], {n.split('[')[0] for n in lead_names(tspec)}
    out, hole = {}, spec['holes'][name]

    def add(epoch, place, r):
        if place is None or any(v != hole.get(f, '') and v != [] for f, v in r.items()):
            _add(out, name, epoch, place, r)

    def row(record):
        r = {}
        for k, v in record.items():
            if k == lst:
                r[k] = [int(str(x)) for x in v]
            elif k in leads:
                _put(r, k, [str(x) for x in v] if isinstance(v, list) else str(v))
            elif k.split('[')[0] in fields:
                f = fields[k.split('[')[0]]
                conv = lambda x: [conv(y) for y in x] if isinstance(x, list) else _value(f, x)   # noqa: E731
                _put(r, k, conv(v))
            elif k != 'row':
                raise ClassicError(f'{name}: the original has no field {k}')
        return r

    if text.startswith('#eedata'):
        lines = [v for v in text.splitlines() if not v.startswith('#')]
        for rec in csv.DictReader(lines):
            add(None, int(rec['row']), row({k: v for k, v in rec.items() if v != '' or k in fields}))
        return out
    doc = parse_yaml(text)
    if name == TECHS:
        for i, e in enumerate(doc['epochs']):
            add(i, None, row(e['epoch']))
            for n in e.get('nodes') or []:
                add(i, int(str(n['row'])), row(n))
    else:
        for rec in doc['records']:
            add(None, int(str(rec['row'])), row(rec))
    return out


def load(sources, spec):
    """The original's tables from the sources -> {table: ({key: row}, the source's name)}."""
    out, names = {}, tables.binary_tables(spec)
    for source in map(pathlib.Path, sources):
        if source.is_file():
            entries, _, data = ssa.read_ssa(source)
            entries = {n.lower().replace('\\', '/'): v for n, v in entries.items()}
            found = {n: ssa.entry_bytes(data, *entries[f'db/{n}.dat']) for n in names if f'db/{n}.dat' in entries}
        else:
            found = {n: p for n in names for x in ('.dat', '.csv', '.yaml') if (p := source / (n + x)).is_file()}
        if not found:
            raise ClassicError(f'{source}: no db table in it')
        for n, what in found.items():
            if n in out:
                continue
            if isinstance(what, bytes) or what.suffix == '.dat':
                rows = from_file(n, what if isinstance(what, bytes) else what.read_bytes(), spec)
            else:
                rows = from_text(n, what.read_text(encoding='utf-8'), spec)
            out[n] = (rows, source.name)
    return out


def texts_of(folder):
    """data/db's files (the rules documents too: a table asks them for the attributes' names)."""
    return {p.stem: p.read_bytes() for p in pathlib.Path(folder).iterdir() if p.suffix in ('.csv', '.yaml')}


def load_ours(spec, folder=ROOT / 'data' / 'db'):
    """data/db compiled -> ({table: {key: row}}, {table: {key: id}})."""
    content = tables.Content(texts_of(folder), spec)
    rows, ids = {}, {'epochs': {k: i for i, k in content.index('epochs').items()}}
    for n in tables.binary_tables(spec):
        ids[n] = {k: i for i, k in content.index(n).items()}
        every = {}
        tspec = spec['tables'][n]
        st = spec['structs'][tspec['struct']]
        fields, empty = binfmt.exported(st['fields']), binfmt.hole_record(tspec, st)
        for epoch, place, rec, lead, lst in parse(n, content.build(n), spec):
            if n == TECHS and place is not None and rec == empty:
                continue
            row = {}
            _put_record(row, fields, rec)
            row.update({m: text_of(s) for m, s in zip(lead_names(tspec), lead)})
            if 'list' in tspec:
                row[tspec['list'][0]] = lst
            if n == TECHS or place in ids[n]:
                _add(every, n, epoch, place, row)
        rows[n] = every
    return rows, ids


# ---- the comparison ----

# A unit's technologies: an array of which the first mNumAttributes count. Compared as what each game's list has more.
LISTS = {'dbobjects': ('mAttributes', 'mNumAttributes')}
UNWRITTEN = 0xcccccccc   # memory the game's own converter never wrote
SAME = 2e-7   # floats this close are one number, rounded differently by the two games' converters


def gather(name, rows):
    """The arrays of LISTS as lists: {key: row} -> the same."""
    if name not in LISTS:
        return rows
    field, count = LISTS[name]
    out = {}
    for k, row in rows.items():
        n = row.get(count, 0)
        out[k] = {f: v for f, v in row.items() if f.split('[')[0] not in (field, count)}
        out[k][field] = [row[f'{field}[{i}]'] for i in range(n) if f'{field}[{i}]' in row]
    return out


def number(bits):
    return struct.unpack('<f', struct.pack('<I', bits))[0]


def only_in(a, b):
    """The entries of list a that b lacks, in order."""
    left = collections.Counter(b)
    out = []
    for x in a:
        if left[x]:
            left[x] -= 1
        else:
            out.append(x)
    return out


def epochs_of(rows):
    return sum(1 for k in rows if isinstance(k, tuple))


def shown(field, v, floats, refs, ids, own, epochs):
    """A value for the reader: a reference by its row's id, a float as one."""
    base = field.split('[')[0]
    if isinstance(v, list):
        ref = refs.get('@list')
        return ' '.join(_name(ref, x, ids, own) if ref else str(x) for x in v)
    if base in floats and isinstance(v, int):
        return format(number(v), '.7g')
    ref = refs.get(base)
    if ref and isinstance(v, int):
        if ref.get('never') and v == epochs:
            return NEVER
        return _name(ref, v, ids, own)
    return v


def _name(ref, v, ids, own):
    if v in (-1, 0xffffffff) or v in ref.get('none', []) or (ref.get('from_one') and v == 0):
        return 'none'
    at = v - (1 if ref.get('from_one') else 0)
    table = TECHS if ref['table'] == 'epochs' else ref['table']
    if ref['table'] == 'epochs':
        return ids['epochs'].get(at, str(v))
    return ids.get(table, {}).get(at) or own.get(table, {}).get(at) or f'{table}#{at}'


NAME_FIELDS = ('label', 'mName', 'rowName', 'mFileName')


def name_of(row):
    return next((row[f] for f in NAME_FIELDS if row.get(f)), '')


def compare(theirs, ours, ids, spec, older):
    """-> {table: result}: the rows only one game has, and the fields of the others that differ."""
    out = {}
    own = {t: {k: f'"{name_of(r)}"' for k, r in rows.items() if not isinstance(k, tuple) and k not in ids[t]}
           for t, (rows, _) in theirs.items()}
    for t, (base, source) in sorted(theirs.items()):
        mine, tspec = gather(t, ours[t]), spec['tables'][t]
        base = gather(t, base)
        fields = spec['structs'][tspec['struct']]['fields']
        floats = {f['name'] for f in fields if f['type'] in ('f32', 'pair_f32')}
        labels = {f['name'] for f in fields if f['cls'] == 'label'}
        refs = {k.split('[')[0]: v for k, v in tspec.get('refs', {}).items()}
        used = {int(k): set(v) for k, v in tspec.get('row_fields', {}).items()}
        their_fields = {f['name'] for f in binfmt.exported(older['structs'][tspec['struct']]['fields'])}
        only_in_aoc = {f['name'] for f in binfmt.exported(fields)} - their_fields
        epochs = (epochs_of(base), epochs_of(mine)) if t == TECHS else \
            tuple(epochs_of(x[TECHS]) for x in ({k: v[0] for k, v in theirs.items()}, ours) if TECHS in x)
        epochs = epochs if len(epochs) == 2 else (14, 15)
        r = dict(source=source, rows=(len(base), len(mine)), ours=[k for k in mine if k not in base],
                 theirs=[k for k in base if k not in mine], fields=[], raw=[], rounded=0,
                 aoc_fields=collections.Counter())
        for k in base:
            if k not in mine:
                continue
            for f in {**base[k], **mine[k]}:
                b = f.split('[')[0]
                if isinstance(k, int) and used.get(k) and b not in used[k] and b not in labels:
                    continue   # (dbworld: a column no reader of this row asks for)
                x, y = base[k].get(f), mine[k].get(f)
                if b in only_in_aoc or x is None:
                    r['aoc_fields'][b] += y not in (0, None, '')
                    continue
                if y is None:
                    if x not in (0, ''):
                        r['fields'].append((k, f, x, None))
                    continue
                if x == y or UNWRITTEN in (x, y):
                    continue
                if b in floats and abs(number(x) - number(y)) <= SAME * abs(number(x)):
                    r['rounded'] += 1
                    continue
                if isinstance(x, str) and y.lower() == x.lower() + '.sst':
                    continue   # (the original's texture names have no ending)
                if isinstance(x, list):
                    x, y = only_in(x, y), only_in(y, x)
                    if not x and not y:
                        r['fields'].append((k, f, '(another order)', ''))
                        continue
                view = [shown(f, v, floats, refs, ids, own, n) for v, n in zip((x, y), epochs)]
                if view[0] == view[1]:
                    continue
                r['fields'].append((k, f, *view))
                r['raw'].append((k, f, base[k][f]))
        out[t] = r
    return out


def report(results, theirs, ours, ids, spec, out):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    lines = ['# The original Empire Earth against data/db', '',
             'Made by tools/eedata/classic.py. Game data: do not commit.', '',
             '| Table | Rows there | Rows here | Only here | Only there | Same row, differs | Fields | Rounding '
             '| Source |',
             '|---|--:|--:|--:|--:|--:|--:|--:|---|']
    detail = []
    with open(out / 'differences.csv', 'w', newline='', encoding='utf-8') as f:
        w = csv.writer(f)
        w.writerow(['table', 'row', 'id', 'field', 'original', 'here'])
        for t, r in results.items():
            base, name = theirs[t][0], lambda k: ids['epochs'][k[1]] if isinstance(k, tuple) else ids[t].get(k, '')
            for k in r['ours']:
                w.writerow([t, k, name(k), '(row)', '', name_of(ours[t][k])])
            for k in r['theirs']:
                w.writerow([t, k, '', '(row)', name_of(base[k]), ''])
            for k, field, x, y in r['fields']:
                w.writerow([t, k, name(k), field, x, y])
            rows = len({k for k, *_ in r['fields']})
            lines.append(f'| {t} | {r["rows"][0]} | {r["rows"][1]} | {len(r["ours"])} | {len(r["theirs"])} | {rows} | '
                         f'{len(r["fields"])} | {r["rounded"]} | {r["source"]} |')
            count = collections.Counter(f.split('[')[0] for _, f, *_ in r['fields'])
            detail += ['', f'## {t}', '']
            if count:
                detail.append('Fields: ' + ', '.join(f'{f} {n}' for f, n in count.most_common(24)) + '.')
            used = {f: n for f, n in r['aoc_fields'].items() if n}
            if used:
                detail.append('Fields only Art of Conquest has, with a value in shared rows: '
                              + ', '.join(f'{f} {n}' for f, n in used.items()) + '.')
            for title, keys, rows in (('Only here', r['ours'], ours[t]), ('Only there', r['theirs'], base)):
                if keys:
                    detail.append(f'{title}: ' + ', '.join(f'{name_of(rows[k]) or k}' for k in keys) + '.')
    missing = [n for n in tables.binary_tables(spec) if n not in results]
    if missing:
        lines += ['', f'Not compared, no source has them ({len(missing)}): ' + ', '.join(missing) + '.']
    (out / 'summary.md').write_text('\n'.join(lines + detail) + '\n', encoding='utf-8')
    return lines


# ---- the mod ----

# What the mod leaves as Art of Conquest has it, with why. The keys are tables or table.field.
LEFT = {
    'dbuiback': 'the screens are this game\'s own', 'dbuicontrolevents': 'the same', 'dbuicontrols': 'the same',
    'dbuifonts': 'the same', 'dbuiformevents': 'the same', 'dbuiforms': 'the same', 'dbuihotkey': 'the same',
    'dbobjects.mPopLimitBonus': 'the original adds it to a sum that nothing reads; this game has no such field',
    'dbterraingraytextures': 'scripts have no word for it; its rows belong to Mars, which no map has then',
    'dbpremadecivs.mChecksum': 'the game makes it from the civilization\'s upgrades',
    'dbfamily.mDamage': 'the damage against the families that only Art of Conquest has',
    'dbworld': 'its differences are this game\'s own; the rows only Art of Conquest has do nothing by themselves',
    'dbcpbehavior': 'settings of the original\'s computer player, which this game does not have',
}
STRINGS_AT = ROOT / 'crates' / 'ee_base' / 'src' / 'string_ids.rs'
ROWS_LEFT = {
    ('dbtechtree', 1081): 'a hero for tests, which nothing makes',
    ('dbunitset', 0): 'a set of nothing, which nothing names',
}
WORDS_AT = ROOT / 'crates' / 'ee_mods' / 'src' / 'kinds.rs'
RENAMES = ('mName', 'label', 'rowName')
WIDTH = 120
# The mod's files after main.lua, in the order they run: the tables whose rows they change, and what they say first.
# What is left out goes after the changes, which still name it, and the names go last: a row is found by its own.
FILES = [
    ('events.lua', ['dbevents'], """What the events (a technology researched, an epoch reached) no longer do.
An effect has no name: "@..." is its id in data/db/dbeffects.csv."""),
    ('technologies.lua', ['dbtechtree'], 'Technologies.'),
    ('units.lua', ['dbobjects', 'dbanimals', 'dbunitset'], 'Units, animals and the sets of units.'),
    ('looks.lua', ['dbbuttons', 'dbgraphics', 'dbgfxeffects', 'dbterrain'],
     'Buttons, models, graphic effects and terrain.'),
    ('left_out.lua', [], "What The Art of Conquest added."),
    ('civilizations.lua', [], """The premade civilizations with the upgrades they had.
The Art of Conquest gave each a special power."""),
    ('names.lua', [], 'The names that The Art of Conquest changed.'),
]
# Numbers that name rows though the text tables do not say so: a unit's commands are buttons.
MORE_REFS = {('dbobjects', f'mCommand{n}'): 'dbbuttons' for n in range(9)}
# Said of the rows that one change is made to.
SAID = {
    ('dbobjects', 'mShellHoleEffect'): 'They leave no hole in the ground.',
    ('dbobjects', 'mBloodStainEffect'): 'They leave no blood.',
    ('dbobjects', 'mCommand0'): 'The first command button of these aircraft and guns.',
}
SHARED = 3   # a change made to this many rows is written once
SETS = {'mUnitTypes': -1, 'mFamilies': 0}   # a unit set's lists, with what an empty place holds


def lua(v):
    """A value of a table as Lua writes it."""
    return json.dumps(v, ensure_ascii=False) if isinstance(v, str) else str(v)


def lua_float(bits):
    """The shortest number that is these 32 bits."""
    v = number(bits)
    short = (float(f'{v:.{n}g}') for n in range(1, 10))
    return repr(next(x for x in short if struct.unpack('<I', struct.pack('<f', x))[0] == bits))


def mod_name(row):
    """The name a script knows a row by (`row_name` in crates/ee_mods/src/table.rs)."""
    return row.get('label') or row.get('mName') or ''


def packed(start, entries, end):
    """`start entry, entry, ... end` in one line, or with the entries in as few lines as hold them."""
    line = f'{start} {", ".join(entries)} {end}'
    if len(line) <= WIDTH:
        return [line]
    lines = ['   ']
    for e in entries:
        if len(lines[-1]) + len(e) + 2 > WIDTH:
            lines.append('   ')
        lines[-1] += f' {e},'
    return [start, *lines, end]


def random_maps(data):
    """The names of a Data folder's random maps."""
    return {p.stem for p in (data / 'Random Map Scripts').glob('*.rmv')}


def civilizations(source, theirs):
    """The original's premade civilizations as ee.add_civilization takes them: the lines."""
    entries, _, data = ssa.read_ssa(source)
    files = {n.lower().replace('\\', '/'): e for n, e in entries.items()}
    keys = {int(n): k.lower() for k, n in re.findall(r'^\s*IDS_(\w+) = (\d+),', STRINGS_AT.read_text('utf-8'), re.M)}
    rules = parse_yaml((ROOT / 'data' / 'db' / 'civbuilder.yaml').read_text(encoding='utf-8'))
    levels = {int(a['level']): int(a['name']) for a in rules['attributes']}
    categories = [row for _, row in sorted(theirs['dbcivilization'][0].items()) if row['mIndex'] > 0]
    out = []
    for _, civ in sorted(theirs['dbpremadecivs'][0].items(), key=lambda kv: kv[1]['mIndex']):
        name = civ['mFileName']
        file = ssa.entry_bytes(data, *files[f'civilizations/{name.lower()}.civ'])
        at = 4 + struct.unpack_from('<I', file)[0]
        count, = struct.unpack_from('<I', file, at)
        out += [f'ee.add_civilization({lua(name)}, {{',
                f'    name = {lua(keys[civ["mNameID"]])}, era = {lua(keys[civ["mEraNameID"]])},', '    upgrades = {']
        for upgrade in struct.unpack_from(f'<{count}I', file, at + 4):
            category, level = categories[upgrade >> 6], upgrade & 63
            out.append(f'        {{ {lua(category["label"])}, {lua(keys[levels[level]])} }},')
        out += ['    },', '})']
    return out


class Names:
    """How the mod names the rows of data/db."""

    def __init__(self, ours, ids, words):
        self.ours, self.ids, self.words, self.bare = ours, ids, words, []
        self.count = {t: collections.Counter(mod_name(row).lower() for row in rows.values())
                      for t, rows in ours.items()}

    def row(self, t, k):
        """By its name, or by its id where it has none of its own."""
        name = mod_name(self.ours[t][k])
        if name and self.count[t][name.lower()] == 1 and name[0] not in '#@':
            return lua(name)
        return lua(f'@{self.ids[t][k]}')

    def number(self, t, v, declared=True):
        """The row that a field holding v names."""
        if v in (-1, 0xffffffff):
            return 'none'
        k = next((k for k in (v, ('epoch', v)) if k in self.ours[t]), None)
        if k is None:
            self.bare.append((t, v))
            return f'{v} --[[ no such {self.words.get(t, "row")} ]]'
        return self.row(t, k) if declared else f'{self.words[t]} {self.row(t, k)}'


def set_loses(ours, field, changes):
    """The values a unit set's list no longer holds, when the changes {place: value} do no more than empty the places
    that hold them; else None."""
    held = [ours[f'{field}[{i}]'] for i in range(len([f for f in ours if f.startswith(field + '[')]))]
    gone = []
    for i, v in sorted(changes.items()):
        if v != SETS[field] or held.index(held[i]) != i:
            return None
        gone.append(held[i])
        held[i] = v
    return gone


def table_changes(t, r, names, ours, spec):
    """-> (the lines that change a table's rows, those that name them anew, how many rows)."""
    tspec, word = spec['tables'][t], names.words[t]
    types = {f['name']: f['type'] for f in spec['structs'][tspec['struct']]['fields']}
    refs = {f.split('[')[0]: v['table'] for f, v in tspec.get('refs', {}).items() if v['table'] != 'epochs'}
    mine = gather(t, ours[t])

    def value(b, v):
        table = refs.get('@list' if b == tspec.get('list', [None])[0] else b)
        if table:
            return names.number(table, v)
        if (t, b) in MORE_REFS:
            return names.number(MORE_REFS[t, b], v, declared=False)
        kind = types.get(b)
        return lua_float(v) if kind in ('f32', 'pair_f32') else str(bool(v)).lower() if kind == 'bool' else lua(v)

    rows, renames = collections.defaultdict(dict), []
    for k, f, v in r['raw']:
        if f'{t}.{f.split("[")[0]}' in LEFT or isinstance(k, tuple):
            continue
        rows[k][f] = v
    single, whole, offers, loses = {}, collections.defaultdict(list), collections.defaultdict(list), []
    for k, values in rows.items():
        arrays = collections.defaultdict(dict)
        single[k] = {}
        for f, v in values.items():
            b = f.split('[')[0]
            if f in RENAMES:
                renames.append((k, f, v))
            elif isinstance(v, list):
                gone = only_in(mine[k][f], v)
                rest_is_same = [x for x in mine[k][f] if x not in gone] == v
                shown = [value(b, x) for x in (gone if rest_is_same else v)]
                if (t, b) == ('dbobjects', LISTS['dbobjects'][0]):
                    offers['offers_no_longer' if rest_is_same else 'offers', tuple(shown)].append(names.row(t, k))
                elif t == 'dbevents' and rest_is_same:
                    loses += packed(f'runs_no_longer({names.row(t, k)}, {{', shown, '})')
                else:
                    whole[k].append(f'{b} = {{ {", ".join(value(b, x) for x in v)} }}')
            elif '[' in f:
                arrays[b][int(f.split('[')[1][:-1])] = v
            else:
                single[k][b] = value(b, v)
        for b, changes in arrays.items():
            gone = set_loses(ours[t][k], b, changes) if t == 'dbunitset' and b in SETS else None
            if gone:
                loses += packed(f'holds_no_longer({names.row(t, k)}, "{b}", {{', [value(b, x) for x in gone], '})')
            else:
                whole[k].append(f'{b} = {{ {", ".join(f"[{i + 1}] = {value(b, v)}" for i, v in changes.items())} }}')
    # a change that several rows share, and the changes that the same rows share
    sharing, groups = collections.defaultdict(list), collections.defaultdict(list)
    for k, fields in single.items():
        for change in fields.items():
            sharing[change].append(k)
    for change, keys in sharing.items():
        if len(keys) >= SHARED:
            groups[tuple(keys)].append(change)
            for k in keys:
                del single[k][change[0]]
    lines = []
    for keys, changes in groups.items():
        lines += ['', *(f'-- {SAID[t, f]}' for f, _ in changes if (t, f) in SAID)]
        change = ', '.join(f'{f} = {v}' for f, v in changes)
        lines += packed(f'each({word}, {{ {change} }}, {{', [names.row(t, k) for k in keys], '})')
    lines += [''] if lines else []
    for k in rows:
        entries = whole[k] + [f'{f} = {v}' for f, v in single[k].items()]
        if entries:
            line = f'{word} {names.row(t, k)} {{ {", ".join(entries)} }}'
            lines += [line] if len(line) <= WIDTH else \
                [f'{word} {names.row(t, k)} {{', *(f'    {e},' for e in entries), '}']
    lines += [''] if loses else []
    lines += loses
    for (call, technologies), units in offers.items():
        start = [f'{call}({{ {", ".join(units)} }}, {{']
        if len(start[0]) > WIDTH:
            *start, last = packed(f'{call}({{', units, '}, {')
            start.append(last)
        lines += ['', *start[:-1], *packed(start[-1], technologies, '})')]
    new_names = [f'{word}({names.row(t, k)}).{f} = {lua(v)}' for k, f, v in renames]
    for k in {k: None for k, *_ in renames}:   # (the first new name would hide the row from the second)
        own = [(f, v) for x, f, v in renames if x == k]
        if len(own) > 1:
            new_names = [n for n in new_names if not n.startswith(f'{word}({names.row(t, k)}).')]
            new_names += [f'rename({word}({names.row(t, k)}), {{ {", ".join(f"{f} = {lua(v)}" for f, v in own)} }})']
    return lines, new_names, len(rows)


def write_mod(results, theirs, ours, ids, spec, source, out):
    """main.lua, the files it includes and mod.ini. -> the log's lines."""
    words = dict(re.findall(r'word: "(\w+)", table: "(\w+)"', WORDS_AT.read_text(encoding='utf-8')))
    names = Names(ours, ids, {t: w for w, t in words.items()})
    made, removed, changed = {}, 0, 0
    left_out, renames = ['ee.epochs.space:remove()'], []
    for t, r in results.items():
        if t in LEFT or t not in names.words:
            continue
        order = {k: n for n, k in enumerate(ours[t])}
        gone = [k for k in r['ours'] if not isinstance(k, tuple)]
        if t == 'dbpremadecivs':
            gone = list(ours[t])   # (all are made anew, with the original's upgrades)
        if gone:
            removed += len(gone)
            entries = [names.row(t, k) for k in sorted(gone, key=order.get, reverse=True)]
            left_out += ['', *packed(f'leave_out({names.words[t]}, {{', entries, '})')]
        lines, new_names, count = table_changes(t, r, names, ours, spec)
        made[t] = lines
        renames += new_names
        changed += count
    maps = random_maps(ROOT / 'data') - random_maps(pathlib.Path(source).parent)
    if maps:
        left_out += ['', f'ee.leave_out_maps {{ {", ".join(map(lua, sorted(maps)))} }}']
    powers = [names.row('dbcivpowers', k) for k in ours['dbcivpowers']]
    left_out += ['', *packed('leave_out(civ_power, {', powers, '})')]
    parts = {'left_out.lua': left_out, 'civilizations.lua': civilizations(source, theirs), 'names.lua': renames}
    out.mkdir(parents=True, exist_ok=True)
    for file, its_tables, said in FILES:
        lines = [f'-- {line}' for line in said.split('\n')] + ['-- Made by tools/eedata/classic.py: do not edit.']
        for part in [made.pop(t, []) for t in its_tables] + [parts.get(file, [])]:
            lines += [''] * bool(part and part[0]) + part
        (out / file).write_text('\n'.join(lines) + '\n', encoding='utf-8')
    if any(made.values()):
        raise ClassicError(f'no file of FILES has the changes of {", ".join(t for t in made if made[t])}')
    include = [f'ee.include("{file}")' for file, *_ in FILES]
    (out / 'main.lua').write_text('\n'.join([HEAD, *include]) + '\n', encoding='utf-8')
    (out / 'mod.ini').write_text(INI, encoding='utf-8')
    (out / 'Strings').mkdir(exist_ok=True)
    for language, text in ERA_TEXTS.items():
        (out / 'Strings' / f'{language:04x}.txt').write_text(f'{ERA} = {text}\n', encoding='utf-8')
    bare = [f'{t} has no row {v}: the number is written' for t, v in names.bare]
    return [f'{removed} rows left out, {changed} changed', *bare]


def check(source, mod, spec, older):
    """data/db with the mod against the original's tables -> whether they agree but for what LEFT and ROWS_LEFT say."""
    exe = ROOT / 'build' / 'rust' / 'release' / ('ee_mods.exe' if sys.platform == 'win32' else 'ee_mods')
    with tempfile.TemporaryDirectory() as folder:
        db = pathlib.Path(folder) / 'db'
        shutil.copytree(ROOT / 'data' / 'db', db)
        run = subprocess.run([exe, mod.parent, '--only', mod.name, '--db', db, '--out', db], cwd=ROOT,
                             capture_output=True, text=True)
        if run.returncode:
            raise ClassicError(f'the mod does not run:\n{run.stdout[-3000:]}{run.stderr[-3000:]}')
        ours, ids = load_ours(spec, db)
    results = compare(load([source], older), ours, ids, spec, older)
    wrong, left = [], collections.Counter()
    for t, r in results.items():
        lines = [(None, f'{t}: only here: {k} {name_of(ours[t][k])}') for k in r['ours']]
        lines += [(ROWS_LEFT.get((t, k)), f'{t}: only there: {k}') for k in r['theirs']]
        lines += [(LEFT.get(f'{t}.{f.split("[")[0]}'), f'{t}: {ids[t].get(k, k)} {f}: {x}, here {y}')
                  for k, f, x, y in r['fields']]
        for why, line in lines:
            why = LEFT.get(t) or why
            if why:
                left[f'{t}: {why}'] += 1
            else:
                wrong.append(line)
    print('\n'.join(wrong[:60]))
    for why, n in left.items():
        print(f'left as it is, {n} difference(s): {why}')
    print(f'{len(wrong)} difference(s) that should not be there: {"FAIL" if wrong else "PASS"}')
    return not wrong


# The era that Art of Conquest named anew, by the Windows number of each language; our own words but for the English.
ERA = 'digital_age_to_space_age'
ERA_TEXTS = {
    0x0409: 'Digital Age to Nano Age', 0x0407: 'Digitales bis Nano-Zeitalter',
    0x040a: 'De la era digital a la nano edad', 0x040c: 'Ere numérique vers Nano Age',
    0x0410: "Dall'era digitale all'età nanotecnologica", 0x0412: '디지털 시대에서 나노 시대',
    0x0415: 'Epoka Cyfrowa do Epoki Nano', 0x0416: 'Era Digital para Nano Idade',
    0x0419: 'Из цифрового века в век нанотехнологий', 0x0804: '数字时代至纳米时代', 0x0404: '數位時代至奈米時代',
}

INI = """[Mod]
Id=empire_earth_next.classic
Name=Empire Earth Classic
Version=1.0
Description=The original Empire Earth: its units, technologies and fourteen epochs, by The Art of Conquest's rules.
Kind=simulation
DefaultOn=0
Replaces=unearthed.aoc
"""

HEAD = """-- The original Empire Earth's content: what The Art of Conquest added is left out, and what it changed is changed
-- back (docs/CLASSIC_MOD.md). Made by tools/eedata/classic.py: do not edit.
--
-- A thing goes by its name. "@..." is the id that a thing without a name of its own has in data/db.

none = -1   -- in a field that names a thing: nothing

-- Things that are not there.
function leave_out(kind, names)
    for _, name in ipairs(names) do kind(name):remove() end
end

-- The same change to several things.
function each(kind, change, names)
    for _, name in ipairs(names) do kind(name)(change) end
end

-- Other names for a thing whose table keeps two.
function rename(thing, names)
    for field, name in pairs(names) do thing[field] = name end
end

-- Effects that an event no longer has.
function runs_no_longer(name, effects)
    for _, effect in ipairs(effects) do event(name).effects:remove(effect) end
end

-- What a set of units no longer holds. The other entries keep their places.
function holds_no_longer(name, field, things)
    local list, empty = unit_set(name)[field], field == "mFamilies" and "No Family" or none
    for _, thing in ipairs(things) do list[list:find(thing)] = empty end
end

-- What a unit or a building trains, builds and researches: its mAttributes, a list of a fixed length of which the first
-- mNumAttributes count. The rest are empty.
function offers(units, technologies)
    for _, name in ipairs(units) do
        local list = unit(name).mAttributes
        for i = 1, #list do list[i] = technologies[i] or none end
        unit(name).mNumAttributes = #technologies
    end
end

-- What it no longer does. The other entries move up.
function offers_no_longer(units, technologies)
    for _, name in ipairs(units) do
        local list, count = unit(name).mAttributes, unit(name).mNumAttributes
        for _, technology in ipairs(technologies) do
            for i = list:find(technology), count - 1 do list[i] = list[i + 1] end
            list[count] = none
            count = count - 1
        end
        unit(name).mNumAttributes = count
    end
end
"""


# ---- the self test ----

def to_file(name, data, spec, older, change):
    """A db file of ours in the original's layout, `change(key, fields)` applied to each row."""
    tspec = spec['tables'][name]
    new, old = (binfmt.exported(s['structs'][tspec['struct']]['fields']) for s in (spec, older))
    size, by_name = older['structs'][tspec['struct']]['size'], {f['name']: f for f in new}
    ints = lambda v: struct.pack(f'<I{len(v)}i', len(v), *v)   # noqa: E731
    rows, out = parse(name, data, spec), bytearray()
    empty = binfmt.hole_record(tspec, spec['structs'][tspec['struct']])
    holes = sum(r[2] == empty for r in rows)
    if tspec['container'] in ('count', 'lead'):
        out += struct.pack('<I', len(rows))
    for n, (epoch, place, rec, lead, lst) in enumerate(rows):
        if epoch is not None and place is None:
            out += struct.pack('<I', sum(1 for r in rows if r[0] == epoch) - 1)
        if rec == empty and not any(lead) and not lst and holes > 1:   # as the original's converter left them
            out += bytes(4 * len(lead)) + b'\xcc' * size + (ints([]) if 'list' in tspec else b'')
            continue
        values = {f['name']: binfmt.field_value(by_name[f['name']], rec) if f['name'] in by_name else 0 for f in old}
        change(n, values)
        buf = bytearray(size)
        for f in old:
            v = values[f['name']]
            binfmt.put_field(f, buf, v[:f['count']] if isinstance(v, list) else v)
        for s in lead:
            out += struct.pack('<I', len(s)) + s
        out += buf + (ints(lst) if 'list' in tspec else b'')
    return bytes(out)


def selftest():
    spec = json.loads((HERE / 'specs.json').read_text(encoding='utf-8'))
    older = older_spec(spec)
    content = tables.Content(texts_of(ROOT / 'data' / 'db'), spec)
    ours, ids = load_ours(spec)
    names = [n for n in tables.binary_tables(spec) if n not in ('dbcivpowers', 'dbterraingraytextures')]

    def change(n, values):
        if n == 10 and 'mHitPoints' in values:
            values['mHitPoints'] += 5
            values['mPopLimitBonus'] = 7

    with tempfile.TemporaryDirectory() as tmp:
        for n in names:
            (pathlib.Path(tmp) / f'{n}.dat').write_bytes(to_file(n, content.build(n), spec, older, change))
        theirs = load([tmp], older)
    results = compare(theirs, ours, ids, spec, older)
    found = [(t, *d) for t, r in results.items() for d in r['fields']]
    rows = [(t, k) for t, r in results.items() for k in r['ours'] + r['theirs']]
    unit = ours['dbobjects'][10]['mHitPoints']
    want = [('dbobjects', 10, 'mHitPoints', unit + 5, unit), ('dbobjects', 10, 'mPopLimitBonus', 7, None)]
    problems = [d for d in found if d not in want] + [d for d in want if d not in found] + rows
    for p in problems[:20]:
        print('unexpected:', p)
    print(f'{len(names)} tables, {sum(len(r) for r in ours.values())} rows: ' + ('FAIL' if problems else 'PASS'))
    return not problems


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0], epilog=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest='cmd', required=True)
    p = sub.add_parser('compare')
    p.add_argument('source', nargs='+')
    p.add_argument('--out', default=str(ROOT / 'build' / 'classic'))
    p = sub.add_parser('mod')
    p.add_argument('source', nargs=1)
    p.add_argument('--out', default=str(ROOT / 'mods' / 'Empire Earth Classic'))
    p = sub.add_parser('check')
    p.add_argument('source')
    p.add_argument('--mod', default=str(ROOT / 'mods' / 'Empire Earth Classic'))
    sub.add_parser('selftest')
    a = ap.parse_args()
    if a.cmd == 'selftest':
        sys.exit(0 if selftest() else 1)
    if a.cmd == 'check':
        spec = json.loads((HERE / 'specs.json').read_text(encoding='utf-8'))
        try:
            sys.exit(0 if check(a.source, pathlib.Path(a.mod).resolve(), spec, older_spec(spec)) else 1)
        except (ClassicError, ssa.SSAError) as e:
            sys.exit(str(e))
    out = pathlib.Path(a.out).resolve()
    places = [ROOT / 'build'] + ([ROOT / 'mods'] if a.cmd == 'mod' else [])   # (the mod itself may be committed)
    if out.is_relative_to(ROOT) and not any(out.is_relative_to(place) for place in places):
        sys.exit(f'{out} is inside the repository: the game\'s data goes to build/ or outside it')
    spec = json.loads((HERE / 'specs.json').read_text(encoding='utf-8'))
    older = older_spec(spec)
    try:
        theirs = load(a.source, older)
        ours, ids = load_ours(spec)
    except (ClassicError, ssa.SSAError) as e:
        sys.exit(str(e))
    results = compare(theirs, ours, ids, spec, older)
    if a.cmd == 'mod':
        try:
            print('\n'.join(write_mod(results, theirs, ours, ids, spec, a.source[0], out)))
        except ClassicError as e:
            sys.exit(str(e))
        print(f'-> {out}')
        return
    print('\n'.join(report(results, theirs, ours, ids, spec, out)))
    print(f'-> {out}')


if __name__ == '__main__':
    main()
