"""Every test runs, and every file is compiled. Run with python -I tools/port/silent_tests.py [--list] [ROOT].

A #[test] that no test build compiles says nothing: it is neither run nor reported as ignored. That happens
when its module, or one above it, is declared under #[cfg(not(test))]; when it is in an example or a bench without
`test = true` in Cargo.toml; and when no module names its file. This check reads the module trees from the crates'
targets and fails on each such test. It also fails on a .rs file that belongs to no target, with tests or without:
nothing compiles it.

Tests under another condition (an operating system, a feature) pass. --list prints them, as a test that needs
a feature runs only where a step of the gate turns the feature on.

The check reads the text only. A test that a macro makes is not seen.
"""
import argparse
import collections
import functools
from pathlib import Path
import re
import sys
import tomllib

TOKEN = re.compile(
    r'''(?P<space>\s+|//[^\n]*)
      | (?P<comment>/\*)
      | (?P<raw>(?:br|cr|r)(?P<hashes>\#*)")
      | (?P<text>[bc]?"(?:[^"\\]|\\.)*"|b?'(?:[^'\\\n]|\\(?:u\{[^}]*\}|x..|.))')
      | (?P<word>(?:r\#)?\w+|'\w+)
      | (?P<mark>.)''', re.X | re.S)
COMMENT = re.compile(r'/\*|\*/')
OPEN, CLOSE = '([{', ')]}'
# Items whose braces hold no other items (a test inside a function's body is not a test).
CLOSED = {'fn', 'struct', 'enum', 'union', 'static', 'const', 'use', 'type', 'macro_rules'}
ITEMS = CLOSED | {'mod', 'impl', 'trait', 'extern'}

Test = collections.namedtuple('Test', 'path line name')


def tokens(source):
    """[(text, offset)] without space and comments; a literal is one token."""
    out, at = [], 0
    while at < len(source):
        m = TOKEN.match(source, at)
        at = m.end()
        if m['comment']:
            depth = 1
            while depth:
                c = COMMENT.search(source, at)
                if not c:
                    return out
                depth += 1 if c[0] == '/*' else -1
                at = c.end()
        elif m['raw']:
            end = source.find('"' + m['hashes'], at)
            at = len(source) if end < 0 else end + 1 + len(m['hashes'])
            out.append((source[m.start():at], m.start()))
        elif not m['space']:
            out.append((m[0], m.start()))
    return out


def pairs(tokens):
    """{index of an opening bracket: index of the one that closes it}"""
    out, stack = {}, []
    for i, (text, _) in enumerate(tokens):
        if text in OPEN:
            stack.append(i)
        elif text in CLOSE and stack:
            out[stack.pop()] = i
    return out | {i: len(tokens) for i in stack}


def condition(words):
    """The value of a cfg condition in a test build: True, False, or None for one that something else decides."""
    word = words.pop(0)
    if words and words[0] == '(':
        words.pop(0)
        values = []
        while words and words[0] != ')':
            values.append(condition(words))
            if words and words[0] == ',':
                words.pop(0)
        if words:
            words.pop(0)
        if word == 'not':
            return None if values[0] is None else not values[0]
        deciding = word == 'any'
        return deciding if deciding in values else None if None in values else not deciding
    if words and words[0] == '=':
        del words[:2]
        return None
    return True if word == 'test' else None


