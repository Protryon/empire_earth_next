#!/usr/bin/env python3
"""One `Units::insert`, which names the new unit by `UnitHandle` (the u64 form and `insert_unit` go).

    python3 -I unit_insert_codemod.py WORKTREE [--rounds N] [--jobs N] [--start-only | --try]

Step 1 rewrites crates/ee_sim/src/world/unit.rs and renames the `insert_unit` calls. Step 2 compiles, reads rustc's
JSON messages and rewrites each place that still wants a number, until a round changes nothing. What is left is listed
in WORKTREE/build/insert-left.txt. The last line says DONE (exit 0) or NOT DONE (exit 1). It can start again at any
point, on the same tree or after a merge; running it on a tree that is done changes nothing.
"""
import json, os, re, subprocess, sys, collections

ROOT = os.path.abspath(sys.argv[1])
def opt(name, default):
    return int(sys.argv[sys.argv.index(name) + 1]) if name in sys.argv else default
ROUNDS, JOBS = opt('--rounds', 12), opt('--jobs', 6)
HEAVY = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'heavy.sh')
if not os.path.exists(HEAVY): HEAVY = '/usr/bin/env'      # the shared machine's queue, when it is there
UNIT = 'crates/ee_sim/src/world/unit.rs'

def sources():
    out = subprocess.run(['git', 'ls-files', 'crates/*.rs'], cwd=ROOT, capture_output=True, text=True, check=True)
    return out.stdout.split()

def read(f): return open(os.path.join(ROOT, f), encoding='utf-8').read()
WRITES = 0
def write(f, s):
    global WRITES
    WRITES += 1
    open(os.path.join(ROOT, f), 'w', encoding='utf-8').write(s)

def close(s, i):
    """The index after the bracket that closes the one at s[i] (strings and comments skipped)."""
    depth, n = 0, len(s)
    while i < n:
        c = s[i]
        if c == '"':
            i += 1
            while s[i] != '"': i += 2 if s[i] == '\\' else 1
        elif s.startswith('//', i):
            i = s.find('\n', i)
            if i < 0: return n
        elif c == "'" and i + 2 < n and (s[i + 2] == "'" or s[i + 1] == '\\'):
            i = s.index("'", i + 2)
        elif c in '([{': depth += 1
        elif c in ')]}':
            depth -= 1
            if depth == 0: return i + 1
        i += 1
    return n

def arguments(s, i):
    """The top level arguments of the call whose '(' is at s[i], as (start, end)."""
    end, out, start, j = close(s, i) - 1, [], i + 1, i + 1
    while j < end:
        c = s[j]
        if c in '([{': j = close(s, j); continue
        if c == '"':
            j += 1
            while s[j] != '"': j += 2 if s[j] == '\\' else 1
        elif s.startswith('//', j): j = s.find('\n', j)
        elif c == ',': out.append((start, j)); start = j + 1
        j += 1
    if s[start:end].strip(): out.append((start, end))
    return out

def step_one():
    s = read(UNIT)
    if 'pub fn insert_unit(' in s: one_insert(s)
    # (also after a merge that brought the new unit.rs: the branch's own calls still have the old name)
    for f in sources():
        s = read(f)
        if '.insert_unit(' not in s: continue
        out, last = [], 0
        for m in re.finditer(r'\.insert_unit\(', s):
            if len(arguments(s, m.end() - 1)) == 2:
                out += [s[last:m.start()], '.insert(']; last = m.end()
        if out: write(f, ''.join(out) + s[last:])

