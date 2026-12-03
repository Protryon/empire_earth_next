"""Census of C++ data fields vs. Rust records (read only)."""
import re, json, sys, csv
from collections import defaultdict, Counter
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from cparse import REPO, parse_file, strip, strip_pp, parse_text

OUT = REPO / 'build' / 'records_census'
OUT.mkdir(parents=True, exist_ok=True)

# ---------------------------------------------------------------- files
def rel(p):
    return p.relative_to(REPO).as_posix()

REPORT_DIRS = ['include/ee', 'include/lle', 'src']
TYPE_DIRS = ['include/ee', 'include/lle', 'include/gx', 'include/platform', 'include/dx7', 'src']
files = []
for d in TYPE_DIRS:
    for ext in ('*.h', '*.cpp', '*.inl', '*.hpp'):
        files += [p for p in (REPO / d).rglob(ext) if 'ThirdParty' not in p.parts]
files = sorted(set(files))
rust_headers = sorted((REPO / 'include/rust').rglob('*.h'))

texts = {}
classes = {}        # name -> Klass (best)
all_classes = defaultdict(list)
for p in files:
    r = rel(p)
    try:
        cl, text = parse_file(p, r)
    except Exception as e:
        print('parse fail', r, e)
        continue
    texts[r] = text
    for k in cl:
        k.rust = False
        all_classes[k.name].append(k)

rust_records = {}
for p in rust_headers:
    r = rel(p)
    cl, text = parse_file(p, r)
    texts[r] = text
    for k in cl:
        k.rust = True
        rust_records.setdefault(k.name, k)

def best(lst):
    # the definition with the most fields (a header over a forward-ish stub); prefer include/
    return max(lst, key=lambda k: (len(k.fields) + (5 if k.has_virtual else 0), k.file.startswith('include')))

for n, lst in all_classes.items():
    classes[n] = best(lst)

# ---------------------------------------------------------------- enums / typedefs / externs
enum_names = set()
typedefs = {}
globals_ = {}
for r, t in texts.items():
    for m in re.finditer(r'\benum\s+(?:class\s+|struct\s+)?([A-Za-z_]\w*)\s*(?::\s*[\w\s]+)?\{', t):
        enum_names.add(m.group(1))
    for m in re.finditer(r'\btypedef\s+enum\s*(?:\w+)?\s*\{[^}]*\}\s*(\w+)\s*;', t):
        enum_names.add(m.group(1))
    for m in re.finditer(r'\btypedef\s+([^;{}()]+?)\s+\**\s*([A-Za-z_]\w*)\s*;', t):
        typedefs.setdefault(m.group(2), m.group(1).strip())
    for m in re.finditer(r'\busing\s+([A-Za-z_]\w*)\s*=\s*([^;]+);', t):
        typedefs.setdefault(m.group(1), m.group(2).strip())
    for m in re.finditer(r'\bextern\s+(?:class\s+|struct\s+)?([A-Za-z_][\w:<>]*)\s*(\*?)\s*(g[A-Z]\w*)\s*;', t):
        globals_.setdefault(m.group(3), m.group(1))
for r, t in texts.items():
    if r.endswith('.cpp'):
        for m in re.finditer(r'^(?:static\s+)?([A-Z][\w:<>]*)\s*(\*?)\s*(g[A-Z]\w*)\s*(?:=[^;]*)?;', t, re.M):
            globals_.setdefault(m.group(3), m.group(1))

BUILTIN = set('''bool char short int long float double void signed unsigned wchar_t char16_t char32_t
int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t size_t ssize_t intptr_t uintptr_t ptrdiff_t
BOOL BYTE WORD DWORD UINT ULONG LONG SHORT USHORT UCHAR CHAR WCHAR HANDLE HWND HINSTANCE HDC HKEY HRESULT LPARAM WPARAM
LRESULT FLOAT INT DWORD_PTR UINT_PTR LONG_PTR ULONG_PTR __int64 time_t SOCKET HMENU HICON HCURSOR HBITMAP HFONT HGLOBAL
HMODULE COLORREF ATOM POINT RECT SIZE GUID FILETIME SYSTEMTIME LARGE_INTEGER ULARGE_INTEGER MSG HBRUSH HRGN HPEN
in_addr sockaddr_in sockaddr fd_set PlatMutex'''.split())
NONPLAIN_NAMED = set('UWideString UString GUIString std'.split())

def base_name(ty):
    t = re.sub(r'\b(const|volatile|struct|class|enum|typename|unsigned|signed|mutable)\b', ' ', ty)
    t = t.strip()
    return t

def strip_tmpl(t):
    return re.sub(r'<.*>', '', t).strip()

plain_cache = {}

