"""usage: python -I tools/port/vtable_census.py OUT.json   (run from the checkout root)

Census of C++ classes with vtables in the tracked game sources (src/, include/ee, include/lle).

For each polymorphic class: file, area, bases, virtuals declared, subclasses, overrides,
how many tracked .cpp/.h files name it, and whether Rust headers / host cases mention it.
"""
import re, subprocess, sys, collections, json, os

def git(*a): return subprocess.run(['git', *a], capture_output=True, text=True, check=True).stdout
files = [f for f in git('ls-files').splitlines()
         if f.endswith(('.h', '.cpp', '.inl', '.hpp')) and (f.startswith('src/') or f.startswith('include/ee') or f.startswith('include/lle'))]
text = {}
for f in files:
    try: text[f] = open(f, encoding='utf-8', errors='replace').read()
    except OSError: pass

def strip(s):
    s = re.sub(r'/\*.*?\*/', ' ', s, flags=re.S)
    s = re.sub(r'//[^\n]*', '', s)
    s = re.sub(r'"(?:\\.|[^"\\\n])*"', '""', s)
    return s

head = re.compile(r'\b(class|struct)\s+(?:__declspec\([^)]*\)\s*|[A-Z][A-Z0-9_]*_API\s+)?([A-Za-z_]\w*)\s*(?:final\s*)?(:\s*[^{;]*)?\{')
classes = {}
for f, raw in text.items():
    s = strip(raw)
    for m in head.finditer(s):
        name = m.group(2)
        bases = []
        if m.group(3):
            for b in m.group(3)[1:].split(','):
                b = re.sub(r'\b(public|protected|private|virtual)\b', '', b).strip()
                b = re.sub(r'<.*', '', b).strip().split('::')[-1]
                if b: bases.append(b)
        # body by brace matching
        i = m.end(); depth = 1
        while i < len(s) and depth:
            c = s[i]
            if c == '{': depth += 1
            elif c == '}': depth -= 1
            i += 1
        body = s[m.end():i - 1]
        # only top-level of body (drop nested braces content)
        flat = []; d = 0
        for c in body:
            if c == '{': d += 1; continue
            if c == '}': d -= 1; continue
            if d == 0: flat.append(c)
        flat = ''.join(flat)
        virt = len(re.findall(r'\bvirtual\b', flat))
        vnames = set(re.findall(r'\bvirtual\b[^;(]*?([~A-Za-z_]\w*)\s*\(', flat))
        onames = set(re.findall(r'([~A-Za-z_]\w*)\s*\([^;{]*\)\s*(?:const\s*)?override\b', flat))
        pure = len(re.findall(r'\bvirtual\b[^;]*=\s*0\s*;', flat))
        over = len(re.findall(r'\)\s*(?:const\s*)?override\b', flat))
        lines = body.count('\n')
        key = name
        if key in classes and classes[key]['lines'] >= lines: continue
        classes[key] = dict(name=name, file=f, bases=bases, virt=virt, pure=pure, over=over, lines=lines, vnames=sorted(vnames), onames=sorted(onames))

# polymorphic closure: has virtual/override, or derives from polymorphic
poly = {n for n, c in classes.items() if c['virt'] or c['over']}
changed = True
while changed:
    changed = False
    for n, c in classes.items():
        if n not in poly and any(b in poly for b in c['bases']):
            poly.add(n); changed = True
kids = collections.defaultdict(list)
for n, c in classes.items():
    for b in c['bases']: kids[b].append(n)

def root(n, seen=()):
    c = classes.get(n)
    if not c: return n
    pb = [b for b in c['bases'] if b in poly and b not in seen]
    return root(pb[0], seen + (n,)) if pb else n

def descendants(n):
    out = []; st = [n]
    while st:
        x = st.pop()
        for k in kids.get(x, []):
            if k not in out: out.append(k); st.append(k)
    return out

rust_txt = ''
for f in git('ls-files', 'include/rust').splitlines():
    try: rust_txt += open(f, encoding='utf-8', errors='replace').read()
    except OSError: pass
allcpp = {f: strip(t) for f, t in text.items()}

def area(f):
    p = f.split('/')
    if p[0] == 'src': return '/'.join(p[1:3])
    return '/'.join(p[:2])