def one_insert(s):
    def to(old, new):
        nonlocal s
        if s.count(old) != 1: sys.exit(f'{UNIT} has changed, step 1 needs a look: {old[:90]!r} stands there {s.count(old)} times')
        s = s.replace(old, new)
    to('pub fn insert(&mut self, mut unit: Box<Unit>, pooled: bool) -> (UnitId, u64) {',
       'pub fn insert(&mut self, mut unit: Box<Unit>, pooled: bool) -> (UnitId, UnitHandle) {')
    to('Returns its generational [`UnitId`] and `u64` handle.', 'Returns its generational [`UnitId`] and its handle.')
    to('''        let handle = self.name(&mut unit);
        let key = unit.key;
''', '''        let handle = self.name(&mut unit);
''')
    to('''        if let Some(key) = key {
            self.by_handle.insert(key, id);
        }
        (id, handle)''', '''        self.by_handle.insert(handle, id);
        (id, handle)''')
    to('''    pub fn name(&mut self, unit: &mut Unit) -> u64 {
        unit.key = Some(self.keys.admit(unit.key, |key| self.by_handle.contains(key)));
        unit.as_handle()
''', '''    pub fn name(&mut self, unit: &mut Unit) -> UnitHandle {
        let key = self.keys.admit(unit.key, |key| self.by_handle.contains(key));
        unit.key = Some(key);
        key
''')
    i = s.index('    /// [`Self::insert`] with the unit named by its typed handle.')
    j = s.index('    /// Looks up the [`UnitId`] of a unit handle.', i)
    s = s[:i] + s[j:]
    write(UNIT, s)

def compile_round(n, what=('--workspace',)):
    log = os.path.join(ROOT, 'build', f'insert-{n}.json')
    os.makedirs(os.path.dirname(log), exist_ok=True)
    with open(log, 'w') as f, open(log[:-5] + '.err', 'w') as e:
        subprocess.run([HEAVY, 'cargo', 'check', *what, '--all-targets', '--keep-going', '-j', str(JOBS),
                        '--message-format', 'json'], cwd=ROOT, stdout=f, stderr=e)
    seen, out, success = set(), [], None
    for line in open(log):
        if not line.startswith('{'): continue
        m = json.loads(line)
        if m.get('reason') == 'build-finished': success = m['success']
        if m.get('reason') != 'compiler-message' or m['message']['level'] != 'error': continue
        m = m['message']
        if not m['spans']: continue
        # (every `assert_eq!` names the same place of the library: the call in our source tells them apart)
        key = (m['message'], tuple((s['file_name'], s['byte_start'], s['byte_end']) for s in map(origin, m['spans'])))
        if key not in seen: seen.add(key); out.append(m)
    # a killed compiler or cargo leaves no error in our source: that is not a clean tree
    if success is None or not success and not out:
        sys.exit(f'NOT DONE: compile {n} stopped without a compile error (see {log[:-5]}.err); start the same command again')
    return out

def unused_imports(n):
    """Takes out the imports of `UnitHandle` that round n's compile found unused -> how many."""
    cuts = collections.defaultdict(set)
    for line in open(os.path.join(ROOT, 'build', f'insert-{n}.json')):
        if not line.startswith('{'): continue
        m = json.loads(line)
        if m.get('reason') != 'compiler-message' or (m['message'].get('code') or {}).get('code') != 'unused_imports': continue
        if not re.fullmatch(r'unused import: `(?:\w+::)*UnitHandle`', m['message']['message']): continue
        for c in m['message']['children']:
            for x in c['spans']:
                if x['suggested_replacement'] == '': cuts[x['file_name']].add((x['byte_start'], x['byte_end']))
    for f, spans in cuts.items():
        b = read(f).encode()
        for i, j in sorted(spans, reverse=True): b = b[:i] + b[j:]
        open(os.path.join(ROOT, f), 'wb').write(b)
    return len(cuts)

def origin(span):
    """The span in our own source: a macro's argument is reported inside the macro."""
    while span['file_name'].startswith('/') and span.get('expansion'): span = span['expansion']['span']
    return span

SIMPLE = re.compile(r'^[\w.:]+(\([^()]*\))?$')
def number(e, ty):
    e = e.strip()
    if e.startswith('*'): e = '(' + e + ')'
    elif not SIMPLE.match(e) and not re.match(r'^[\w.:()&, ]*\)$', e): e = '(' + e + ')'
    return e + {'u64': '.raw_u64()', 'usize': '.raw()'}[ty]

