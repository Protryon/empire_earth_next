#!/usr/bin/env python3
"""Tests name a unit by `UnitHandle`, not by a number.

    python3 -I unit_numbers_codemod.py WORKTREE B|C|D|E [--rounds N] [--jobs N] [--start-only]

B deletes the four forms that take a u64 for a unit, C turns `UnitHandle::from_u64(7)` into `fixture(7)`, D makes the
helpers of the tests return the handle, E takes `.key()` where a number was made and turned back. A slice is a rewrite
of the text and then rounds: compile, read rustc's messages, change the place that MAKES the number (a `let`, a
constant, a helper's return type), not the place that complains. What no rule knows is in build/numbers-left.txt.
The compile loop, the spans, the folding and the tidying are those of unit_insert_codemod.py beside this file.
"""
import ast, os, re, subprocess, sys, collections, json
HERE = os.path.dirname(os.path.abspath(__file__))
SLICE = sys.argv[2]
assert SLICE in tuple('BCDE'), 'the slice: B, C, D or E'
_src = open(os.path.join(HERE, 'unit_insert_codemod.py')).read()
def _wanted(n):
    if isinstance(n, (ast.FunctionDef, ast.ClassDef, ast.Import)): return True
    return isinstance(n, ast.Assign) and not {t.id for x in n.targets for t in ast.walk(x) if isinstance(t, ast.Name)} & \
        {'HERE', 'before', 'left', 'changed', 'HEAVY'}
_tree = ast.parse(_src); _tree.body = [n for n in _tree.body if _wanted(n)]
HEAVY = os.path.join(HERE, 'heavy.sh')
if not os.path.exists(HEAVY): HEAVY = '/usr/bin/env'      # the shared machine's queue, when it is there
exec(compile(_tree, 'unit_insert_codemod.py', 'exec'))

LIT = re.compile(r'(0x[\dA-Fa-f_]+?|\d[\d_]*?)(?:_?(u64|usize|i64|u32))?')
def literal(e): return LIT.fullmatch(e.strip())
def is_zero(e): return int(literal(e).group(1).replace('_', ''), 0) == 0
def made(t, e):
    """The handle that a number in a test names."""
    n = literal(e).group(1)
    if is_zero(e): return f'None::<{handle_path(t.f, t)}>'
    return f'{handle_path(t.f, t)}::fixture({n})' if t.f.startswith('crates/ee_sim/src/') else f'{handle_path(t.f, t)}::from_u64({n}).unwrap()'
def chars(t, i): return len(t.b[:i].decode())
def bytes_at(s, i): return len(s[:i].encode())
def put(t, s, i, j, new): return t.put(bytes_at(s, i), bytes_at(s, j), new)
WHY = {}
def hand(t, i, why): WHY[(t.f, i)] = why; return False

def body_of(s, at):
    """The function around s[at], as (start of `fn`, `(` of its parameters, `{`, end)."""
    best = None
    for m in re.finditer(r'\bfn (\w+)(?:<[^(]*>)?\(', s[:at]):
        p = close(s, m.end() - 1)
        k = re.compile(r'[^{;]*\{').match(s, p)
        if k and close(s, k.end() - 1) > at: best = (m.start(), m.end() - 1, k.end() - 1, close(s, k.end() - 1))
    return best

def as_key(t, s, i, j):
    """The expression s[i:j], which makes a unit's number, makes its handle -> whether it does now."""
    e = s[i:j]
    k = re.search(r'\.(raw_u64|raw|as_handle|handle)\(\)(\s*)$', e)
    if k: return put(t, s, i + k.start(), i + k.end() - len(k.group(2)), {'raw_u64': '', 'raw': ''}.get(k.group(1), '.key().unwrap()' if k.group(1) == 'as_handle' else '.key()'))
    k = re.search(r'\s+as\s+u64\s*$', e)
    if k: return as_key(t, s, i, i + k.start()) or put(t, s, i + k.start(), i + k.end(), '')
    if literal(e): return not is_zero(e) and put(t, s, i, j, made(t, e))
    if e.lstrip().startswith('{') and close(s, i + len(e) - len(e.lstrip())) >= j - (len(e) - len(e.rstrip())):
        return tail(t, s, i + len(e) - len(e.lstrip()), 0)
    if e.strip().startswith('(') and False: return False
    k = re.fullmatch(r'\s*(\w+)\s*', e)
    if k: return definition(t, s, k.group(1), i)
    # `owner.inspect(|w| w.units()...as_handle())` and `.update(|w| { ...; unit.as_handle() })`
    k = re.fullmatch(r'\s*[\w.:&()]*\.(?:inspect|update|update_in)\((?:move )?\|[^|]*\|(.*)\)\s*', e, re.S)
    if k: return as_key(t, s, i + k.start(1), i + k.end(1))
    k = re.fullmatch(r'\s*(?:\w+::|self\.|\w+\.)*(\w+)\(.*\)\s*', e, re.S)
    if k: return helper(t, k.group(1), None)
    return False