rows = []
for n in sorted(poly):
    c = classes[n]
    pat = re.compile(r'\b' + re.escape(n) + r'\b')
    users = [f for f, t in allcpp.items() if pat.search(t)]
    rows.append(dict(c, area=area(c['file']), root=root(n), users=len(users), kids=len(descendants(n)),
                     rust_named=bool(pat.search(rust_txt))))
json.dump(rows, open(sys.argv[1], 'w'), indent=1)

# summary by hierarchy root
by_root = collections.defaultdict(list)
for r in rows: by_root[r['root']].append(r)
print(f'tracked C++ files scanned: {len(text)}; classes: {len(classes)}; polymorphic: {len(poly)}; hierarchies: {len(by_root)}')
print()
print(f"{'hierarchy root':38} {'area':38} {'cls':>4} {'virt':>5} {'lines':>6} {'users':>5}")
tot = []
for rt, rs in by_root.items():
    v = sum(r['virt'] + r['over'] for r in rs); l = sum(r['lines'] for r in rs)
    u = max(r['users'] for r in rs)
    a = classes[rt]['file'] if rt in classes else '?'
    tot.append((l, rt, area(a) if rt in classes else '?', len(rs), v, u))
for l, rt, a, k, v, u in sorted(tot, reverse=True):
    print(f'{rt:38} {a:38} {k:4} {v:5} {l:6} {u:5}')
print()
by_area = collections.defaultdict(lambda: [0, 0, 0])
for r in rows:
    x = by_area[r['area']]; x[0] += 1; x[1] += r['virt'] + r['over']; x[2] += r['lines']
print(f"{'area':45} {'classes':>7} {'virtuals':>8} {'decl lines':>10}")
for a, (k, v, l) in sorted(by_area.items(), key=lambda t: -t[1][2]):
    print(f'{a:45} {k:7} {v:8} {l:10}')

# ---- dispatch: per hierarchy, which virtual names are really overridden (declared in 2+ classes)
srcs = [f for f in files if f.endswith('.cpp')]
stem2area = {}
for f in srcs:
    stem2area.setdefault(os.path.splitext(os.path.basename(f))[0], area(f))
def harea(f):
    if f.startswith('src/'): return area(f)
    st = os.path.splitext(os.path.basename(f))[0]
    if st in stem2area: return stem2area[st]
    if '/wonapi/' in f: return 'WONAPI (header)'
    return f.split('/')[1] + ' (header only)'
print()
print('---- per hierarchy: real dispatch (a virtual name declared in 2+ classes of the hierarchy, dtor excluded)')
out = []
for rt, rs in by_root.items():
    cnt = collections.Counter()
    for r in rs:
        for n in set(r['vnames']) | set(r['onames']):
            if not n.startswith('~'): cnt[n] += 1
    allv = {n for r in rs for n in r['vnames'] if not n.startswith('~')}
    disp = sorted(n for n, k in cnt.items() if k >= 2)
    dtor_only = not allv
    a = harea(classes[rt]['file']) if rt in classes else '?'
    out.append((len(disp), len(allv), rt, a, len(rs), disp, dtor_only))
kinds = collections.Counter()
for d, v, rt, a, k, disp, dto in sorted(out, key=lambda t: (-t[0], -t[1])):
    kind = 'dtor-only' if dto else ('dispatched' if d else 'virtual, never overridden')
    kinds[kind] += 1
    if d or v >= 3:
        print(f'{rt:34} {a:40} classes {k:3}  virtuals {v:3}  overridden {d:3}  e.g. {", ".join(disp[:6])}')
print()
print('hierarchies by kind:', dict(kinds))
ar = collections.defaultdict(lambda: collections.Counter())
for d, v, rt, a, k, disp, dto in out:
    kind = 'dtor-only' if dto else ('dispatched' if d else 'virt-unused')
    ar[a][kind] += 1; ar[a]['classes'] += k
print()
for a, c in sorted(ar.items(), key=lambda t: -t[1]['classes']):
    print(f'{a:45} classes {c["classes"]:4}  dispatched {c["dispatched"]:3}  virt-unused {c["virt-unused"]:3}  dtor-only {c["dtor-only"]:3}')