FROM = re.compile(r'(?<![\w:])(?:[\w]+::)*UnitHandle::(?:from_u64|from_raw|from_key)\(\s*$')
class Text:
    """A file's bytes (rustc counts bytes) and the edits of this round."""
    def __init__(self, f):
        self.f, self.b, self.edits = f, read(f).encode(), {}
    def get(self, i, j): return self.b[i:j].decode()
    def put(self, i, j, new): self.edits.setdefault((i, j), new); return True
    def around(self, i, j, e):
        """`UnitHandle::from_u64(e)` around the expression i..j becomes `Some(e)` or, unwrapped, `e`."""
        before = self.get(max(0, i - 120), i) if not self.b[max(0, i - 120)] & 0x80 else self.b[max(0, i - 120):i].decode(errors='replace')
        m = FROM.search(before)
        if not m: return False
        start = i - len(before[m.start():].encode())
        after = self.b[j:j + 200].decode(errors='replace')
        k = re.match(r'\s*,?\s*\)', after)
        if not k: return False
        end, rest = j + len(k.group().encode()), after[k.end():]
        u = re.match(r'\s*\.(unwrap\(\)|expect\("[^"]*"\))', rest)
        if u: return self.put(start, end + len(u.group().encode()), e)
        q = re.match(r'\?', rest)
        return self.put(start, end + (1 if q else 0), e if q else f'Some({e})')
    def save(self):
        done, limit, n = self.b, len(self.b) + 1, 0
        for (i, j), new in sorted(self.edits.items(), reverse=True):
            if j > limit: continue          # inside an edit of this round: the next round sees it
            done = done[:i] + new.encode() + done[j:]; limit = i; n += 1
        open(os.path.join(ROOT, self.f), 'wb').write(done)
        return n

files = {}
def text(f):
    if f not in files: files[f] = Text(f)
    return files[f]

def handle_path(f, t):
    if re.search(rb'(?m)^use [^;]*\bUnitHandle\b', t.b): return 'UnitHandle'
    return 'crate::ids::UnitHandle' if f.startswith('crates/ee_sim/src/') else 'ee_sim::ids::UnitHandle'

def in_trait_impl(t, i):
    """Whether the fn whose return type is at i belongs to a trait's impl (its signature is not ours to change)."""
    head = t.b[:i].decode(errors='replace')
    m = None
    for m in re.finditer(r'(?m)^( *)(?:unsafe )?(impl\b[^{;]*)\{', head): pass
    if not m or ' for ' not in m.group(2): return False
    return close(head + '\n', m.end() - 1) >= len(head)

def parameter(m):
    """The type of the `x: u64` that the argument is given to, as (file, start, end), when a test's own function asks."""
    f = origin(next(s for s in m['spans'] if s['is_primary']))['file_name']
    for c in m['children']:
        if 'defined here' not in c['message']: continue
        for s in c['spans']:
            if s['is_primary'] or s['file_name'] != f: continue
            t = text(f)
            k = re.fullmatch(r'\w+: (u64|usize)', t.get(s['byte_start'], s['byte_end']))
            own = re.search(rb'#\[cfg\(test\)\]\s*(?:pub(?:\([\w ]+\))? )?fn \w+\([^{}]*$', t.b[:s['byte_start']]) is not None
            if k and (own or test_code(t, s['byte_start'])): return (f, s['byte_end'] - len(k.group(1)), s['byte_end'])
    return None

def helpers(errors):
    """The test functions that are given a handle or a literal for a number at every call: they take the handle."""
    n = collections.Counter(at for m in errors if (m.get('code') or {}).get('code') == 'E0308' for at in [parameter(m)] if at)
    out = set()
    for (f, i, j), given in n.items():
        t = text(f)
        s, at = t.b.decode(), len(t.b[:i].decode())
        d = [m for m in re.finditer(r'\bfn (\w+)\(', s[:at])][-1]
        method = re.match(r'\s*&?(?:mut )?self\b', s[d.end():]) is not None
        k = next(k for k, (x, y) in enumerate(arguments(s, d.end() - 1)) if x <= at < y) - method
        calls = [m for m in re.finditer((r'\.' if method else r'(?<![\w.])(?<!fn )') + d.group(1) + r'\(', s)]
        literal = 0
        for c in calls:
            a = arguments(s, c.end() - 1)
            literal += k < len(a) and re.fullmatch(r'\s*(?!0(?:_?u64)?\s*$)[\dxA-Fa-f_]+\s*', s[slice(*a[k])]) is not None
        if method or given + literal >= len(calls): out.add((f, i, j))
    return out
HELPERS = set()