def class_plain(name, stack=()):
    """(plain?, reason)"""
    if name in plain_cache:
        return plain_cache[name]
    if name in stack:
        return (True, '')
    if name in rust_records:
        plain_cache[name] = (True, 'rust record')
        return plain_cache[name]
    k = classes.get(name)
    if k is None:
        return None
    res = (True, '')
    if k.has_virtual:
        res = (False, 'vtable')
    elif k.has_dtor:
        res = (False, 'destructor')
    else:
        for b in k.bases:
            bp = type_plain(b, stack + (name,))
            if bp[0] is False:
                res = (False, 'base ' + b)
                break
        if res[0]:
            for ty, nm, dims, raw in k.fields:
                tp = type_plain(ty, stack + (name,))
                if tp[0] is False:
                    res = (False, f'member {nm}: {ty}')
                    break
    plain_cache[name] = res
    return res

def type_plain(ty, stack=()):
    """(True|False|None(unknown), category)"""
    if ty == 'FNPTR':
        return (True, 'fnptr')
    if ty.startswith('NESTED:'):
        n = ty.split(':', 1)[1]
        return (True, 'nested') if n == 'anon' else type_plain(n, stack)
    t = base_name(ty)
    outer = strip_tmpl(t)
    if '&' in outer:
        return (False, 'reference')
    if '*' in outer:
        return (True, 'pointer')
    t = t.replace(' ', '') if t.startswith('long') else ' '.join(t.split())
    parts = t.split()
    if all(p in BUILTIN for p in parts) or t in BUILTIN or t in ('', 'longlong', 'longdouble'):
        return (True, 'scalar')
    if t.startswith('std::') or t.startswith('::std::'):
        return (False, t)
    tn = strip_tmpl(t)
    last = tn.split('::')[-1]
    if last in NONPLAIN_NAMED or tn in NONPLAIN_NAMED:
        return (False, t)
    if last in enum_names or tn in enum_names:
        return (True, 'enum')
    for cand in (tn, last):
        if cand in typedefs and typedefs[cand] != cand and len(stack) < 20:
            return type_plain(typedefs[cand], stack + (cand,))
    for cand in (tn, last):
        cp = class_plain(cand, stack)
        if cp is not None:
            return (cp[0], ('record' if cand in rust_records else 'pod struct') if cp[0] else f'{t} ({cp[1]})')
    if re.match(r'^[A-Z][A-Z0-9_]+$', last):
        return (True, 'win/macro type')
    return (None, t)

# ---------------------------------------------------------------- hierarchy helpers
def all_bases(name, depth=0):
    k = classes.get(name) or rust_records.get(name)
    if k is None or depth > 15:
        return []
    out = []
    for b in k.bases:
        bn = strip_tmpl(base_name(b)).split('::')[-1] if strip_tmpl(base_name(b)) not in classes else strip_tmpl(base_name(b))
        out.append(bn)
        out += all_bases(bn, depth + 1)
    return out

def has_vtable(name):
    k = classes.get(name)
    if not k:
        return False
    return k.has_virtual or any(classes.get(b) and classes[b].has_virtual for b in all_bases(name))

def field_owner(cls, field):
    """(owner class name, is_rust_record) of `field` in cls's hierarchy"""
    for c in [cls] + all_bases(cls):
        k = classes.get(c) or rust_records.get(c)
        if not k:
            continue
        for ty, nm, dims, raw in k.fields:
            if nm == field:
                return c, c in rust_records, ty
    return None

field_index = defaultdict(set)   # field name -> classes declaring it (C++ and Rust records)
for n, k in list(classes.items()) + list(rust_records.items()):
    for ty, nm, dims, raw in k.fields:
        field_index[nm].add(n)

# record base -> C++ classes deriving from it
record_users = defaultdict(set)
for n, k in classes.items():
    for b in all_bases(n):
        if b in rust_records:
            record_users[b].add(n)

direct_record_users = defaultdict(set)
for n, k in classes.items():
    for b in k.bases:
        bn = strip_tmpl(base_name(b))
        if bn in rust_records:
            direct_record_users[bn].add(n)

def credit_for(owner, cls):
    if owner in rust_records:
        if cls and (cls in direct_record_users.get(owner, ()) or owner in all_bases(cls)):
            # the most-derived is cls; credit the class that directly holds the record
            for c in [cls] + all_bases(cls):
                if c in direct_record_users.get(owner, ()):
                    return c
            return cls
        users = direct_record_users.get(owner, set()) or record_users.get(owner, set())
        if len(users) == 1:
            return next(iter(users))
        # a record embedded as a member: find the class holding a member of that type
        holders = [n for n, k in classes.items() if any(strip_tmpl(base_name(f[0])) == owner for f in k.fields)]
        if len(holders) == 1:
            return holders[0]
    return owner

