"""Renames the C++ field names (mPlayerID) of one crate's structs to Rust's (player_id), with every use in every crate.

    python -I tools/port/snake_fields.py list CRATE            # the fields and their new names; changes nothing
    python -I tools/port/snake_fields.py rename CRATE [--target TRIPLE ...] [--jobs N]
    python -I tools/port/snake_fields.py functions CRATE [--target TRIPLE ...] [--jobs N]
    python -I tools/port/snake_fields.py verify NEW            # is the commit NEW nothing but the tool's work?
    python -I tools/port/snake_fields.py follow TRUNK          # a branch that began before the renames takes them over

rename: a name that only CRATE's structs have is replaced by its text. A name that structs of other crates have as well
is renamed in CRATE's structs, and the compiler names its uses: `cargo check` runs until it finds no field missing, here
and for each --target (code for another system is compiled there only). Then the tool drops the allowances of names that
are not needed any more, and runs rustfmt. The same tree gives the same result, and a second run changes nothing.
Texts in quotes stay as they are: the tables' columns, what Lua and mods see, saves, dumps. So do pieces of C++ in
comments (`mUnit->mPlayer`).

functions: the same for the functions of CRATE that ee_functions.txt lists (ee_units_map_load -> map_load). Each old
name means one function, so its text is replaced everywhere. The tool refuses a new name that stands by itself in a
file that uses the function: one of the two would quietly take the other's place.

verify: runs the tool on NEW's parent and compares the trees. It prints NEW's line for snake_fields.txt.

follow: for a branch with work of its own (docs/PORTING.md "The fields' new names"). For each rename that TRUNK's
snake_fields.txt lists it merges the commit before it, still with the old names (a conflict there is solved as usual,
then `follow` goes on), runs the tool on the branch, compares, compiles, commits and merges the rename. It stops before
that merge when anything is not as it should be. Never merge a rename by hand with `-s ours`: that drops what else is in
it without a word.
"""

import argparse
import collections
import json
import os
import pathlib
import posixpath
import re
import subprocess
import sys

ROOT = pathlib.Path(subprocess.run(['git', 'rev-parse', '--show-toplevel'], capture_output=True,
                                   text=True).stdout.strip() or '.').resolve()
# Names that do not follow the rule.
NAMES = {
    'mBox': 'status_box',   # `box` is a word of the language
    'mType': 'kind',        # so is `type`
    'mWaitForVSync': 'wait_for_vsync',
}
KEYWORDS = set('abstract as async await become box break const continue crate do dyn else enum extern false final fn '
               'for gen if impl in let loop macro match mod move mut override priv pub ref return self static struct '
               'super trait true try type typeof union unsafe unsized use virtual where while yield'.split())
OLD = re.compile(r'm[A-Z]\w*')
TOKEN = re.compile(r'''//[^\n]*|/\*.*?\*/|b?r(\#*)".*?"\1|'''
                   r'''[bc]?"(?:\\.|[^"\\])*"|b?'(?:\\.[^\n']*|[^\\'])'|'\w+|\w+|\s+|.''',
                   re.S)
LINT = 'non_snake_case'
STAND_IN = r'''#!/bin/sh
prev=
for a in "$@"; do
  case "$a" in -Fo*) : > "${a#-Fo}";; -out:*|/out:*|/OUT:*|-OUT:*) : > "${a#*:}";; esac
  [ "$prev" = -o ] && : > "$a"
  prev=$a
done
exit 0
'''
# The renames that landed, in order: a line for each, `COMMIT CRATE`, printed by `verify`.
LIST = 'tools/port/snake_fields.txt'
# `CRATE OLD NEW` for each function that loses its `ee_`.
FUNCTIONS = 'tools/port/ee_functions.txt'
FUNCTION = re.compile(r'\bee_\w+')



def new_name(old):
    """mPlayerID -> player_id, mPlayerIDs -> player_ids, mMaxPTsPerSecond -> max_pts_per_second; a field named by its
    offset keeps the hexadecimal number together: mF1955F4 -> f1955f4."""
    if old in NAMES:
        return NAMES[old]
    name = old[1:]
    offset = re.fullmatch(r'([A-Z]*?[a-z]*)([0-9A-F]*[0-9][0-9A-F]*)', name)
    if offset:
        return (offset[1] + offset[2]).lower()
    name = re.sub(r'([A-Z]{2,})s(?=[A-Z]|$)', lambda m: m[1][0] + m[1][1:].lower() + 's', name)
    return re.sub(r'(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])', '_', name).lower().replace('__', '_')