def mismatch(m, primary, t):
    i, j = primary['byte_start'], primary['byte_end']
    e = t.get(i, j)
    label = primary.get('label') or ''
    found = re.search(r'expected `([^`]*)`, found `?([^`]*)`?', label)
    if not found: return False
    want, have = found.groups()
    if have == 'UnitHandle' and want in ('u64', 'usize'):
        if t.around(i, j, e): return True
        if parameter(m) in HELPERS: return t.put(*parameter(m)[1:], handle_path(t.f, t))
        for s in m['spans']:
            if s['is_primary'] or s['file_name'] != t.f: continue
            r = t.get(s['byte_start'], s['byte_end'])
            why = s.get('label') or ''
            if 'expected due to this' in why and r == want:
                return t.put(s['byte_start'], s['byte_end'], handle_path(t.f, t))
            if 'because of return type' in why and r == want and not in_trait_impl(t, s['byte_start']) and test_code(t, i):
                return t.put(s['byte_start'], s['byte_end'], handle_path(t.f, t))
        if tuple_return(t, i, want): return True
        # `Record { unit }`
        before, after = t.b[:i].rstrip()[-1:], t.b[j:].lstrip()[:1]
        if re.fullmatch(r'\w+', e) and before in b'{,' and after in b',}' and record_literal(t, i):
            return t.put(i, j, f'{e}: {number(e, want)}')
        return t.put(i, j, number(e, want))
    if want == 'UnitHandle' and have == 'integer' and re.fullmatch(r'[1-9][\dxA-Fa-f_]*|0x[\dA-Fa-f_]+', e) \
            and t.f.startswith('crates/ee_sim/src/') and test_code(t, i):
        return t.put(i, j, f'{handle_path(t.f, t)}::fixture({e})')
    if want == 'UnitHandle' and have in ('u64', 'usize'):
        if e.endswith('.raw_u64()'): return t.put(i, j, e[:-len('.raw_u64()')])
        # `handle == number`
        before = t.b[max(0, i - 200):i].decode(errors='replace')
        k = re.search(r'([\w.]+)(\s*(?:==|!=)\s*)$', before)
        if k:
            start = i - len(before[k.start():].encode())
            return t.put(start, start + len(k.group(1).encode()), number(k.group(1), have))
    if have.count('UnitHandle') and 'UnitHandle' not in want:
        for s in m['spans']:
            if s['is_primary'] or s['file_name'] != t.f: continue
            why, r = s.get('label') or '', t.get(s['byte_start'], s['byte_end'])
            if ('because of return type' in why or 'expected due to this' in why) and re.search(r'\bu64\b', r):
                if in_trait_impl(t, s['byte_start']) or not test_code(t, i): return False
                # only the places where the handle stands
                parts, wants = re.findall(r'\w+', have), re.findall(r'\w+', want)
                if len(parts) != len(wants): return False
                at, k = -1, 0
                numbers = [p for p, w in zip(parts, wants) if w == 'u64']
                new = re.sub(r'\bu64\b', lambda _: (handle_path(t.f, t) if numbers.pop(0) == 'UnitHandle' else 'u64') if numbers else 'u64', r)
                return new != r and t.put(s['byte_start'], s['byte_end'], new)
    return False

def tuple_return(t, i, want):
    """`(world, unit)` at the end of a test function whose type says `u64` there: the type names the handle."""
    if not test_code(t, i): return False
    s = t.b.decode(); at = len(t.b[:i].decode())
    depth, k = 0, at - 1
    while k >= 0 and (depth or s[k] != '('):
        if s[k] in ')]}': depth += 1
        elif s[k] in '([{':
            if not depth: return False
            depth -= 1
        k -= 1
    if k < 0 or s[:k].rstrip()[-1:] not in (';', '}') or not re.match(r'\s*\}', s[close(s, k):]): return False
    parts = arguments(s, k)
    n = next((n for n, (x, y) in enumerate(parts) if x <= at < y), None)
    d = [m for m in re.finditer(r'\bfn \w+\([^{};]*?\)\s*->\s*(?=\()', s[:k])]
    if n is None or not d or d[-1].start() < s.rfind('fn ', 0, k): return False
    types = arguments(s, d[-1].end())
    if len(types) != len(parts) or s[slice(*types[n])].strip() != want: return False
    x, y = types[n]
    lead = len(s[x:y]) - len(s[x:y].lstrip())
    b = lambda q: len(s[:q].encode())
    return t.put(b(x + lead), b(x + lead + len(want)), handle_path(t.f, t))