UNIT_FAMILY = re.compile(r'^(EEUnit|EEComplex|EEUG|RTSUnit|EEGhost|EEDoppel|EEActiveGroup|EEGroup|EESelectedGroup|EEFormation)')
# ---------------------------------------------------------------- lanes
def lane(path):
    p = path
    if p.startswith('include/ee/wonapi') or '/WONAPI/' in p:
        if 'WONGUI' in p or ('include/ee/wonapi' in p and re.search(r'/(GUI|Window|Container|Button|Component|Scroll|List|Combo|Tab|Dialog|Font|Image|Skin|Text|Input|Brow|Html|Mouse|Cursor|Display|Native|Label|Layout|Tree|Splitter|Grid)', p)):
            return 'WON GUI'
        return 'WON lobby/net'
    if p.startswith('include/lle') or 'Low-Level Engine' in p or 'User Interface Thread' in p or 'UI Events' in p or 'Platform/' in p:
        return 'LLE/UI'
    if '/Units/' in p:
        return 'units'
    if re.search(r'/(Player|Tech Tree|Civilization Builder|AI Thread)/', p):
        return 'player/tech'
    if '/Communications/' in p and re.search(r'Won|Net|Client|Server', p):
        return 'game core'
    return 'game core'

# header lane by where its .cpp lives
cpp_dirs = defaultdict(list)
for r in texts:
    if r.startswith('src/') and r.endswith('.cpp'):
        cpp_dirs[Path(r).stem].append(r)

def class_lane(k):
    if k.file.startswith('include/ee/') and UNIT_FAMILY.match(k.name) and 'wonapi' not in k.file:
        return 'units'
    if k.file.startswith('include/'):
        stem = Path(k.file).stem
        # the .cpp of the same stem decides
        if stem in cpp_dirs:
            return lane(cpp_dirs[stem][0])
        # else the cpp defining most of its methods
        cnt = Counter()
        pat = re.compile(r'\b' + re.escape(k.name) + r'::~?\w+\s*\(')
        for r, t in texts.items():
            if r.startswith('src/') and r.endswith('.cpp'):
                c = len(pat.findall(t))
                if c:
                    cnt[r] = c
        if cnt:
            return lane(cnt.most_common(1)[0][0])
        if k.file.startswith('include/ee/wonapi'):
            return lane(k.file)
        if k.file.startswith('include/lle'):
            return 'LLE/UI'
        # unit-ish headers
        if re.match(r'EEU(nit|G)|EEComplex|EEUnit|RTSUnit', stem):
            return 'units'
        return 'game core'
    return lane(k.file)

# ---------------------------------------------------------------- include graph (hot headers)
inc_re = re.compile(r'^\s*#\s*include\s*[<"]([^">]+)[">]', re.M)
raw_includes = {}
for p in files:
    r = rel(p)
    raw = p.read_text(encoding='utf-8', errors='replace')
    raw_includes[r] = inc_re.findall(raw)
def resolve_inc(inc, frm):
    for base in ('include/', Path(frm).parent.as_posix() + '/'):
        cand = (base + inc)
        if cand in raw_includes:
            return cand
    return None
inc_graph = defaultdict(set)
for r, incs in raw_includes.items():
    for i in incs:
        t = resolve_inc(i, r)
        if t:
            inc_graph[r].add(t)
rev = defaultdict(set)
for a, bs in inc_graph.items():
    for b in bs:
        rev[b].add(a)
trans_cache = {}
def includer_tus(h):
    """translation units (.cpp) that include h directly or transitively"""
    if h in trans_cache:
        return trans_cache[h]
    seen = set([h])
    todo = [h]
    while todo:
        x = todo.pop()
        for y in rev.get(x, ()):
            if y not in seen:
                seen.add(y)
                todo.append(y)
    res = len([s for s in seen if s.endswith('.cpp')])
    trans_cache[h] = res
    return res

# ---------------------------------------------------------------- host field cases
SRC_TEXTS = {r: t for r, t in texts.items() if not r.startswith('include/rust')}

def var_types_in(text):
    """[(pos, var, type)] declarations and casting macros"""
    out = []
    for m in re.finditer(r'\b([A-Z][\w:]*)(?:<[^<>;(){}]*>)?\s*(?:const\s*)?[\*&]\s*(?:const\s+)?([A-Za-z_]\w*)\s*(?=[=;,)])', text):
        out.append((m.start(), m.group(2), m.group(1)))
    for m in re.finditer(r'(?:^|[;{(]\s*)(?:static\s+)?([A-Z][\w:]*)\s+([a-z]\w*|[sg][A-Z]\w*)\s*(?=[=;(])', text, re.M):
        out.append((m.start(), m.group(2), m.group(1)))
    out.sort()
    return out