def functions_in(listed):
    return [line.split() for line in listed.splitlines() if line and not line.startswith('#')]


new_functions = {}   # old -> new, of every crate


def know_functions(listed):
    new_functions.update({old: new for _, old, new in functions_in(listed)})


if (ROOT / FUNCTIONS).exists():
    know_functions((ROOT / FUNCTIONS).read_text())


def crate_of(path):
    return path.split('/')[1]


def sources():
    found = subprocess.run(['git', 'ls-files', '-co', '--exclude-standard', 'crates/*.rs'], cwd=ROOT, check=True,
                           capture_output=True, text=True).stdout.split('\n')
    paths = [path for path in sorted(filter(None, found)) if (ROOT / path).exists()]
    texts = {path: (ROOT / path).read_bytes().decode() for path in paths}
    # (a generated file names no field in its code, and its comments describe the data's columns)
    return {path: text for path, text in texts.items() if not text.startswith('// GENERATED by ')}


def code_tokens(text):
    """The tokens but blanks and comments, as (start, text)."""
    return [(m.start(), m[0]) for m in TOKEN.finditer(text) if not m[0].isspace() and m[0][:2] not in ('//', '/*')]


def structs(text):
    """Each struct with fields in braces: its name, all its fields' names, and the places of the old ones."""
    tokens = code_tokens(text)
    i = 0
    while i + 2 < len(tokens):
        if tokens[i][1] not in ('struct', 'union') or not re.fullmatch(r'\w+', tokens[i + 1][1]):
            i += 1
            continue
        name = tokens[i + 1][1]
        i += 2
        while i < len(tokens) and tokens[i][1] not in '{(;':
            i += 1
        if i == len(tokens) or tokens[i][1] != '{':
            continue
        depth, fields, places = 0, [], []
        while i < len(tokens):
            start, token = tokens[i]
            if token in '{([':
                depth += 1
            elif token in '})]':
                depth -= 1
                if not depth:
                    break
            elif depth == 1 and tokens[i + 1][1] == ':' and tokens[i + 2][1] != ':' and tokens[i - 1][1] != ':':
                fields.append(token)
                if OLD.fullmatch(token):
                    places.append((start, token))
            i += 1
        yield name, fields, places


def owners(files):
    """Each old field name -> the crates whose structs have it."""
    found = collections.defaultdict(set)
    for path, text in files.items():
        for _, _, places in structs(text):
            for _, name in places:
                found[name].add(crate_of(path))
    return found


def check_names(files, crate):
    """No new name may be a word of the language or stand in its struct already."""
    wrong = []
    for path, text in files.items():
        if crate_of(path) != crate:
            continue
        for struct, fields, places in structs(text):
            after = [new_name(f) if OLD.fullmatch(f) else f for f in fields]
            for _, old in places:
                new = new_name(old)
                if new in KEYWORDS or not re.fullmatch(r'[a-z]\w*', new):
                    wrong.append(f'{path}: {struct}.{old}: {new!r} cannot be a name')
                elif after.count(new) > 1:
                    wrong.append(f'{path}: {struct}.{old}: the struct has two fields {new}')
    if wrong:
        sys.exit('\n'.join(wrong + ['add the names to NAMES']))


def replace(text, places):
    """`places`: (start, old name) in characters."""
    out, end = [], 0
    for start, old in sorted(places):
        assert text[start:start + len(old)] == old
        out += [text[end:start], new_name(old)]
        end = start + len(old)
    return ''.join(out + [text[end:]])


def rename_definitions(files, crate):
    for path, text in files.items():
        if crate_of(path) == crate:
            files[path] = replace(text, [p for _, _, places in structs(text) for p in places])