def record_literal(t, i):
    """Whether the innermost open brace before i follows a type's name."""
    depth, s, k = 0, t.b, i - 1
    while k >= 0:
        c = s[k:k + 1]
        if c in b')]}': depth += 1
        elif c in b'([{':
            if depth == 0:
                return c == b'{' and re.search(rb'(?:^|[^\w])(?:\w+::)*[A-Z]\w*\s*$', s[max(0, k - 80):k]) is not None \
                    and not re.search(rb'->\s*[\w:]+\s*$', s[max(0, k - 80):k])
            depth -= 1
        k -= 1
    return False

def test_code(t, i):
    return '/tests/' in t.f or 'test' in os.path.basename(t.f) or '/tests.rs' in t.f \
        or 0 <= t.b.find(b'#[cfg(test)]\nmod ') < i or b'#[test]' in t.b[:i]

def cast(m, primary, t):
    i, j = primary['byte_start'], primary['byte_end']
    e = t.get(i, j)
    k = re.fullmatch(r'(.*\S)\s+as\s+([\w:]+)', e, re.S)
    if not k: return False
    base, ty = k.groups()
    if t.around(i, j, base): return True
    if ty == 'u64': return t.put(i, j, number(base, 'u64'))
    if ty in ('usize', 'P'): return t.put(i, j, number(base, 'usize'))
    return t.put(i, j, f"{number(base, 'usize')} as {ty}")

def compare(m, primary, t):
    """`assert_eq!(a, b)` and `a == b` between a handle and a number."""
    k = re.match(r"can't compare `(&*)(?:\w+::)*(\w+|\{integer\})` with `(&*)(?:\w+::)*(\w+|\{integer\})`", m['message'])
    if not k: return False
    left, right = k.group(2), k.group(4)
    if 'UnitHandle' not in (left, right) or not {left, right} & {'u64', 'usize', '{integer}'}: return False
    i, j = primary['byte_start'], primary['byte_end']
    e = t.get(i, j)
    call = re.match(r'(?:\w+::)*(?:debug_)?assert_(?:eq|ne)!\s*\(', e)
    if call:
        base = i + len(call.group().encode()) - 1
        s = t.b[base:j].decode()
        a = arguments(s, 0)[:2]
        spans = [(base + len(s[:x].encode()), base + len(s[:y].encode())) for x, y in a]
    else:
        # the operator is the span
        line = t.b[max(0, i - 200):j + 200].decode(errors='replace')
        a = re.search(r'([\w.]+(?:\(\))?)\s*$', t.b[max(0, i - 200):i].decode(errors='replace'))
        b = re.match(r'\s*([\w.]+(?:\(\))?)', t.b[j:j + 200].decode(errors='replace'))
        if not a or not b: return False
        spans = [(i - len(a.group().encode()), i - len(a.group().encode()) + len(a.group(1).encode())),
                 (j + len(b.group()[:b.start(1)].encode()), j + len(b.group().encode()))]
    side = 0 if left == 'UnitHandle' else 1
    kind = {'{integer}': 'u64'}.get((right, left)[side], (right, left)[side])
    x, y = spans[1 - side]
    other = t.get(x, y)
    if other.rstrip().endswith('.handle()'):
        return t.put(x, y, other.rstrip()[:-len('.handle()')] + '.key()')
    if other.rstrip().endswith('.as_handle()') and call:
        a, b = spans[side]
        mine = t.get(a, b)
        t.put(a, b, mine[:len(mine) - len(mine.lstrip())] + f'Some({mine.strip()})')
        return t.put(x, y, other.rstrip()[:-len('.as_handle()')] + '.key()')
    if other.rstrip().endswith('.raw_u64()'):
        e = other.rstrip()
        return t.put(x, y, e[:-len('.raw_u64()')])
    x, y = spans[side]
    e = t.get(x, y)
    lead = e[:len(e) - len(e.lstrip())]
    if e.strip().startswith('['):
        s = e.strip()
        parts = [s[a:b].strip() for a, b in arguments(s, 0)]
        if not all(re.fullmatch(r'[\w.]+', q) for q in parts): return False
        return t.put(x, y, lead + '[' + ', '.join(number(q, kind) for q in parts) + ']')
    return t.put(x, y, lead + number(e, kind))