CAST_RES = [
    re.compile(r'\b(?:static_cast|reinterpret_cast|const_cast)\s*<[^<>]*(?:<[^<>]*>[^<>]*)?>'),
    re.compile(r'\b(?:P|P64|UFloatBits|UFloatFromBits|UBitsFloat|I64|U64|F64|EEBool|PtrToU64|EEPtr|ToU64|B)\b'),
    re.compile(r'\(\s*(?:const\s+)?(?:unsigned\s+|signed\s+)?(?:struct\s+|class\s+)?[A-Za-z_][\w:]*(?:<[^()]*>)?\s*\**\s*\)(?=\s*(?:[\w(&*!]|-(?!>)))'),
]
WRAPPERS = re.compile(r'\b(?:EECuObject|EEObj|EECast|Obj|O)\s*<[^<>]*>')
ACCESS = r'(?P<var>\*?[A-Za-z_]\w*(?:\s*\([^()]*\))?|\(\*[A-Za-z_]\w*\))\s*(?:->|\.)\s*(?P<chain>m[A-Za-z0-9_]+(?:\s*\[[^\[\]]*\])?(?:\s*(?:->|\.)\s*m[A-Za-z0-9_]+(?:\s*\[[^\[\]]*\])?)*)'
READ_RE = re.compile(r'^return\s+&?\s*' + ACCESS + r'\s*(?:(?:!=|==)\s*(?:0|true|false|NULL|nullptr)|\?\s*1\s*:\s*0)?\s*;\s*$')
WRITE_RE = re.compile(r'^' + ACCESS + r'\s*(?:=|\+=|-=|\|=|&=)\s*(?P<rhs>[^;]*);\s*(?:return\s+[^;]*;|break\s*;)?\s*$')
SIMPLE_RHS = re.compile(r'^[\w\s\[\]\.\-\+\*/!=<>&|~?:,]*$')

PRECASTS = [
    re.compile(r'\(\s*\(\s*(?:const\s+)?([A-Z]\w*)\s*\*\s*\)\s*\(?\s*(?:uintptr_t\s*\)\s*)?\(?\s*[\w\[\]]+\s*\)?\s*\)\s*(?=->)'),
    re.compile(r'\b(?:static_cast|reinterpret_cast)\s*<\s*(?:const\s+)?([A-Z]\w*)\s*\*\s*>\s*\((?:[^()]|\([^()]*\))*\)\s*(?=->)'),
    re.compile(r'\b(?:EECuObject|EEDmObject|SeupxAs|EEObj)\s*<\s*([A-Z]\w*)\s*>\s*\((?:[^()]|\([^()]*\))*\)\s*(?=->)'),
]
def precast(s):
    for r in PRECASTS:
        s = r.sub(lambda m: '__T_' + m.group(1), s)
    return s

def decast(s):
    s = precast(s)
    prev = None
    while prev != s:
        prev = s
        for r in CAST_RES:
            s = r.sub('', s)
        s = WRAPPERS.sub('', s)
        # parenthesised single access / identifier
        s = re.sub(r'(?<![\w>\]])\(\s*([&*]?[\w\s\.\->\[\]]*)\s*\)', r'\1', s)
    return ' '.join(s.split())

def resolve_var(var, pos, decls, file_text):
    if var.startswith('__T_'):
        return var[4:]
    fm = re.match(r'^\*?([A-Za-z_]\w*)\s*\(', var)
    if fm:
        fn_ = fm.group(1)
        raw_ = file_raw.get(cur_file, '')
        mm = re.search(r'([A-Z]\w*)\s*\*\s*' + re.escape(fn_) + r'\s*\(', raw_) or re.search(r'#\s*define\s+' + re.escape(fn_) + r'\s*\([^)]*\)[^\n]*?(?:<\s*|\(\s*\(?\s*)([A-Z]\w*)\s*\*', raw_)
        if mm:
            return mm.group(1)
        return func_ret.get(fn_)
    var = var.strip('*() ')
    if var == 'this':
        # nearest Class::Method( before pos
        ms = list(re.finditer(r'\b([A-Z]\w*)::~?\w+\s*\(', file_text[:pos]))
        return ms[-1].group(1) if ms else None
    best_t = None
    for p, v, t in decls:
        if p > pos:
            break
        if v == var:
            best_t = t
    if best_t:
        return best_t.split('::')[-1] if best_t not in classes else best_t
    # macro: #define VAR ((Type*)p) or static_cast<Type*>
    mm = re.search(r'#\s*define\s+' + re.escape(var) + r'\b[^\n]*?(?:<\s*|\(\s*\(?\s*)([A-Z]\w*)\s*\*', file_raw.get(cur_file, ''))
    if mm:
        return mm.group(1)
    if var in globals_:
        return strip_tmpl(globals_[var]).split('::')[-1]
    return func_ret.get(var)