SEEN = set()
_test_code = test_code
def test_code(t, i): return '/examples/' in t.f or _test_code(t, i)
def tail(t, s, brace, part):
    """The value of the block at s[brace], or its `part`th element when it is a tuple."""
    end = close(s, brace) - 1
    j = end
    while s[j - 1].isspace(): j -= 1
    i, k = brace + 1, brace + 1
    while k < j:             # after the last statement
        c = s[k]
        if c in '([{':
            k = close(s, k)
            if c == '{' and re.match(r'\s*\n\s*(?:let|if|for|while|match|assert|\w+[.(!:]|\(|\*)', s[k:j + 1]): i = k
            continue
        if c == '"':
            k += 1
            while s[k] != '"': k += 2 if s[k] == '\\' else 1
        elif s.startswith('//', k): k = s.find('\n', k)
        elif c == ';': i = k + 1
        k += 1
    while s[i].isspace(): i += 1
    if part is not None and s[i] == '(' and close(s, i) == j:
        parts = arguments(s, i)
        if part < len(parts): return as_key(t, s, *parts[part])
    return as_key(t, s, i, j)

def helper(t, name, part):
    """The test function `name` gives the handle where it gave the number (`part`: which element of its tuple)."""
    key = (t.f, name, part)
    for f in [t.f] + [g for g in sources() if g.startswith('crates/ee_sim/src/') and g != t.f]:
        u = text(f); s = u.b.decode()
        defs = [m for m in re.finditer(rf'\bfn {name}(?:<[^(]*>)?\(', s) if test_code(u, bytes_at(s, m.start())) or
                re.search(r'#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([\w ]+\))? )?$', s[max(0, m.start() - 200):m.start()])]
        if len(defs) == 1: break
        if len(defs) > 1: return False
    else: return False
    m = defs[0]; p = close(s, m.end() - 1)
    k = re.compile(r'\s*->\s*([^{;]*?)\s*\{').match(s, p)
    if not k: return False
    a, b = k.span(1); ty = s[a:b]
    if ty.startswith('(') and part is not None:
        parts = arguments(s, a)
        x, y = parts[part]; x += len(s[x:y]) - len(s[x:y].lstrip())
    elif ty == 'u64': x, y, part = a, b, None
    else: return False
    if s[x:y].strip() != 'u64': return False
    if (f, name, part) in SEEN: return True
    SEEN.add((f, name, part))
    put(u, s, x, y, handle_path(f, u))
    tail(u, s, k.end() - 1, part if part is not None else None)     # (what it cannot see the next compile shows)
    return True