def names_in_comment(comment, names, rust):
    """The names in a comment that mean a field of ours. A piece quoted from the C++ stays: one with a `->`, or a
    member of a class that is no struct with this field here (`rust`: the pairs of struct and field). So does a name
    beside the name of a db table: that is a column."""
    for m in re.finditer(r'\b' + OLD.pattern, comment):
        line = comment[comment.rfind('\n', 0, m.start()) + 1:].split('\n', 1)[0]
        if m[0] not in names or re.search(r'\bdb[a-z]{3,}\b', line):
            continue
        quote = comment.rfind('`', 0, m.start())
        quoted = quote >= 0 and comment.count('`', 0, m.start()) % 2
        piece = comment[quote:comment.find('`', m.end())] if quoted else comment[max(0, m.start() - 2):m.end()]
        owner = re.search(r'(\w+)::$', comment[:m.start()])
        if '->' not in piece and (not owner or (owner[1], m[0]) in rust or owner[1] == 'Self'):
            yield m.start(), m[0]


def rename_the_rest(files, names, rust):
    """Every token of `names`, and the names in the comments."""
    for path, text in files.items():
        places = []
        for m in TOKEN.finditer(text):
            if m[0] in names:
                places.append((m.start(), m[0]))
            elif m[0].startswith(('//', '/*')):
                places += [(m.start() + at, name) for at, name in names_in_comment(m[0], names, rust)]
        files[path] = replace(text, places) if places else text


def shorten(before, text, new_names):
    """`foo: foo`, which clippy refuses, as `foo`, in literals and patterns."""
    if text == before:
        return text
    tokens = code_tokens(text)
    cuts = []
    for i in range(1, len(tokens) - 3):
        name = tokens[i][1]
        if name in new_names and tokens[i - 1][1] in '{,' and tokens[i + 1][1] == ':':
            j = i + 2
            while j < len(tokens) and tokens[j][1] in ('ref', 'mut'):
                j += 1
            if j + 1 < len(tokens) and tokens[j][1] == name and tokens[j + 1][1] in '},':
                cuts.append((tokens[i][0], tokens[i + 2][0]))
    for start, end in reversed(cuts):
        text = text[:start] + text[end:]
    return text


class Check:
    def __init__(self, targets, jobs):
        self.jobs, self.environment = jobs, dict(os.environ)
        version = subprocess.run(['rustc', '-vV'], cwd=ROOT, check=True, capture_output=True, text=True).stdout
        host = re.search(r'^host: (\S+)$', version, re.M)[1]
        compiler = subprocess.run(['rustc', '--print', 'sysroot'], cwd=ROOT, check=True, capture_output=True, text=True)
        installed = pathlib.Path(compiler.stdout.strip()) / 'lib' / 'rustlib'
        self.targets = [None]
        for target in targets:
            if target == host:
                continue
            if os.name == 'nt' or not (installed / target / 'lib').is_dir():
                print(f'{target}: not checked on this machine; its own code may keep old names', flush=True)
                continue
            self.targets.append(target)
            self.no_c_compiler(target)

    def no_c_compiler(self, target):
        """The dependencies' C code is not needed for a check: a program that makes empty files stands in."""
        stand_in = ROOT / 'build' / 'snake_fields_cc'
        stand_in.parent.mkdir(exist_ok=True)
        stand_in.write_text(STAND_IN)
        stand_in.chmod(0o755)
        for tool in ('CC', 'CXX', 'AR'):
            self.environment.setdefault(f'{tool}_{target.replace("-", "_")}', str(stand_in))

    def messages(self, target):
        """The compiler's messages, and whether all of it compiled."""
        crates = ['--workspace']
        if target:   # what of the workspace is built for the other systems
            crates = sum((['-p', f'ee_{c}'] for c in ('base', 'sim', 'render', 'audio', 'net', 'game')), [])
        found, success = self.run([*crates, '--all-targets', '--features', 'ee_sim/test-rng,ee_game/test_profile',
                                   *(['--target', target] if target else [])])
        # ee_game's tests turn ee_sim's test-world on for the whole workspace: ee_sim by itself is without it.
        for alone in ([], ['--all-targets', '--features', 'test-rng']) if success and not target else ():
            more, success = self.run(['-p', 'ee_sim', *alone])
            found += more
            if not success:
                break
        return found, success

    def run(self, what):
        command = ['cargo', 'check', *what, '--keep-going', '--message-format', 'json', '-j', str(self.jobs)]
        run = subprocess.run(command, cwd=ROOT, env=self.environment, stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, text=True)
        found, success = [], None
        for line in run.stdout.splitlines():
            if line.startswith('{'):
                record = json.loads(line)
                if record['reason'] == 'compiler-message':
                    found.append(record['message'])
                elif record['reason'] == 'build-finished':
                    success = record['success']
        if success is None:   # a compiler that was stopped names no error
            sys.exit(f'NOT DONE: cargo check did not finish\n{run.stderr[-3000:]}')
        return found, success


