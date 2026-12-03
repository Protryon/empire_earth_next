"""Resolve every diff3 conflict block in rust/cbindgen.toml: for each `key = [..]` list line, ours + (theirs - base - ours);
other lines: ours, plus theirs' new lines whose key ours doesn't set. Then check the file parses (tomllib). usage: cbunion2.py FILE"""
import re, sys, tomllib
p = sys.argv[1]; t = open(p, newline='').read()
nl = '\r\n' if '\r\n' in t else '\n'
L = t.split(nl); out = []; i = 0; n = 0
def lists(block):
    d = {}
    for l in block:
        m = re.match(r'(\w+) = \[', l)
        if m: d[m.group(1)] = re.findall(r'"([^"]+)"', l)
    return d
while i < len(L):
    if not L[i].startswith('<<<<<<< '):
        out.append(L[i]); i += 1; continue
    b = next(k for k in range(i, len(L)) if L[k].startswith('||||||| '))
    m = next(k for k in range(b, len(L)) if L[k] == '=======')
    e = next(k for k in range(m, len(L)) if L[k].startswith('>>>>>>> '))
    ours, base, theirs = L[i+1:b], L[b+1:m], L[m+1:e]
    lb, lt = lists(base), lists(theirs)
    for l in ours:
        mm = re.match(r'(\w+) = \[', l)
        if mm:
            k = mm.group(1); o = re.findall(r'"([^"]+)"', l)
            add = [x for x in lt.get(k, []) if x not in set(lb.get(k, [])) and x not in set(o)]
            l = k + ' = [' + ', '.join('"%s"' % x for x in dict.fromkeys(o + add)) + ']'
        out.append(l)
    # theirs' new non-list lines (e.g. [export.rename] `A = "B"` entries): keep the ones base and ours lack,
    # unless ours already sets the same key
    okeys = {re.match(r'\s*("?[\w.]+"?)\s*=', l).group(1) for l in ours if re.match(r'\s*("?[\w.]+"?)\s*=', l)}
    for l in theirs:
        if re.match(r'(\w+) = \[', l) or l in base or l in ours or not l.strip():
            continue
        km = re.match(r'\s*("?[\w.]+"?)\s*=', l)
        if km and km.group(1) in okeys:
            continue
        out.append(l)
    n += 1; i = e + 1
open(p, 'w', newline='').write(nl.join(out))
tomllib.loads(nl.join(out))
print('resolved', n, 'blocks; toml ok')