def definition(t, s, name, at):
    """Changes the place that gives `name`, seen from s[at], its number."""
    fn = body_of(s, at); start = fn[0] if fn else 0
    n = re.escape(name); found = None
    for m in re.finditer(rf'\blet (?:mut )?(?P<one>{n})(?P<ty>: u64)?\s*=\s*(?P<e1>)|\blet (?P<many>\((?:[^()=;]|\([^()]*\))*\))\s*=\s*(?P<e2>)|'
                         rf'\|[^|\n]*\b{n}\b(?P<cty>: u64)?[^|\n]*\||\bfor \(?[^;{{]*?\b{n}\b[^;{{]*? in ', s[start:at]):
        if m.group('many') and not re.search(rf'\b{n}\b', m.group('many')): continue
        # a `let` in a block that is closed before the use is another one
        end = block_end(s, start + m.end())
        if s[start + m.start()] != '|' and end < at: continue
        if s[start + m.start()] == '|' and end < at: continue
        found = m
    if found is None and fn:
        for x, y in arguments(s, fn[1]):
            k = re.fullmatch(rf'\s*(?:mut )?{n}: (u64|usize)\s*', s[x:y])
            if k and test_code(t, bytes_at(s, x)): return put(t, s, x + k.start(1), x + k.end(1), handle_path(t.f, t))
            if k: return False
    if found is None:
        k = re.search(rf'\bconst {n}: (u64) = ({LIT.pattern});', s)
        if k and test_code(t, bytes_at(s, k.start())) and not is_zero(k.group(2)):
            path = handle_path(t.f, t)
            put(t, s, *k.span(1), path); return put(t, s, *k.span(2), made(t, k.group(2)))
        return False
    m = found; base = start + m.end()
    if m.group('cty'): return put(t, s, start + m.start('cty'), start + m.end('cty'), ': ' + handle_path(t.f, t))
    if m.group('one'):
        e = base; j = statement_end(s, e)
        if m.group('ty'): put(t, s, start + m.start('ty'), start + m.end('ty'), '')
        return as_key(t, s, e, j)
    if m.group('many'):
        a = start + m.start('many'); names = arguments(s, a)
        part = next((k for k, (x, y) in enumerate(names) if re.fullmatch(rf'\s*(?:mut )?{n}\s*', s[x:y])), None)
        if part is None: return False
        e = base; j = statement_end(s, e)
        if s[e] == '(' and close(s, e) == j: return as_key(t, s, *arguments(s, e)[part])
        k = re.fullmatch(r'(?:\w+::|self\.|\w+\.)*(\w+)\(.*\)', s[e:j], re.S)
        q = re.fullmatch(r'[\w.:&()]*\.(?:inspect|update|update_in)\((?:move )?\|[^|]*\|\s*(.*)\)', s[e:j], re.S)
        if q:
            x = e + q.start(1)
            if s[x] == '{': return tail(t, s, x, part)
            if s[x] == '(': return as_key(t, s, *arguments(s, x)[part])
            return False
        return bool(k) and helper(t, k.group(1), part)
    return False

def statement_end(s, i):
    while s[i] != ';':
        if s[i] in '([{': i = close(s, i); continue
        if s[i] == '"':
            i += 1
            while s[i] != '"': i += 2 if s[i] == '\\' else 1
        i += 1
    return i

FORMS = re.compile(r'UnitHandleKey|UnitAddress|(?:UnitKey|UnitRef)\b.*From<|Into<(?:\w+::)*(?:UnitKey|UnitRef)>')
def unmet(m, own, t):
    """A number where a unit is asked for."""
    s = t.b.decode(); i, j = chars(t, own['byte_start']), chars(t, own['byte_end'])
    if re.search(r'`(?:\w+::)*UnitHandle(?:: (?:\w+::)*(?:LowerHex|Display))?`(?: is not satisfied| doesn\'t implement)', m['message']) and test_code(t, own['byte_start']):
        # `{unit:x}` in a text the test expects: the number, named in the macro's arguments
        q = re.match(r'\{(\w+)(?::[^}]*)?\}', s[i:]) or re.fullmatch(r'(\w+)', s[i:j])
        a = max(s.rfind(x, 0, i) for x in ('format!(', 'assert!(', 'assert_eq!('))
        if not q or a < 0: return False
        end = close(s, s.index('(', a)); extra = f', {q.group(1)} = {q.group(1)}.raw()'
        return extra in s[a:end] or put(t, s, end - 1, end - 1, extra)
    if not FORMS.search(m['message']): return compare(m, own, t)
    if not test_code(t, own['byte_start']): return hand(t, own['line_start'], 'not in a test module')
    e = s[i:j]
    if e == 'into':
        k = re.search(r'([\w.]+)\.$', s[:i])
        if not k: return False
        i, j = k.span(1); e = s[i:j]
    if literal(e): return put(t, s, i, j, made(t, e))
    if re.fullmatch(r'[\w.]+\.0|self\.\w+', e): return hand(t, own['line_start'], 'a field')
    return as_key(t, s, i, j)

