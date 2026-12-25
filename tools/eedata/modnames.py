"""What mods may name in the game's data, frozen (tools/eedata/mod_names.txt): the words for the tables, the fields'
names, the rows by their numbers, the strings' keys and numbers, the rules documents' keys, the events, a unit's roles,
what `ee` holds and the scenario editor's controls.

A mod is written once and must run with every later data/db. Part (d) of `eedata.py check` compares the game's data
with the list and fails when something on it was removed, renamed or given another number. What is new is not a fault:
`eedata.py modnames` puts it on the list, from when on it is frozen too. A break made on purpose is written with
`eedata.py modnames --accept-breaks`; it needs a new first number of API_VERSION (crates/ee_mods/src/lib.rs) and a
line in docs/MODS.md, since mods made before it may not run.

A row and a string are kept as a hash of their names, so that the list holds none of the data: a line starts with a
number, and each hash after it is the next number's; `-` is a number that names nothing.

To freeze another kind of name: add it to `collect`, under a new first word, then run `modnames`.
"""
import hashlib
import pathlib
import re

import tables
from textio import Scalar

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
FROZEN = HERE / 'mod_names.txt'
CRATES = ROOT / 'crates'
HEAD = ('# What mods may name in the game\'s data: written by eedata.py modnames, compared by eedata.py check '
        '(modnames.py says how).\n')
WIDTH = 120
EVENT = r'(?:Sim|View)Event::\w+ => "(\w+)"'
ROLE = r'\n    \w+ = "(\w+)";'


def digest(text):
    return hashlib.sha256(text.encode('utf-8')).hexdigest()[:8]


def source(path, pattern):
    """The matches of a pattern in a Rust source; an error when the source no longer has the form it reads."""
    found = re.findall(pattern, (CRATES / path).read_text(encoding='utf-8'))
    if not found:
        raise SystemExit(f'modnames.py: crates/{path} has changed its form')
    return found


def api_version():
    return source('ee_mods/src/lib.rs', r'API_VERSION: &str = "([\d.]+)"')[0]


def fields_of(name, spec):
    """The names a script may write a field by: those of the record, the texts before it and the list after it."""
    t = spec['tables'][name]
    lead = [re.sub(r'\[\d+\]$', '', part) for column in t.get('lead', []) for part in column.split('|')]
    record = [f['name'] for f in spec['structs'][t['struct']]['fields'] if f['cls'] in ('named', 'label')]
    return lead + record + ([t['list'][0]] if 'list' in t else [])


def members():
    """The names in `ee`: `log`, `mods.active`, as `set_up` (ee_mods/src/script/set_up.rs) puts them there, and those in
    `ee.ui` and `ee.editor_actions` (FUNCTIONS of ee_mods/src/ui/ops.rs and editor.rs, `EditorAction`)."""
    built = source('ee_mods/src/script/set_up.rs', r'(?s)\n    l\.new_table\(\);\n    set_function\(l, c"log".*?set_field\(-2, c"ee"\);')[0]
    step = (r'(new_table|push_handle|raw_set|set_metatable)\(|set_function\(l, (?:c"(\w+)")?|set_field\(-2, c"(\w+)"\)'
            r'|\(c"(\w+)", \d\)')
    stack = [[]]
    for word, function, field, entry in re.findall(step, built):
        if word in ('new_table', 'push_handle'):
            stack.append([])
        elif word:
            stack.pop()
        elif field:
            inner = stack.pop()
            stack[-1] += [field, *(f'{field}.{name}' for name in inner)]
        elif function or entry:
            stack[-1].append(function or entry)
    screens = [name for file in ('ui/ops.rs', 'editor.rs')
               for name in source(f'ee_mods/src/{file}', r'\n    \(c"(\w+)", (?:function::<|Function::new::<)')]
    actions = source('ee_data/src/mod_events.rs', r'EditorAction::\w+ => "(\w+)"')
    return ([name.removeprefix('ee.') for name in stack[0][1:]] + [f'ui.{name}' for name in screens]
            + ['editor_actions', *(f'editor_actions.{name}' for name in actions)])


def keys_of(node, path):
    """The paths of a rules document's keys; a list's entries share one, `list[]`."""
    if isinstance(node, dict):
        for key, value in node.items():
            yield f'{path}.{key}'
            yield from keys_of(value, f'{path}.{key}')
    elif isinstance(node, list) and any(isinstance(entry, dict) for entry in node):
        for entry in node:
            yield from keys_of(entry, path + '[]')