def places_in(message):
    """Where a message points in the workspace: its own spans, else where the macro around them was called."""
    for span in message['spans']:
        while span and span['is_primary']:
            path = posixpath.normpath(span['file_name'].replace('\\', '/'))   # `tests/../examples/` too
            if path.startswith('crates/'):
                yield path, span['byte_start'], span['byte_end'], span['line_start']
            span = (span.get('expansion') or {}).get('span')


def follow_the_compiler(check, target, new_names):
    rounds = 0
    while True:
        messages, success = check.messages(target)
        rounds += 1
        errors = [m for m in messages if m['level'].startswith('error')]
        wanted = collections.defaultdict(set)
        for message in errors:
            for path, start, end, _ in places_in(message):
                old = (ROOT / path).read_bytes()[start:end].decode(errors='replace')
                if OLD.fullmatch(old):
                    wanted[path].add((start, old))
        uses = sum(map(len, wanted.values()))
        where = target or 'here'
        print(f'{where}, round {rounds}: {len(errors)} errors, {uses} uses in {len(wanted)} files', flush=True)
        if success:
            return
        if not wanted:
            for message in errors[:20]:
                print(message['rendered'])
            sys.exit('NOT DONE: these errors name no old field')
        for path, places in wanted.items():
            text = (ROOT / path).read_bytes()
            for start, old in sorted(places, reverse=True):
                text = text[:start] + new_name(old).encode() + text[start + len(old):]
            new_names |= {new_name(old) for _, old in places}
            write(path, shorten('', text.decode(), new_names))


def git(*arguments, **more):
    return subprocess.run(['git', '-c', 'gc.auto=0', *arguments], cwd=ROOT, check=True, capture_output=True, text=True,
                          **more).stdout.strip()


def write(path, text):
    (ROOT / path).write_bytes(text.encode())


ALLOW = re.compile(r'^[ \t]*#!?\[allow\(([^()\]]*)\)\]\n', re.M)


def drop_allowances(check, paths):
    """Takes the allowances of names in `paths` out and puts those back that the compiler still asks for."""
    before = {path: text for path, text in sources().items() if path in paths and LINT in text}

    def without(match):
        names = [n.strip() for n in match[1].split(',') if n.strip()]
        if LINT not in names:
            return match[0]
        names.remove(LINT)
        return match[0].replace(match[1], ', '.join(names)) if names else ''

    needed = set()   # (path, number of the allowance in it)
    while True:
        dropped = 0
        for path, text in before.items():
            count = iter(range(1 << 30))
            after = ALLOW.sub(lambda m: m[0] if (path, next(count)) in needed else without(m), text)
            dropped += after != text
            write(path, after)
        asked = set()
        for target in check.targets:
            for message in check.messages(target)[0]:
                if (message.get('code') or {}).get('code') == LINT:
                    asked |= {(path, line) for path, _, _, line in places_in(message)}
        back = {allowance for place in asked for allowance in covering(before, *place)} - needed
        print(f'allowances of names: {len(asked)} names ask for one, {dropped} files have fewer', flush=True)
        if not back:
            if asked:
                print('names without an allowance:', *(f'{p}:{n}' for p, n in sorted(asked)[:20]), sep='\n  ')
            return
        needed |= back


def covering(before, path, _line):
    """The allowances that can cover a line of `path`: the file's own, else its nearest parent module's."""
    files, folder = [path], pathlib.PurePosixPath(path).parent
    while len(folder.parts) > 1:   # crates/CRATE is the last
        files += [str(folder / 'mod.rs'), f'{folder}.rs', str(folder / 'lib.rs'), str(folder / 'main.rs')]
        folder = folder.parent
    for file in files:
        found = [(file, n) for n, m in enumerate(ALLOW.finditer(before.get(file, '')))
                 if LINT in m[1] and (file == path or m[0].lstrip().startswith('#!'))]
        if found:
            return found
    return []