def resolve_chain(cls, chain):
    """walk the chain of members: returns (owner class of the last member, in record, list of members)"""
    members = re.findall(r'm[A-Za-z0-9_]+', chain)
    owner = None
    cur = cls
    for i, m in enumerate(members):
        fo = field_owner(cur, m) if cur else None
        if fo is None:
            # by name
            cands = field_index.get(m, set())
            if len(cands) == 1:
                c = next(iter(cands))
                fo = (c, c in rust_records, None)
                for ty, nm, dims, raw in (classes.get(c) or rust_records.get(c)).fields:
                    if nm == m:
                        fo = (c, c in rust_records, ty)
            else:
                return (cur if i == 0 else owner[0]), None, members, cands
        owner = fo
        ty = fo[2] or ''
        cur = strip_tmpl(base_name(ty).replace('*', '').strip()).split('::')[-1] if ty else None
        ctx = cls if i == 0 else None
    return owner[0], owner[1], members, None

def member_plain(owner, members, inrec):
    if inrec:
        return True
    if not owner or not members:
        return False
    k = classes.get(owner) or rust_records.get(owner)
    if not k:
        return False
    for ty, nm, dims, raw in k.fields:
        if nm == members[-1]:
            return type_plain(ty)[0] is True
    return False

file_raw = {}
cur_file = None
func_ret = {}
for r_ in SRC_TEXTS:
    raw_ = (REPO / r_).read_text(encoding='utf-8', errors='replace') if not r_.startswith('include/rust') else ''
    for m_ in re.finditer(r'\b([A-Z]\w*)\s*\*\s*([A-Za-z_]\w*)\s*\([^;{)]*\)\s*(?:const\s*)?\{', raw_):
        func_ret.setdefault(m_.group(2), m_.group(1))
    for m_ in re.finditer(r'#\s*define\s+(\w+)\s*\([^)]*\)[^\n]*?(?:<\s*|\(\s*\(?\s*)(?:const\s+)?([A-Z]\w*)\s*\*', raw_):
        func_ret.setdefault(m_.group(1), m_.group(2))
    for m_ in re.finditer(r'#\s*define\s+(\w+)\s+\(\s*\(?\s*(?:const\s+)?([A-Z]\w*)\s*\*\s*\)', raw_):
        func_ret.setdefault(m_.group(1), m_.group(2))
host_cases = []      # dict rows
switch_funcs = Counter()
case_total = Counter()
CASE_RE = re.compile(r'\bcase\s+([^:;]+?(?:::[^:;]+?)*)\s*:(?!:)')
for r, t in SRC_TEXTS.items():
    if not (r.endswith('.cpp') or r.endswith('.h') or r.endswith('.inl')):
        continue
    if 'case ' not in t:
        continue
    cur_file = r
    file_raw[r] = (REPO / r).read_text(encoding='utf-8', errors='replace')
    decls = var_types_in(t)
    cases = list(CASE_RE.finditer(t))
    for i, m in enumerate(cases):
        end = cases[i + 1].start() if i + 1 < len(cases) else min(len(t), m.end() + 600)
        body = t[m.end():end]
        # cut at default: or a closing brace of the switch
        body = re.split(r'\bdefault\s*:|\}', body)[0]
        b = ' '.join(body.split())
        if not b:
            continue  # fall-through label
        # enclosing function name
        fn = None
        fm = list(re.finditer(r'^[^\s#][^\n;]*?\b([A-Za-z_][\w:]*)\s*\([^;{}]*\)\s*(?:const\s*)?\{', t[:m.start()], re.M))
        if fm:
            fn = fm[-1].group(1)
        case_total[(r, fn)] += 1
        d = decast(b)
        kind = None
        mm = READ_RE.match(d)
        if mm:
            kind = 'read'
        else:
            mm = WRITE_RE.match(d)
            if mm and SIMPLE_RHS.match(mm.group('rhs')) and not re.search(r'(new|delete)', mm.group('rhs')) and '->' not in mm.group('rhs').replace('->m', '') :
                kind = 'write'
            elif mm:
                mm = None
        if not kind:
            continue
        var = mm.group('var')
        cls = resolve_var(var, m.start(), decls, t)
        owner, inrec, members, amb = resolve_chain(cls, mm.group('chain'))
        # the C++ class to credit: the var's class if the owner is a Rust record it derives from
        credit = credit_for(owner, cls)
        host_cases.append(dict(plain_field=member_plain(owner, members, inrec), file=r, func=fn, label=m.group(1).strip(), kind=kind, var=var, var_class=cls,
                               owner=owner, credit=credit, in_record=bool(inrec), chain=' '.join(members),
                               depth=len(members), text=b[:160]))