class Tree:
    def __init__(self, root):
        self.root, self.seen, self.files = root, set(), set()
        self.silent, self.running, self.conditions = {}, set(), {}
        self.lost = []   # the files of no target

    @functools.cache
    def parsed(self, path):
        source = path.read_text(encoding='utf-8')
        found = tokens(source)
        return source, found, pairs(found)

    def file(self, path, owner, why, needs=()):
        """Read `path`, whose child modules are in the folder `owner`. `why`: what keeps it out of the test builds."""
        path = path.resolve()
        if (path, why is None, needs) in self.seen or not path.is_file():
            return
        self.seen.add((path, why is None, needs))
        self.files.add(path)
        # `include!` stands for a table in an expression too, where `items` does not look.
        self.files.update(file for file in self.included(path) if file.is_file())
        self.items(path, owner, 0, len(self.parsed(path)[1]), False, why, needs)

    def included(self, path):
        found = [word for word, _ in self.parsed(path)[1]]
        return [(path.parent / found[at + 3][1:-1]).resolve() for at in range(len(found) - 3)
                if found[at:at + 3] == ['include', '!', '('] and found[at + 3][0] == '"']

    def items(self, path, owner, at, end, inline, why, needs):
        source, found, closing = self.parsed(path)
        name = path.relative_to(self.root).as_posix()
        attributes, kind = [], None

        def judge(attributes, line):
            silent, extra = why, needs
            for words in attributes:
                if words[:2] == ['cfg', '(']:
                    value = condition(words[2:-1])
                    if value is False and silent is None:
                        silent = f"{name}:{line} has cfg({''.join(words[2:-1])})"
                    elif value is None:
                        extra += (''.join(words[2:-1]),)
            return silent, extra

        while at < end:
            text, offset = found[at]
            if text == '#':
                inner = found[at + 1][0] == '!'
                begin = at + 1 + inner
                if begin < end and found[begin][0] == '[':
                    words = [word for word, _ in found[begin + 1:closing[begin]]]
                    if inner:
                        why, needs = judge([words], source.count('\n', 0, offset) + 1)
                    else:
                        attributes.append(words)
                    at = closing[begin] + 1
                    continue
            line = functools.partial(lambda offset: source.count('\n', 0, offset) + 1, offset)
            if text == ';':
                attributes, kind = [], None
            elif [word for word, _ in found[at:at + 3]] == ['include', '!', '('] and found[at + 3][0][0] == '"':
                silent, extra = judge(attributes, line())
                self.file(path.parent / found[at + 3][0][1:-1], owner, silent, extra)
                at = closing[at + 2]
                attributes, kind = [], None
            elif text in OPEN:
                if text == '{':
                    if kind not in CLOSED:
                        silent, extra = judge(attributes, line())
                        self.items(path, owner, at + 1, closing[at], inline, silent, extra)
                    if kind != 'const' and kind != 'static':
                        attributes, kind = [], None
                at = closing[at]
            elif text == 'mod' and at + 2 < len(found) and found[at + 2][0] in ('{', ';'):
                child, after = found[at + 1][0].removeprefix('r#'), found[at + 2][0]
                silent, extra = judge(attributes, line())
                if after == '{':
                    self.items(path, owner / child, at + 3, closing[at + 2], True, silent, extra)
                    at = closing[at + 2]
                else:
                    named = [words[2][1:-1] for words in attributes if words[:2] == ['path', '=']]
                    if named:
                        # a file named by its path has its children beside it, as a mod.rs has
                        target = (owner if inline else path.parent) / named[0]
                        self.file(target, target.parent, silent, extra)
                    else:
                        self.file(owner / f'{child}.rs', owner / child, silent, extra)
                        self.file(owner / child / 'mod.rs', owner / child, silent, extra)
                    at += 2
                attributes, kind = [], None
            elif text in ITEMS:
                if text == 'fn' and any(words == ['test'] or words[-2:] == [':', 'test'] or 'test' in words[:4] and
                                        words[0] == 'tokio' for words in attributes):
                    silent, extra = judge(attributes, line())
                    test = Test(name, line(), found[at + 1][0])
                    if silent is None:
                        self.running.add(test)
                        self.conditions.setdefault(test, set()).add(extra)
                    else:
                        self.silent.setdefault(test, silent)
                kind = text
            at += 1


def targets(folder):
    """[(root file, why cargo test leaves its tests out, or None)] of the crate in `folder`"""
    manifest = tomllib.loads((folder / 'Cargo.toml').read_text(encoding='utf-8'))
    out = {}

    def add(kind, path, table, default):
        runs = table.get('test', default)
        out[path.resolve()] = None if runs else f'{kind} {path.stem} has no `test = true` in Cargo.toml'

    if (folder / 'src/lib.rs').is_file() or 'lib' in manifest:
        lib = manifest.get('lib', {})
        add('lib', folder / lib.get('path', 'src/lib.rs'), lib, True)
    if (folder / 'src/main.rs').is_file():
        add('bin', folder / 'src/main.rs', {}, True)
    for kind, place, default in (('bin', 'src/bin', True), ('test', 'tests', True), ('example', 'examples', False),
                                 ('bench', 'benches', False)):
        for path in [*sorted((folder / place).glob('*.rs')), *sorted((folder / place).glob('*/main.rs'))]:
            add(kind, path, {}, default)
        for table in manifest.get(kind, []):
            path = folder / table.get('path', f"{place}/{table['name']}.rs")
            if path.is_file():
                add(kind, path, table, default)
    if (folder / 'build.rs').is_file():
        out[(folder / 'build.rs').resolve()] = "a build script's tests never run"
    return out.items()


def survey(root):
    root = root.resolve()
    tree = Tree(root)
    crates = sorted(path.parent for path in root.glob('crates/*/Cargo.toml'))
    for folder in crates:
        for path, why in targets(folder):
            tree.file(path, path.parent, why)
    sources = [path for folder in crates for path in sorted(folder.rglob('*.rs')) if 'target' not in path.parts]
    tree.lost = [path.relative_to(root).as_posix() for path in sources if path.resolve() not in tree.files]
    for path in tree.lost:
        tree.file(root / path, (root / path).parent, 'no target has this file')
    for test in tree.running:
        tree.silent.pop(test, None)
    return tree


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('root', nargs='?', type=Path, default=Path(__file__).resolve().parents[2])
    ap.add_argument('--list', action='store_true', help='also print the tests under other conditions')
    args = ap.parse_args()
    tree = survey(args.root)
    if args.list:
        groups = collections.Counter(
            (' and '.join(min(ways)), test.path) for test, ways in tree.conditions.items() if () not in ways)
        for (needs, path), count in sorted(groups.items()):
            print(f'  {count} in {path} need {needs}')
    for test, why in sorted(tree.silent.items()):
        print(f'{test.path}:{test.line}: {test.name} never runs: {why}', file=sys.stderr)
    for path in tree.lost:
        print(f'{path}: no target has this file', file=sys.stderr)
    if tree.silent or tree.lost:
        return 1
    print(f'silent tests: PASS ({len(tree.running)} tests, {len(tree.files)} files)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