def rename(crate, targets, jobs):
    """Renames the fields of `crate`'s structs in the work tree. Exits when it cannot."""
    files = sources()
    before = dict(files)
    found = owners(files)
    mine = {name for name, crates in found.items() if crate in crates}
    shared = {name for name in mine if len(found[name]) > 1}
    print(f"{crate}: {len(mine)} names, {len(shared)} of them in other crates' structs too", flush=True)
    check_names(files, crate)
    rust = {(struct, name) for text in files.values() for struct, _, places in structs(text) for _, name in places}
    rename_definitions(files, crate)
    left = owners(files)
    tokens = {m for text in files.values() for _, m in code_tokens(text) if OLD.fullmatch(m)}
    gone = (tokens | mine) - set(left)
    rename_the_rest(files, gone, rust)
    new_names = {new_name(name) for name in mine | gone}
    for path, text in files.items():
        text = shorten(before[path], text, new_names)
        if text != before[path]:
            write(path, text)
    check = Check(targets, jobs)
    for target in check.targets:
        follow_the_compiler(check, target, new_names)
    after = sources()
    drop_allowances(check, {p for p in after if crate_of(p) == crate or after[p] != before[p]})
    subprocess.run(['cargo', 'fmt', '--all'], cwd=ROOT, check=True)
    remaining = sorted(n for n, crates in owners(sources()).items() if crate in crates)
    if remaining:
        sys.exit('NOT DONE: ' + ' '.join(remaining))
    print('DONE', flush=True)


def stands_alone(text, name):
    """Whether `name` stands in a file's code by itself: not as a method or field, nor as a module (`name::x`), nor
    behind a path. In a `use` it does behind a path, too."""
    tokens, in_use = [token for _, token in code_tokens(text)], False
    for i, token in enumerate(tokens):
        in_use = token == 'use' or in_use and token != ';'
        module = tokens[i + 1:i + 3] == [':', ':'] and tokens[i + 3:i + 4] != ['<']
        if token == name and not module and (in_use or tokens[max(i - 1, 0)] != '.'
                                             and tokens[max(i - 2, 0):i] != [':', ':']):
            return True
    return False


def functions(crate, targets, jobs):
    """Renames the functions of `crate` in the work tree. Exits when it cannot."""
    files = sources()
    mine = {old: new for owner, old, new in functions_in((ROOT / FUNCTIONS).read_text())
            if owner == crate}
    wrong, changed = [], 0
    for path, text in files.items():
        old_ones = {token for _, token in code_tokens(text) if token in mine}
        for old in sorted(old_ones):
            if stands_alone(text, old) and stands_alone(text, mine[old]):
                wrong.append(f'{path}: {old}: there is a {mine[old]} already')
    if wrong:
        sys.exit('\n'.join(['NOT DONE: rename one of the two by hand', *wrong]))
    for path, text in files.items():
        tokens = (m[0] for m in TOKEN.finditer(text))
        after = ''.join(FUNCTION.sub(lambda n: mine.get(n[0], n[0]), token) if token.startswith(('//', '/*'))
                        else mine.get(token, token) for token in tokens)
        if after != text:
            write(path, after)
            changed += 1
    print(f'{crate}: {len(mine)} functions, {changed} files', flush=True)
    check = Check(targets, jobs)
    for target in check.targets:
        messages, success = check.messages(target)
        if not success:
            for message in [m for m in messages if m['level'].startswith('error')][:20]:
                print(message['rendered'])
            sys.exit(f'NOT DONE: it does not compile ({target or "here"})')
        print(f'{target or "here"}: compiles', flush=True)
    subprocess.run(['cargo', 'fmt', '--all'], cwd=ROOT, check=True)
    print('DONE', flush=True)


def clean():
    if git('status', '--porcelain', '--untracked-files=no'):
        sys.exit('the work tree has changes: commit them first')


def work_tree():
    """The tree of the work tree's tracked files."""
    git('add', '-u')
    return git('write-tree')


def made_by(commit):
    """The command, the crate and the targets a rename was made with, from its message."""
    line = re.search(r'^Made by: python -I tools/port/snake_fields\.py (rename|functions) (\w+)((?: --target \S+)*)$',
                     git('log', '-1', '--format=%B', commit), re.M)
    if not line:
        sys.exit(f'{commit} does not say how it was made')
    return line[1], line[2], line[3].split()[1::2]