def tuple_part(t, s, own, k):
    """`helper(..)` at the end of a function gives `(.., u64)` where `(.., UnitHandle)` is wanted."""
    a, b = (re.sub(r'<[^<>]*>', '', x) for x in k.groups())
    if not a.startswith('(') or not b.startswith('('): return False
    a, b = ([y.strip() for y in x.strip('()').split(',')] for x in (a, b))
    call = re.fullmatch(r'(?:\w+::|self\.)*(\w+)\(.*\)', s[chars(t, own['byte_start']):chars(t, own['byte_end'])], re.S)
    if len(a) != len(b) or not call: return False
    parts = [n for n, (x, y) in enumerate(zip(a, b)) if y == 'u64' and x in ('_', 'UnitHandle')]
    return bool(parts) and all([helper(t, call.group(1), n) for n in parts])

def mismatch_b(m, own, t):
    label = own.get('label') or ''
    k = re.search(r'expected `([^`]*)`, found `?([^`]*)`?', label)
    s = t.b.decode(); i, j = chars(t, own['byte_start']), chars(t, own['byte_end']); e = s[i:j]
    if k and k.group(1) == 'UnitHandle' and k.group(2) == 'u64' and test_code(t, own['byte_start']):
        return as_key(t, s, i, j) or mismatch(m, own, t)
    if k and tuple_part(t, s, own, k): return True
    if 'arguments to this' in m['message']:
        done = False
        for x in m['spans']:
            q = re.search(r'expected `(u64|usize)`, found `UnitHandle`', x.get('label') or '')
            if q and x['file_name'] == t.f: done |= t.put(x['byte_end'], x['byte_end'], {'u64': '.raw_u64()', 'usize': '.raw()'}[q.group(1)])
        return done
    if k and k.groups() == ('&u64', '&UnitHandle') and test_code(t, own['byte_start']):     # the key of a mock's map
        return t.put(own['byte_end'], own['byte_end'], '.raw_u64()')
    if k and k.group(1) in ('u64', 'integer') and k.group(2) == 'UnitHandle' and re.fullmatch(r'\w+', e) and test_code(t, own['byte_start']):
        # `let mut preferred = 0;` and later a unit: the place that starts it is for the reader
        if re.search(rf'\blet mut {e} = 0;', s[(body_of(s, i) or (i,))[0]:i]): return hand(t, own['line_start'], 'a name that starts as a number')
    if k and k.group(1) == 'UnitHandle' and 'Option<UnitHandle>' in k.group(2) and e.endswith('.key()'): return t.put(own['byte_end'], own['byte_end'], '.unwrap()')
    if k and k.group(1).endswith('Option<UnitHandle>') and k.group(2) == 'integer' and literal(e):
        return put(t, s, i, j, 'None' if is_zero(e) else f'Some({made(t, e)})')
    if k and k.group(1).endswith('Option<UnitHandle>') and k.group(2) == 'UnitHandle':
        field = re.fullmatch(r'\w+', e) and s[:i].rstrip()[-1:] in ('{', ',') and s[j:].lstrip()[:1] in (',', '}') and record_literal(t, own['byte_start'])
        return put(t, s, i, j, f'{e}: Some({e})' if field else f'Some({e})')
    if k and k.group(1) in ('u64', 'usize') and k.group(2) == 'Option<UnitHandle>':      # `UnitHandle::from_u64(x)`, x an Option now
        q = re.search(PATH + r'\(\s*$', s[:i]); z = re.match(r'\s*,?\s*\)', s[j:])
        return bool(q and z) and put(t, s, q.start(), j + z.end(), e)
    return mismatch(m, own, t)

def no_method(m, own, t):
    """`.key().unwrap()` on a view, whose key is no Option; `x.raw_u64()` on a number that has become one."""
    s = t.b.decode(); i, j = chars(t, own['byte_start']), chars(t, own['byte_end'])
    if re.match(r'no method named `unwrap` found for struct `(?:\w+::)*UnitHandle`', m['message']):
        k = re.match(r'\(\)', s[j:]); q = re.search(r'\s*\.\s*$', s[:i])
        return bool(k and q) and put(t, s, q.start(), j + 2, '')
    return False