# ---------------------------------------------------------------- field-only extern "C" / bridge functions
bridges = []
EXT_RE = re.compile(r'extern\s+"\s*"\s+([^;{}()]*?)\b([A-Za-z_]\w*)\s*\(([^(){}]*)\)\s*\{', re.S)
for r, t in SRC_TEXTS.items():
    if 'extern' not in t:
        continue
    for m in EXT_RE.finditer(t):
        from cparse import match_brace
        e = match_brace(t, m.end() - 1)
        body = ' '.join(t[m.end():e - 1].split())
        # params: Type* name
        params = re.findall(r'([A-Z]\w*)\s*(?:const\s*)?\*\s*(\w+)', m.group(3))
        pmap = {n: ty for ty, n in params}
        # one local cast line allowed: "T* x = static_cast<T*>(p); return x->m;"
        stmts = [s.strip() for s in body.split(';') if s.strip()]
        local = {}
        rest = []
        for s in stmts:
            lm = re.match(r'^(?:const\s+)?([A-Z]\w*)\s*\*\s*(\w+)\s*=\s*(.*)$', s)
            if lm and len(rest) == 0:
                local[lm.group(2)] = lm.group(1)
                continue
            rest.append(s + ';')
        if len(rest) == 0 or len(rest) > 2:
            continue
        b = ' '.join(rest)
        d = decast(b)
        # inline "(static_cast<T*>(p))->m" → var p
        kind = None
        mm = READ_RE.match(d)
        if mm:
            kind = 'read'
        else:
            mm = WRITE_RE.match(d)
            if mm and SIMPLE_RHS.match(mm.group('rhs')) and not re.search(r'(new|delete)', mm.group('rhs')):
                kind = 'write'
            else:
                mm = None
        if not kind:
            # if/null guarded read: "if (!p) return 0; return p->mX;"
            g = re.match(r'^if \(\s*!?\s*\w+\s*(?:==\s*(?:NULL|nullptr|0))?\s*\) return [^;]*; (return .*)$', d)
            if g:
                mm = READ_RE.match(g.group(1))
                kind = 'read' if mm else None
        if not kind:
            continue
        var = mm.group('var').strip('*() ')
        cls = local.get(var) or pmap.get(var)
        if cls is None and var.startswith('__T_'):
            cls = var[4:]
        if cls is None:
            cls = func_ret.get(var.split('(')[0].strip('* '))
        if cls is None:
            castm = re.search(r'(?:static_cast|reinterpret_cast)\s*<\s*(?:const\s+)?([A-Z]\w*)\s*\*', b)
            cls = castm.group(1) if castm else globals_.get(var)
            cls = strip_tmpl(cls).split('::')[-1] if cls else None
        owner, inrec, members, amb = resolve_chain(cls, mm.group('chain'))
        credit = credit_for(owner, cls)
        bridges.append(dict(plain_field=member_plain(owner, members, inrec), file=r, name=m.group(2), kind=kind, var_class=cls, owner=owner, credit=credit,
                            in_record=bool(inrec), chain=' '.join(members), text=b[:160]))

# ---------------------------------------------------------------- layout registry + offset ops
layout_entries = []   # (layout field, class, member or record)
lay = texts['src/Empire Earth/Units/EEWorldLayout.cpp']
for m in re.finditer(r'theLayout\.(\w+)\s*=\s*([^;]+);', lay):
    name, rhs = m.group(1), m.group(2)
    bo = re.search(r'BaseOffset<\s*(\w+)\s*,\s*(\w+)\s*>', rhs)
    of = re.search(r'offsetof\(\s*(\w+)\s*,\s*(m\w+)', rhs)
    if bo and not of:
        layout_entries.append((name, bo.group(1), 'record ' + bo.group(2)))
    elif of:
        layout_entries.append((name, of.group(1), of.group(2)))
    elif 'gWorld' in rhs or 'gUnitClassTable' in rhs or 'gPhysics' in rhs or 'EETechHost' in rhs:
        layout_entries.append((name, 'GLOBAL', rhs.strip()))
    elif name in ('size',):
        continue
    else:
        layout_entries.append((name, '?', rhs.strip()))
# Rust-derived members (derive_record_members: fill(&mut l.X, l.base, offset_of!(Rec, m)))
lrs = (REPO / 'rust/crates/ee_sim/src/world/layout.rs').read_text(encoding='utf-8')
base_to_class = {e[0]: e[1] for e in layout_entries if e[2].startswith('record')}
for m in re.finditer(r'fill\(&mut l\.(\w+),\s*l\.(\w+),\s*offset_of!\((\w+),\s*(\w+)\)', lrs):
    layout_entries.append((m.group(1), base_to_class.get(m.group(2), '?'), m.group(4) + ' (rust-derived)'))
for m in re.finditer(r'l\.(\w+)\s*=\s*\n?\s*l\.(\w+)\s*\+', lrs):
    if m.group(1) not in [e[0] for e in layout_entries]:
        layout_entries.append((m.group(1), base_to_class.get(m.group(2), '?'), '(rust-derived)'))