def collect(texts, spec):
    """{(kind, of what): the names, or {number: what it names}} of the game as it is"""
    import rules
    import textio
    content = tables.Content(texts, spec)
    words = dict(source('ee_mods/src/kinds.rs', r'Kind \{ word: "(\w+)", table: "(\w+)" \}'))
    out = {('words', ''): [f'{word}={table}' for word, table in words.items()],
           ('events', ''): source('ee_data/src/mod_events.rs', EVENT),
           ('roles', ''): source('ee_data/src/unit_roles.rs', ROLE),
           ('members', ''): members(),
           ('editor_controls', ''): source('ee_mods/src/editor.rs', r'\n    "(\w+\.\w+)",')}
    for name in [*sorted(set(words.values())), 'epochs']:
        if name != 'epochs':
            out['fields', name] = fields_of(name, spec)
        rows = {}
        for number, record, _ in content.records(name):
            own = [record.get(field) for field in ('label', 'mName')]
            own = next((str(text) for text in own if isinstance(text, Scalar) and text), '')
            rows[number] = f'{own}, id {record["id"]}'
        out['rows', name] = rows
    strings = source('ee_base/src/string_ids.rs', r'\n    IDS_(\w+) = (\d+),')
    out['strings', ''] = {int(number): key.lower() for key, number in strings}
    for name in rules.DOCS:
        document = textio.parse_yaml(texts[name].decode('utf-8'))
        out['rules', name] = list(dict.fromkeys(keys_of(document, name)))[2:]   # (but eedata and format)
    return out


def write(names, version):
    """The list's text."""
    out = [HEAD + f'api {version}']
    for (kind, of), values in names.items():
        start = f'{kind} {of}'.strip()
        if isinstance(values, dict):
            numbers = range(max(values, default=-1) + 1)
            words, last = [], None
            for number in numbers:
                if number not in values:
                    continue
                gap = [] if last is None else numbers[last + 1:number]
                if last is None or len(gap) > 8:
                    words.append(f'{number}:')
                else:
                    words += ['-'] * len(gap)
                words.append(digest(values[number]))
                last = number
        else:
            words = values
        line = start
        for word in words:
            if len(line) + 1 + len(word) > WIDTH:
                out.append(line)
                line = '  '
            line += ' ' * (not line.endswith(' ')) + word
        out.append(line)
    return '\n'.join(out) + '\n'


def read(text):
    """The list as (version, {(kind, of what): names, or {number: hash}})"""
    names, version, current = {}, None, None
    for line in text.splitlines():
        if line.startswith('#') or not line:
            continue
        words = line.split()
        if not line.startswith(' '):
            if words[0] == 'api':
                version = words[1]
                continue
            named = words[0] in ('fields', 'rows', 'rules')
            kind, words = words[0], words[1:]
            of = words.pop(0) if named else ''
            current = names[kind, of] = {} if kind in ('rows', 'strings') else []
            number = 0
        for word in words:
            if isinstance(current, list):
                current.append(word)
            elif word.endswith(':'):
                number = int(word[:-1])
            else:
                if word != '-':
                    current[number] = word
                number += 1
    return version, names


def compare(frozen, now):
    """(what the frozen list has and the game has not, how many names of the game are not on the list)"""
    broken, new = [], 0
    for (kind, of), names in frozen.items():
        have = now.get((kind, of), {} if isinstance(names, dict) else [])
        title = f'{kind} {of}'.strip()
        if isinstance(names, list):
            broken += [f'{title}: {name} is gone' for name in names if name not in have]
            continue
        places = {digest(name): number for number, name in have.items()}
        for number, name in names.items():
            if number in have and digest(have[number]) == name:
                continue
            here = f'is now {have[number]}' if number in have else 'names nothing now'
            moved = f'; what it named has the number {places[name]}' if name in places else ''
            broken.append(f'{title}: {number} {here}{moved}')
    for key, names in now.items():
        old = frozen.get(key, ())
        new += sum(name not in old for name in names)
    return broken, new


def check(texts, spec):
    """(d) -> ok"""
    if not FROZEN.exists():
        print(f'(d) FAIL {FROZEN.name} is not there: run eedata.py modnames')
        return False
    version, frozen = read(FROZEN.read_text(encoding='utf-8'))
    broken, new = compare(frozen, collect(texts, spec))
    for line in broken[:40]:
        print(f'(d) FAIL {line}')
    if broken:
        print(f'(d) {len(broken)} name(s) that mods may use have changed. Put them back (a new row goes to the end), or '
              'break mods on purpose: eedata.py modnames --accept-breaks')
        return False
    count = sum(map(len, frozen.values()))
    note = f'; {new} new ones are not frozen yet (eedata.py modnames)' if new else ''
    print(f'(d) the {count} names that mods may use (API {version}) are all there{note}')
    return True


def run(a, spec):
    from check import DB_TEXT, read_texts
    now = collect(read_texts(DB_TEXT, spec), spec)
    version = api_version()
    if FROZEN.exists():
        was, frozen = read(FROZEN.read_text(encoding='utf-8'))
        broken, new = compare(frozen, now)
        for line in broken:
            print(f'BREAKS {line}')
        if broken and not a.accept_breaks:
            print(f'{len(broken)} name(s) would go from the list: nothing written (--accept-breaks writes it)')
            return 1
        if broken and was.split('.')[0] == version.split('.')[0]:
            print(f'mods made for API {was} may not run now: raise the first number of API_VERSION '
                  '(crates/ee_mods/src/lib.rs), then run this again')
            return 1
        print(f'{len(broken)} gone, {new} new')
    FROZEN.write_text(write(now, version), encoding='utf-8', newline='\n')
    print(f'-> {FROZEN}')
    return 0