def step_b():
    def cut(f, start, what):
        s = read(f)
        m = re.search(r'(?m)^' + re.escape(start) + r' \{\n(?:(?!^\}).*\n)*^\}\n', s)
        if not m: return
        i, j = m.span()
        doc = re.search(r'(?m)(?:^///.*\n)*\Z', s[:i])
        lead = doc.start() if what else i
        if s[:lead].endswith('\n\n') and s[j:j + 1] == '\n': j += 1
        write(f, s[:lead] + s[j:])
    cut('crates/ee_sim/src/ids.rs', 'impl UnitHandleKey for u64', True)
    cut('crates/ee_sim/src/units/unit_queries.rs', 'impl UnitAddress for u64', False)
    cut('crates/ee_sim/src/world/unit.rs', 'impl From<u64> for UnitKey', False)
    cut('crates/ee_sim/src/world/unit.rs', 'impl From<u64> for UnitRef', False)
    # the test world's two units: the handle, not its number under the name of an address
    f = 'crates/ee_sim/src/world/view_tests.rs'
    s = read(f)
    s = re.sub(r'pub\(crate\) (tree|soldier)_addr: usize', r'pub(crate) \1_addr: UnitHandle', s)
    s = re.sub(r'\b(tree|soldier)_addr: (\w+)\.raw\(\)', r'\1_addr: \2', s)
    write(f, s)
    for f in sources():
        s = read(f)
        if not re.search(r'\bf\.(tree|soldier)_addr\b', s): continue
        a = r'(\w+\.(?:tree|soldier)_addr)'
        s = re.sub(rf'(?<![\w:])(?:\w+::)*UnitHandle::from_(?:raw|u64)\({a}(?: as u64)?\)(\.unwrap\(\))?', lambda m: m[1] if m[2] else f'Some({m[1]})', s)
        s = re.sub(rf'{a} as [ui]64\b', r'\1', s)
        write(f, s)
    # a query without a unit
    for f in sources():
        s = read(f)
        if not f.startswith('crates/ee_sim/') or 'UnitQueries {' not in s: continue
        path = handle_path(f, text(f))
        new = re.sub(r'(\bUnitQueries \{[^{}]*\bunit: )0\b', rf'\1None::<{path}>', s)
        if new != s: write(f, new)
    files.clear()

def asked(errors):
    """The parameters of test functions that are given a handle for a number: they take the handle.
    Not where a call gives 0: a recorder's `any unit`, or `no unit`, which stays a number at that border."""
    out = set()
    for f, i, j in {at for m in errors if (m.get('code') or {}).get('code') == 'E0308' for at in [parameter(m)] if at}:
        t = text(f); s, at = t.b.decode(), chars(t, i)
        d = [m for m in re.finditer(r'\bfn (\w+)(?:<[^(]*>)?\(', s[:at])][-1]
        method = re.match(r'\s*&?(?:mut )?self\b', s[d.end():]) is not None
        k = next(k for k, (x, y) in enumerate(arguments(s, d.end() - 1)) if x <= at < y) - method
        zero = False
        for c in re.finditer((r'\.' if method else r'(?<![\w.])(?<!fn )') + d.group(1) + r'\(', s):
            a = arguments(s, c.end() - 1)
            zero |= k < len(a) and bool(literal(s[slice(*a[k])])) and is_zero(s[slice(*a[k])].strip())
        if not zero: out.add((f, i, j))
    return out

def apply_hand():
    """The places read by a person: `file`, the text before and after, from unit_numbers_hand_X.json."""
    path = os.path.join(HERE, f'unit_numbers_hand_{SLICE}.json')
    if not os.path.exists(path): return
    n = 0
    for f, old, new in json.load(open(path)):
        s = read(f)
        if old in s and (old not in new or new not in s): write(f, s.replace(old, new)); n += 1
        elif new not in s: print(f'hand edit does not fit any more: {f}: {old[:80]!r} stands there {s.count(old)} times')
    print(n, 'edits by hand applied', flush=True)