def mapped(m, primary, t):
    """`.map(UnitHandle::from_u64)` over handles."""
    i, j = primary['byte_start'], primary['byte_end']
    if not re.fullmatch(r'(?:\w+::)*UnitHandle::from_u64', t.get(i, j)): return False
    return t.put(i, j, 'Some')

def missing(m, primary, t):
    """A bare `UnitHandle` this script wrote where the module does not import it."""
    i, j = primary['byte_start'], primary['byte_end']
    if t.get(i, j) != 'UnitHandle' or t.b[max(0, i - 2):i] == b'::': return False
    return t.put(i, j, 'crate::ids::UnitHandle' if t.f.startswith('crates/ee_sim/src/') else 'ee_sim::ids::UnitHandle')

def count():
    n = collections.Counter()
    for f in sources():
        s = read(f)
        n['UnitHandle::from_u64/from_raw'] += len(re.findall(r'UnitHandle::(?:from_u64|from_raw)\b', s))
        n['.raw_u64()/.raw()'] += len(re.findall(r'\.raw(?:_u64)?\(\)', s))
        n['.as_handle()'] += s.count('.as_handle()')
        n['.insert_unit('] += s.count('.insert_unit(')
    return dict(n)

before = count()
step_one()
if '--start-only' in sys.argv: sys.exit(print(before, count()))
left = []
for n in range(1, ROUNDS + 1):
    errors = compile_round(n)
    files, left, kinds = {}, [], collections.Counter()
    HELPERS = helpers(errors)
    for m in errors:
        primary = next((s for s in m['spans'] if s['is_primary']), m['spans'][0])
        own = origin(primary)
        if own['file_name'].startswith('/') or not own['file_name'].startswith('crates/'): left.append((m, own)); continue
        t, code = text(own['file_name']), (m.get('code') or {}).get('code')
        rule = {'E0308': mismatch, 'E0605': cast, 'E0606': cast, 'E0607': cast, 'E0277': compare, 'E0369': compare,
                'E0412': missing, 'E0433': missing, 'E0425': missing, 'E0631': mapped}.get(code)
        if primary is not own and code == 'E0308': rule = None
        kinds[code] += 1
        if not (rule and rule(m, own, t)): left.append((m, own))
    done = sum(t.save() for t in files.values() if t.edits)
    print(f'round {n}: {len(errors)} errors {dict(kinds)}, {done} rewritten, {len(left)} for the hand', flush=True)
    if not done: break
else:
    if left: sys.exit(f'NOT DONE: {ROUNDS} rounds were not enough; start the same command again')
if '--try' in sys.argv: sys.exit(f'tried only: {len(left)} for the hand')
WRITES = 0
# a handle made a number and a handle again says the same as the handle
NUMBER = re.compile(r'\.raw(?:_u64)?\(\)\s*,?\s*$')
MAKES = re.compile(r'(?<![\w:])(?:\w+::)*UnitHandle::(from_u64|from_raw|fixture|known|list)\(')
NUMBER_IN = re.compile(r'\.raw(?:_u64)?\(\)')
def plain(e):
    """`x` of `x.raw_u64()`."""
    m = NUMBER.search(e)
    if not m: return None
    e = e[:m.start()].strip()
    if e.startswith('(') and close(e, 0) == len(e): e = e[1:-1]
    return e
def fold(s, old):
    """`old` is the file before: a conversion it had may start from another kind of handle, and stays."""
    at = 0
    while True:
        m = MAKES.search(s, at)
        if not m: return s
        at, end = m.end(), close(s, m.end() - 1)
        inner, rest, kind = s[m.end():end - 1].strip(), s[end:], m.group(1)
        if ''.join(s[m.start():end].split()) in old: continue
        if kind in ('known', 'list'):
            k = inner.index('[') if '[' in inner else -1
            if k < 0 or close(inner, k) != len(inner) or inner[:k] not in ('', 'vec!'): continue
            parts = [plain(inner[x:y]) for x, y in arguments(inner, k)]
            if not parts or None in parts: continue
            new = inner[:k] + '[' + ', '.join(parts) + ']'
        else:
            new = plain(inner)
            if new is None: continue
            if kind != 'fixture':
                u = re.match(r'\s*\.(?:unwrap\(\)|expect\("[^"]*"\))', rest)
                if u: rest = rest[u.end():]
                else: new = f'Some({new})'
        s = s[:m.start()] + new + rest
        at = m.start()