def only_parent(commit):
    parents = git('log', '-1', '--format=%P', commit).split()
    if len(parents) != 1:
        sys.exit(f'{commit} has {len(parents)} parents: a rename has one')
    return parents[0]


def meaning(text):
    """A Rust file without what the tool may change: old names as their new ones, no allowance of names, no `a: a`,
    none of the commas and braces that rustfmt moves, the `use` lines in a fixed order. All else is kept, the texts in
    quotes and the comments too."""
    text = re.sub(r'(#!?\[allow\([^()\]]*?)\b' + LINT + r'\b,?\s*', r'\1', text)
    text = re.sub(r'#!?\[allow\(\s*\)\]', '', text)
    out = []
    for m in TOKEN.finditer(text):
        token = m[0]
        if token.startswith(('//', '/*')):
            token = re.sub(r'\b' + OLD.pattern, lambda n: new_name(n[0]), token)
            out.append(' '.join(FUNCTION.sub(lambda n: new_functions.get(n[0], n[0]), token).split()))
        elif not token.isspace() and token not in ',{}':
            out.append(new_name(token) if OLD.fullmatch(token) else new_functions.get(token, token))
    out = imports_in_order(out)
    short, i = [], 0
    while i < len(out):
        j = i + 2
        while out[i + 1:i + 2] == [':'] and out[j:j + 1] and out[j] in ('ref', 'mut'):
            j += 1
        if out[i + 1:i + 2] == [':'] and out[j:j + 1] == [out[i]]:
            i += 2
            continue
        short.append(out[i])
        i += 1
    return short


def imports_in_order(tokens):
    """rustfmt sorts imports by their names: each `use` line's tokens sorted, and the lines that follow each other."""
    out, run, i = [], [], 0
    while i < len(tokens):
        j = i
        while tokens[j:j + 1] == ['#'] and ']' in tokens[j:]:   # an attribute
            j = tokens.index(']', j) + 1
        if tokens[j:j + 1] == ['pub']:
            j = tokens.index(')', j) + 1 if tokens[j + 1:j + 2] == ['('] else j + 1
        if tokens[j:j + 1] == ['use'] and tokens[j + 1:j + 2] != ['<']:
            end = tokens.index(';', j) + 1
            run.append(tokens[i:j] + sorted(tokens[j:end]))
            i = end
            continue
        out += sum(sorted(run), []) + [tokens[i]]
        run, i = [], i + 1
    return out + sum(sorted(run), [])


def only_names_differ(old, new):
    """Whether two trees differ in nothing but what `meaning` leaves out; names what else does."""
    wrong = []
    for line in git('diff', '--no-renames', '--name-status', old, new).splitlines():
        status, path = line.split('\t')
        if status != 'M' or not re.fullmatch(r'crates/.*\.rs', path):
            wrong.append(f'{status} {path}')
            continue
        texts = [subprocess.run(['git', 'show', f'{tree}:{path}'], cwd=ROOT, check=True,
                                capture_output=True).stdout.decode() for tree in (old, new)]
        a, b = map(meaning, texts)
        if a != b:
            at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            wrong.append(f'{path}: {" ".join(a[at - 5:at + 5])!r} became {" ".join(b[at - 5:at + 5])!r}')
    return wrong


def verify(commit, jobs):
    clean()
    commit = git('rev-parse', '--verify', commit + '^{commit}')
    old, (command, crate, targets) = only_parent(commit), made_by(commit)
    wrong = only_names_differ(old, commit)
    if wrong:
        sys.exit('\n'.join([f'{commit} changes more than names:', *wrong[:20]]))
    here = git('symbolic-ref', '-q', '--short', 'HEAD') if on_a_branch() else git('rev-parse', 'HEAD')
    git('checkout', '-q', '--detach', old)
    try:
        # (this file's tool may be newer: OLD's own is what a branch runs)
        run_own(command, crate, *sum((['--target', t] for t in targets), []), '--jobs', str(jobs))
        same = work_tree() == git('rev-parse', commit + '^{tree}')
    finally:
        git('checkout', '-q', '-f', here)
    if not same:
        sys.exit(f"NOT VERIFIED: the tool on {old} does not give {commit}'s tree")
    print(f'VERIFIED\n{commit} {crate}')