PATH = r'(?<![\w:])(?P<path>(?:\w+::)*UnitHandle)::from_(?:raw|u64)'
UNWRAP = r'(?P<un>\s*\.(?:unwrap\(\)|expect\("[^"]*"\)))?'
def in_tests(s, i):
    """Whether `fixture`, which only the tests of ee_sim have, is there at s[i]."""
    return '#[cfg(test)]' in s[:i] or '#[test]' in s[:i]
def step_c():
    """Plain numbers and constants, in ee_sim/src only: `fixture` is not there for others."""
    for f in sources():
        if not f.startswith('crates/ee_sim/src/') or f.endswith('/ids.rs'): continue
        s = old = read(f); own = 'test' in os.path.basename(f) or '/tests/' in f
        def fixed(m):
            n = LIT.fullmatch(m['n']).group(1)
            if int(n.replace('_', ''), 0) == 0 or not (own or in_tests(m.string, m.start())): return m[0]
            h = f"{m['path']}::fixture({n})"
            return h if m['un'] else f'Some({h})'
        s = re.sub(PATH + rf'\(\s*(?P<n>{LIT.pattern}),?\s*\)' + UNWRAP, fixed, s)
        for m in list(re.finditer(rf'\bconst (\w+): (?:u64|usize) = ({LIT.pattern});', s)):
            name, n = m.group(1), LIT.fullmatch(m.group(2)).group(1)
            uses = PATH + rf'\({name}\)' + UNWRAP
            u = re.search(uses, s)
            if not u or int(n.replace('_', ''), 0) == 0 or not (own or in_tests(s, m.start())): continue
            if len(re.findall(rf'\bconst {name}:', s)) > 1: print(f'{f}: more than one const {name}, for the hand'); continue
            # a recorder's number, most of the time: it stays one (uu_body_tests, cls_condition_tests)
            if len(re.findall(uses, s)) < 0.6 * (len(re.findall(rf'\b{name}\b', s)) - 1): continue
            s = s.replace(m[0], f"const {name}: {u['path']} = {u['path']}::fixture({n});")
            s = re.sub(uses, lambda k: name if k['un'] else f'Some({name})', s)
        if s != old: write(f, s)

HELPERS_D = {'cls_move_tests.rs': ['add'], 'cls_transport_tests.rs': ['add', 'land_transport', 'soldier'],
             'cls_building_tests.rs': ['add'], 'cls_carrier_tests.rs': ['carrier_world'], 'group_obj_tests.rs': ['unit'],
             'standalone_production.rs': ['training_session']}
def step_d():
    """The helpers of the tests that give a unit's number (`UnitHandle::from_u64(name)` follows in their callers)."""
    for f in sources():
        if os.path.basename(f) in ('cls_move_tests.rs', 'cls_transport_tests.rs', 'cls_building_tests.rs', 'cls_carrier_tests.rs'):
            # the mocks' own lookups take what the product's take: a handle or an optional one
            s = read(f)
            new = re.sub(r'\.(u|unit_class_fields|cls)\((?:\w+::)*UnitHandle::opt_u64\((\w+)\)\)', r'.\1(\2)', s)
            new = re.sub(r'(?<!fn )\bunit_handle\((\w+)\)', r'\1', new).replace('.map(unit_handle)', '')
            if new != s: write(f, new)
        for name in HELPERS_D.get(os.path.basename(f), []):
            t = text(f); s = t.b.decode()
            m = re.search(rf'\bfn {name}(?:<[^(]*>)?\(', s)
            if not m: print(f'{f}: no helper {name} any more'); continue
            k = re.compile(r'\s*->\s*([^{;]*?)\s*\{').match(s, close(s, m.end() - 1))
            ty = k.group(1) if k else ''
            parts = [n for n, (x, y) in enumerate(arguments(ty, 0)) if ty[x:y].strip() == 'u64'] if ty.startswith('(') else [None] if ty == 'u64' else []
            if not parts: print(f'{f}: helper {name} gives {ty}: done already'); continue
            for part in parts: helper(t, name, part)
        if f in files: files[f].save(); del files[f]
    files.clear()