layout_struct_fields = re.findall(r'^\s*pub (\w+): u64,', lrs, re.M)
known = {e[0] for e in layout_entries}
for f in layout_struct_fields:
    if f not in known and f != 'size':
        layout_entries.append((f, '?', '(struct only)'))

# map layout field prefixes to classes for '?' ones
PREFIX = {'unit_': 'EEUnit', 'complex_': 'EEComplexUnit', 'player_': 'EEPlayer', 'world_': 'EEWorld', 'map_': 'EEMap',
          'tile_': 'EETile', 'class_': 'EEUnitClass', 'stats_': 'EEUnitClassUpgrade', 'goal_': 'EEUnitGoal',
          'build_entry_': 'EEComplexUnit', 'cp_': 'EEComputerPlayer', 'contact_': 'EEComplexUnit', 'herd_': 'EEHerd',
          'node_': 'EETechTreeNode', 'placement_': 'EECPPlacement', 'active_group_': 'EEActiveGroup', 'town_': 'EETown'}
fixed = []
for name, c, what in layout_entries:
    if c == '?':
        for p, cc in PREFIX.items():
            if name.startswith(p):
                c = cc
                break
    if c == 'RTSUnit':
        c = 'EEUnit' if 'EEUnit' in classes and 'RTSUnit' not in classes else c
    fixed.append((name, c, what))
layout_entries = fixed

# Rust uses of each layout field
rust_files = [p for p in (REPO / 'rust/crates').rglob('*.rs') if 'target' not in p.parts]
rust_text = {rel(p): p.read_text(encoding='utf-8', errors='replace') for p in rust_files}
layout_uses = Counter()
layout_use_files = defaultdict(set)
names = [e[0] for e in layout_entries]
name_re = re.compile(r'\.(' + '|'.join(sorted(set(names), key=len, reverse=True)) + r')\b')
for r, t in rust_text.items():
    if r.endswith('world/layout.rs'):
        continue
    for m in name_re.finditer(t):
        layout_uses[m.group(1)] += 1
        layout_use_files[m.group(1)].add(r)

# other offset-returning host ops / registrations (offsetof outside static_assert)
offset_ops = []
for r, t in SRC_TEXTS.items():
    if r.endswith('EEWorldLayout.cpp'):
        continue
    for line in t.split('\n'):
        if 'offsetof' in line and 'static_assert' not in line:
            for m in re.finditer(r'offsetof\(\s*([\w:]+)\s*,\s*(m?\w+)', line):
                offset_ops.append((r, m.group(1), m.group(2)))

# unsafe in Rust: totals, files touching the layout / world views
unsafe_total = sum(len(re.findall(r'\bunsafe\b', t)) for t in rust_text.values())
layout_files = {r for r, t in rust_text.items() if re.search(r'layout::|layout\(\)|world_field!|UnitView|PlayerView|Record<', t)}
unsafe_layout = sum(len(re.findall(r'\bunsafe\b', rust_text[r])) for r in layout_files)
world_field_uses = sum(len(re.findall(r'world_field!\(', t)) for t in rust_text.values())
# raw offset reads: member::<, pointer(at/obj, layout ...), .add(layout
raw_offset_reads = 0
raw_offset_files = Counter()
for r, t in rust_text.items():
    n = len(re.findall(r'\b(?:member::<|pointer\(|read_at|field_at|offset_ptr|at_offset)\b', t)) + len(re.findall(r'layout\(\)\.\w+', t)) + len(re.findall(r'\bl\.(?:' + '|'.join(set(names)) + r')\b', t))
    if n:
        raw_offset_files[r] = n
        raw_offset_reads += n

# ---------------------------------------------------------------- per-class rows
host_by = defaultdict(lambda: Counter())
for h in host_cases:
    c = h['credit'] or h['var_class'] or '?'
    host_by[c][h['kind']] += 1
    if h['plain_field']:
        host_by[c]['plain'] += 1
    if h['in_record']:
        host_by[c]['in_record'] += 1
bridge_by = defaultdict(Counter)
for b in bridges:
    c = b['credit'] or b['var_class'] or '?'
    bridge_by[c][b['kind']] += 1
    if b['plain_field']:
        bridge_by[c]['plain'] += 1
    if b['in_record']:
        bridge_by[c]['in_record'] += 1
layout_by = Counter()
layout_uses_by = Counter()
for name, c, what in layout_entries:
    layout_by[c] += 1
    layout_uses_by[c] += layout_uses[name]
offset_by = Counter(c.split('::')[-1] for _, c, _ in offset_ops)

def in_report(k):
    return k.file.startswith(('include/ee', 'include/lle', 'src/'))

_fl = {}
def file_lines(r):
    if r not in _fl:
        _fl[r] = (REPO / r).read_text(encoding='utf-8', errors='replace').split(chr(10))
    return _fl[r]