def on_a_branch():
    return subprocess.run(['git', 'symbolic-ref', '-q', 'HEAD'], cwd=ROOT, capture_output=True).returncode == 0


def run_own(*arguments):
    """The work tree's own copy of the tool."""
    if subprocess.run([sys.executable, '-I', 'tools/port/snake_fields.py', *arguments], cwd=ROOT).returncode:
        sys.exit('NOT DONE: the tool failed; `git checkout -f` puts the files back')


def contains(commit):
    return subprocess.run(['git', 'merge-base', '--is-ancestor', commit, 'HEAD'], cwd=ROOT).returncode == 0


def follow(trunk, jobs, trailer):
    listed = git('show', f'{trunk}:{LIST}').splitlines()
    know_functions(git('show', f'{trunk}:{FUNCTIONS}'))
    renames = [line.split() for line in listed if line.strip() and not line.startswith('#')]
    end = '\n\n' + trailer if trailer else ''
    for commit, crate in renames:
        if contains(commit):
            print(f'{crate}: the branch has it already')
            continue
        clean()
        old = only_parent(commit)
        if not contains(old):
            print(f'{crate}: merging {old[:10]}, the commit before the rename', flush=True)
            message = f"Merge {old[:10]} (the trunk before {crate}'s new names){end}"
            if subprocess.run(['git', '-c', 'gc.auto=0', 'merge', '--no-ff', '-m', message, old], cwd=ROOT).returncode:
                sys.exit('NOT DONE: solve the conflicts, commit the merge, and run the same command again')
        command, made, targets = made_by(commit)
        if made != crate or only_names_differ(old, commit):
            sys.exit(f'{commit} is not the rename of {crate}')
        before = git('rev-parse', 'HEAD')
        arguments = [command, crate, *sum((['--target', t] for t in targets), []), '--jobs', str(jobs)]
        run_own(*arguments)
        first = work_tree()
        run_own(*arguments)   # it compiles the result as well: any error left would end it
        if work_tree() != first:
            sys.exit('NOT DONE: the second run changed something; `git checkout -f` puts the files back')
        wrong = only_names_differ(before, first)
        if wrong:
            sys.exit('\n'.join(['NOT DONE: the tool changed more than names on this branch:', *wrong[:20]]))
        # The rename's tree is OLD's with other names, and this tree is the branch's with other names, both compared
        # above. The branch holds OLD, so nothing of the rename is missing here, and nothing of the branch is lost.
        if first != git('rev-parse', 'HEAD^{tree}'):
            what = {'rename': 'fields', 'functions': 'functions'}[command]
            git('commit', '-q', '-m', f"Give {crate}'s {what} Rust's names on this branch{end}")
        git('merge', '-q', '--no-ff', '-s', 'ours', '-m',
            f"Merge {commit[:10]} ({crate}'s new names), which the tool made here too{end}", commit)
        print(f'{crate}: FOLLOWED', flush=True)
    print('DONE')


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    commands = parser.add_subparsers(dest='command', required=True)
    for name, what in (('list', 'crate'), ('rename', 'crate'), ('functions', 'crate'), ('verify', 'commit'),
                       ('follow', 'trunk')):
        command = commands.add_parser(name)
        command.add_argument(what)
        if name != 'list':
            command.add_argument('--jobs', type=int, default=6)
        if name in ('rename', 'functions'):
            command.add_argument('--target', action='append', default=[],
                                 help='another system to check, too (may be repeated)')
        if name == 'follow':
            command.add_argument('--trailer', default='', help="the last line of the commits' messages")
    a = parser.parse_args()
    if a.command in ('list', 'rename', 'functions') and not (ROOT / 'crates' / a.crate).is_dir():
        parser.error(f'no crate {a.crate}')
    if a.command == 'list':
        found = owners(sources())
        for name in sorted(name for name, crates in found.items() if a.crate in crates):
            others = sorted(found[name] - {a.crate})
            print(name, new_name(name), f'(also in {", ".join(others)})' if others else '')
    elif a.command == 'rename':
        rename(a.crate, a.target, a.jobs)
    elif a.command == 'functions':
        functions(a.crate, a.target, a.jobs)
    elif a.command == 'verify':
        verify(a.commit, a.jobs)
    else:
        follow(a.trunk, a.jobs, a.trailer)


if __name__ == '__main__':
    main()