def step_e():
    """`UnitHandle::from_u64(x.as_handle())` is `x.key()`; a view's key is no Option (the rounds take the `.unwrap()`)."""
    for f in sources():
        if f.endswith('/ids.rs'): continue
        s = read(f); at, n = 0, 0
        while True:
            m = re.compile(PATH + r'\(').search(s, at)
            if not m: break
            at, end = m.end(), close(s, m.end() - 1)
            e = s[m.end():end - 1].strip().rstrip(',')
            k = re.fullmatch(r'(.*?)\s*\.(as_handle|handle)\(\)', e, re.S)
            if not k: continue
            base = k.group(1); u = re.compile(UNWRAP).match(s, end)
            if k.group(2) == 'handle':       # a view's
                new = base + '.key()' if u['un'] else f'Some({base}.key())'
                end = u.end()
            else: new = base + '.key()'
            s = s[:m.start()] + new + s[end:]; at = m.start(); n += 1
        if n: write(f, s)

STEPS = {'B': step_b, 'C': step_c, 'D': step_d, 'E': step_e}
if SLICE not in STEPS: sys.exit(f'slice {SLICE} is not written yet')
before = count(); apply_hand(); STEPS[SLICE]()
if '--start-only' in sys.argv: sys.exit(print(before, count()))
RULES = {'E0277': unmet, 'E0308': mismatch_b, 'E0599': no_method, 'E0605': cast, 'E0606': cast, 'E0607': cast,
         'E0369': compare, 'E0412': missing, 'E0433': missing, 'E0425': missing, 'E0631': mapped}
# the workspace build turns ee_sim's `test-world` on: what is `cfg(not(..))` of it shows only in ee_sim's own build
ALONE = ('-p', 'ee_sim', '--features', 'ee_sim/test-rng')
def rounds():
    global files, HELPERS, WHY
    left = []
    for n in range(1, ROUNDS + 1):
        errors = compile_round(n) or compile_round(f'{n}-alone', ALONE); files, left, kinds, WHY = {}, [], collections.Counter(), {}
        SEEN.clear(); HELPERS = asked(errors)
        for m in errors:
            primary = next((s for s in m['spans'] if s['is_primary']), m['spans'][0]); own = origin(primary)
            code = (m.get('code') or {}).get('code'); kinds[code] += 1
            if not own['file_name'].startswith('crates/'): left.append((m, own)); continue
            t = text(own['file_name']); rule = RULES.get(code)
            if primary is not own and code == 'E0308': rule = None
            try: done = rule and rule(m, own, t)
            except (IndexError, ValueError, StopIteration) as e: done = hand(t, own['line_start'], f'the rule failed: {e!r}')
            if not done: left.append((m, own))
        done = sum(t.save() for t in files.values() if t.edits)
        print(f'round {n}: {len(errors)} errors {dict(kinds)}, {done} rewritten, {len(left)} without a rule', flush=True)
        with open(os.path.join(ROOT, 'build/numbers-left.txt'), 'w') as f:
            for m, own in left:
                code = own['text'][0]['text'].strip() if own.get('text') else ''
                f.write(f"{own['file_name']}:{own['line_start']}: {m['message'][:150]} | {own.get('label') or ''} | {code}\n")
        if not done: return left, n
    sys.exit(f'NOT DONE: {ROUNDS} rounds were not enough; start the same command again')
left, last = rounds()
if left: sys.exit(f'NOT DONE: {len(left)} places for the hand, listed in build/numbers-left.txt; change them, then start again')
WRITES = 0
changed = subprocess.run(['git', 'diff', '--name-only', 'HEAD', '--', 'crates/*.rs'], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
for f in changed:
    was = subprocess.run(['git', 'show', 'HEAD:' + f], cwd=ROOT, capture_output=True, text=True).stdout
    s = read(f); new = tidy(fold(s, ''.join(was.split())), {l.strip() for l in was.splitlines()})
    if new != s: write(f, new)
errors = compile_round('unused') or compile_round('unused-alone', ALONE) if WRITES else []
cut = unused_imports('unused' if WRITES else last)
if cut: errors = compile_round('last')
subprocess.run(['cargo', 'fmt', '--all'], cwd=ROOT)
print('before', before); print('after', count())
if errors: sys.exit(f'NOT DONE: {len(errors)} errors after the folding; start again')
print(f'DONE: slice {SLICE}, the workspace compiles, all targets')