SIZE_RE = re.compile(r'\+0x([0-9a-fA-F]+)')
rows = []
for n, k in classes.items():
    if not in_report(k):
        continue
    plain, nonplain, unknown, pods = [], [], [], []
    for ty, nm, dims, raw in k.fields:
        tp = type_plain(ty)
        if tp[0] is True:
            plain.append(nm)
            if tp[1] == 'pod struct':
                pods.append(f'{nm}:{ty}{dims}')
        elif tp[0] is False:
            nonplain.append((nm, tp[1]))
        else:
            unknown.append((nm, tp[1]))
    rec_bases = [b for b in all_bases(n) if b in rust_records]
    rec_fields = sum(len(rust_records[b].fields) for b in set(rec_bases))
    rawlines = file_lines(k.file)[k.line - 1:k.line - 1 + k.body.count(chr(10)) + 1]
    offs = [int(x, 16) for x in SIZE_RE.findall(chr(10).join(rawlines))]
    approx = max(offs) if offs else None
    hc = host_by.get(n, Counter())
    bc = bridge_by.get(n, Counter())
    hdr = k.file if k.file.endswith('.h') else None
    rows.append(dict(
        cls=n, file=k.file, line=k.line, lane=class_lane(k), kind=k.kind, template=k.template,
        bases=' '.join(k.bases), vtable=has_vtable(n), own_virtual=k.has_virtual,
        fields=len(k.fields), plain=len(plain), nonplain=len(nonplain), unknown=len(unknown),
        pod_class_fields='; '.join(pods),
        nonplain_types='; '.join(f'{a}:{b}' for a, b in nonplain), unknown_types='; '.join(f'{a}:{b}' for a, b in unknown),
        record_bases=' '.join(sorted(set(rec_bases))), record_fields=rec_fields,
        approx_size_hex=hex(approx) if approx else '',
        host_read=hc['read'], host_write=hc['write'], host_in_record=hc['in_record'], host_plain=hc['plain'],
        layout_entries=layout_by.get(n, 0), layout_rust_uses=layout_uses_by.get(n, 0), offset_ops=offset_by.get(n, 0),
        bridge_read=bc['read'], bridge_write=bc['write'], bridge_in_record=bc['in_record'], bridge_plain=bc['plain'],
        includers=includer_tus(hdr) if hdr else 0,
    ))

for r in rows:
    host = r['host_read'] + r['host_write']
    br = r['bridge_read'] + r['bridge_write']
    lay_ = r['layout_entries'] + r['offset_ops']
    tot = max(1, r['fields'])
    plain_frac = (r['plain'] + 0.5 * r['unknown']) / tot if r['fields'] else (1.0 if r['record_fields'] else 0.0)
    r['plain_frac'] = round(plain_frac, 2)
    r['payoff_raw'] = r['host_plain'] + 0.3 * (host - r['host_plain']) + lay_ + r['bridge_plain'] + 0.3 * (br - r['bridge_plain']) + 0.2 * r['layout_rust_uses']
    r['payoff'] = round(r['payoff_raw'] * (0.5 + 0.5 * plain_frac), 1)

rows.sort(key=lambda r: -r['payoff'])
with open(OUT / 'census.csv', 'w', newline='', encoding='utf-8') as f:
    w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
    w.writeheader()
    for r in rows:
        w.writerow(r)

json.dump(dict(host_cases=host_cases, bridges=bridges, layout_entries=layout_entries, offset_ops=offset_ops,
               layout_uses=layout_uses, case_total={f'{a}|{b}': v for (a, b), v in case_total.items()},
               unsafe_total=unsafe_total, unsafe_layout=unsafe_layout, layout_files=sorted(layout_files),
               world_field_uses=world_field_uses, raw_offset_reads=raw_offset_reads,
               raw_offset_files=raw_offset_files.most_common(40),
               rust_records=sorted(rust_records), record_users={k: sorted(v) for k, v in record_users.items()}),
          open(OUT / 'census.json', 'w'), indent=1, default=list)
print('classes', len(rows), 'host field cases', len(host_cases), 'bridges', len(bridges), 'layout', len(layout_entries),
      'offset ops', len(offset_ops), 'cases total', sum(case_total.values()))
print('unsafe total', unsafe_total, 'in layout/view files', unsafe_layout, 'world_field!', world_field_uses, 'raw offset reads', raw_offset_reads)
for r in rows[:40]:
    print(f"{r['payoff']:6} {r['cls']:28} {r['lane']:12} f={r['fields']} p={r['plain']} np={r['nonplain']} u={r['unknown']} rec={r['record_fields']} host={r['host_read']}+{r['host_write']}(pl {r['host_plain']}, rec {r['host_in_record']}) lay={r['layout_entries']}/{r['layout_rust_uses']} off={r['offset_ops']} br={r['bridge_read']}+{r['bridge_write']} inc={r['includers']}")