for f in sources():
    s = read(f)
    was = subprocess.run(['git', 'show', 'HEAD:' + f], cwd=ROOT, capture_output=True, text=True).stdout if NUMBER_IN.search(s) else ''
    new = fold(s, ''.join(was.split()))
    if new != s: write(f, new)
def block_end(s, i):
    """The index of the bracket that closes the block around s[i]."""
    while i < len(s):
        c = s[i]
        if c in '([{': i = close(s, i); continue
        if c in ')]}': return i
        if c == '"':
            i += 1
            while s[i] != '"': i += 2 if s[i] == '\\' else 1
        elif s.startswith('//', i): i = s.find('\n', i)
        i += 1
    return i
FIELD, SAME = re.compile(r'\b(\w+): \1\b(?=\s*[,}])'), re.compile(r'^\s*let (\w+) = \1;\n$')
SOME = re.compile(r'^[ \t]*let (\w+) = Some\((\w+)\);\n', re.M)
def tidy(s, old):
    """The short forms clippy asks for, only in lines the rewrite made (`old`: the lines of the file before)."""
    out = []
    for l in s.splitlines(keepends=True):
        if l.strip() not in old:
            if SAME.match(l): continue
            l = FIELD.sub(r'\1', l)
        out.append(l)
    s, at = ''.join(out), 0
    while True:
        m = SOME.search(s, at)
        if not m: return s
        at, (name, inner) = m.end(), m.groups()
        if m.group().strip() in old: continue
        end = block_end(s, at)
        body = s[at:end]
        # (another binding of either name in the block: leave it to the reader)
        if re.search(rf'\blet\b[^=;]*\b(?:{name}|{inner})\b[^=;]*=', body): continue
        # (`let x = Some(x);`: only when nothing but `x.unwrap()` follows, and then the line goes)
        uses = re.findall(rf'(?<![\w.]){name}\b(\.(?:unwrap\(\)|expect\("[^"]*"\)))?', body)
        if name == inner and not all(uses): continue
        new = re.sub(rf'(?<![\w.]){name}\.(?:unwrap\(\)|expect\("[^"]*"\))', inner, body)
        if new == body: continue
        keep = '' if name == inner or not re.search(rf'(?<![\w.]){name}\b', new) else m.group()
        s = s[:m.start()] + keep + new + s[end:]
        at = m.start() + len(keep)
changed = subprocess.run(['git', 'diff', '--name-only', 'HEAD', '--', 'crates/*.rs'], cwd=ROOT, capture_output=True, text=True, check=True)
for f in changed.stdout.split():
    if not os.path.exists(os.path.join(ROOT, f)): continue
    s = read(f)
    was = subprocess.run(['git', 'show', 'HEAD:' + f], cwd=ROOT, capture_output=True, text=True).stdout
    new = tidy(s, {l.strip() for l in was.splitlines()})
    if new != s: write(f, new)
if not left:
    # an import may be unused in one target only, so the tree compiles once more after a cut
    # (nothing folded: the last round compiled this very tree)
    last = 'unused' if WRITES else n
    errors = compile_round('unused') if WRITES else []
    cut = unused_imports(last)
    print(cut, 'files with an unused import', flush=True)
    if cut: errors = compile_round('last')
    left = [(m, origin(next((s for s in m['spans'] if s['is_primary']), m['spans'][0]))) for m in errors]
# (the folding and cargo fmt may move a line: the text finds it)
with open(os.path.join(ROOT, 'build/insert-left.txt'), 'w') as f:
    for m, own in left:
        code = own['text'][0]['text'].strip() if own.get('text') else ''
        f.write(f"{own['file_name']}:{own['line_start']}: {m['message']} | {own.get('label') or ''} | {code}\n")
print(len(left), 'for the hand after folding', flush=True)
subprocess.run(['cargo', 'fmt', '--all'], cwd=ROOT)
print('before', before); print('after', count())
if left: sys.exit(f'NOT DONE: {len(left)} places for the hand, listed in build/insert-left.txt; change them, then start again')
print('DONE: the workspace compiles, all targets')
