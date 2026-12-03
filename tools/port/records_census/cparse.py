"""A rough C++ class/struct parser for the census: comments and strings stripped, braces matched."""
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]  # the checkout (tools/port/records_census/..)


def strip(text):
    """comments and string/char literals blanked, line structure kept"""
    out = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if c == '/' and i + 1 < n and text[i + 1] == '/':
            j = text.find('\n', i)
            j = n if j < 0 else j
            out.append(' ' * (j - i))
            i = j
        elif c == '/' and i + 1 < n and text[i + 1] == '*':
            j = text.find('*/', i + 2)
            j = n if j < 0 else j + 2
            out.append(re.sub(r'[^\n]', ' ', text[i:j]))
            i = j
        elif c == '"' or c == "'":
            # raw strings R"( ... )"
            if c == '"' and i > 0 and text[i - 1] == 'R' and i + 1 < n and text[i + 1] == '(':
                j = text.find(')"', i)
                j = n if j < 0 else j + 2
                out.append('"' + re.sub(r'[^\n]', ' ', text[i + 1:j - 1]) + '"')
                i = j
                continue
            j = i + 1
            while j < n and text[j] != c and text[j] != '\n':
                if text[j] == '\\':
                    j += 1
                j += 1
            out.append(c + ' ' * (j - i - 1) + (c if j < n else ''))
            i = j + 1
        else:
            out.append(c)
            i += 1
    return ''.join(out)


def strip_pp(text):
    """preprocessor lines blanked (continuations too)"""
    lines = text.split('\n')
    out = []
    cont = False
    for ln in lines:
        s = ln.lstrip()
        if cont or s.startswith('#'):
            cont = ln.rstrip().endswith('\\')
            out.append('')
        else:
            out.append(ln)
    return '\n'.join(out)


def match_brace(text, i):
    """i at '{'; returns index after the matching '}'"""
    depth = 0
    n = len(text)
    while i < n:
        c = text[i]
        if c == '{':
            depth += 1
        elif c == '}':
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return n


CLASS_RE = re.compile(r'\b(class|struct|union)\s+(?:alignas\s*\([^)]*\)\s*)?(?:__declspec\s*\([^)]*\)\s*)?([A-Za-z_]\w*)\s*(?:final\s*)?(:[^;{()]*)?\{')
TEMPLATE_BEFORE = re.compile(r'template\s*<[^;{}]*>\s*$')


class Klass:
    def __init__(self, name, kind, bases, body, file, line, template):
        self.name = name
        self.kind = kind
        self.bases = bases
        self.body = body
        self.file = file
        self.line = line
        self.template = template
        self.fields = []        # (type, name, arraydims, raw)
        self.has_virtual = False
        self.has_dtor = False
        self.has_ctor = False
        self.empty_dtor = False
        self.nested = []


def parse_bases(s):
    if not s:
        return []
    s = s.strip()[1:]
    out = []
    depth = 0
    cur = ''
    for c in s:
        if c == '<':
            depth += 1
        elif c == '>':
            depth -= 1
        if c == ',' and depth == 0:
            out.append(cur)
            cur = ''
        else:
            cur += c
    out.append(cur)
    res = []
    for b in out:
        b = re.sub(r'\b(public|private|protected|virtual)\b', '', b).strip()
        if b:
            res.append(b)
    return res


def body_statements(body):
    """depth-0 statements of a class body, nested {...} removed (function bodies, nested types kept as markers)"""
    stmts = []
    cur = []
    i = 0
    n = len(body)
    while i < n:
        c = body[i]
        if c == '{':
            j = match_brace(body, i)
            inner = body[i:j]
            head = ''.join(cur)
            # nested type or initializer: keep a marker
            if re.search(r'\b(class|struct|union|enum)\b[^;()]*$', head) and '(' not in head.split('enum')[-1]:
                cur.append('{NESTED}')
            elif re.search(r'=\s*$', head) or re.search(r'[A-Za-z_]\w*(\[[^\]]*\])*\s*$', head) and '(' not in head:
                cur.append('{INIT}')  # brace initializer of a member
            else:
                # function body: statement ends here
                cur.append('{EMPTY}' if not inner[1:-1].strip() else '{BODY}')
                stmts.append(''.join(cur))
                cur = []
            i = j
            continue
        if c == ';':
            stmts.append(''.join(cur))
            cur = []
        else:
            cur.append(c)
        i += 1
    if ''.join(cur).strip():
        stmts.append(''.join(cur))
    return stmts


ACCESS_RE = re.compile(r'^\s*(?:(?:public|private|protected)\s*:\s*)+')


def parse_members(k):
    for st in body_statements(k.body):
        s = ' '.join(st.split())
        s = ACCESS_RE.sub('', s).strip()
        # access specifiers can also appear mid-statement after newline merges
        s = re.sub(r'\b(public|private|protected)\s*:(?!:)', '', s).strip()
        if not s:
            continue
        if re.search(r'\bvirtual\b', s):
            k.has_virtual = True
        if re.search(r'~\s*' + re.escape(k.name.split('::')[-1]) + r'\s*\(', s):
            if '{EMPTY}' in s and 'virtual' not in s:
                k.empty_dtor = True
            else:
                k.has_dtor = True
            continue
        if re.match(r'^(explicit\s+|inline\s+|constexpr\s+)*' + re.escape(k.name.split('::')[-1]) + r'\s*\(', s):
            k.has_ctor = True
            continue
        if '{NESTED}' in s:
            # "struct X {...} mField;" is a field of an anonymous/nested type
            m = re.search(r'\{NESTED\}\s*([A-Za-z_]\w*(?:\s*\[[^\]]*\])*)\s*$', s)
            if m and not s.startswith('enum'):
                tm = re.match(r'(?:struct|union|class)\s+(\w+)?', s)
                tname = (tm.group(1) if tm and tm.group(1) else 'anon') if tm else 'anon'
                name, dims = split_dims(m.group(1))
                k.fields.append(('NESTED:' + tname, name, dims, s))
            continue
        if re.match(r'^(typedef|using|friend|static_assert|template|enum|namespace|static|extern)\b', s):
            # static constexpr etc. are not instance fields
            continue
        if re.match(r'^(class|struct|union)\s+\w+\s*$', s):
            continue  # forward decl
        s = s.replace('{EMPTY}', '{BODY}')
        if s.startswith('{BODY}') or s == '{INIT}':
            continue
        # function pointer member: type (*name)(args) or (Class::*name)
        fp = re.match(r'^(.*?)\(\s*(?:[\w:]+::)?\*\s*([A-Za-z_]\w*)\s*(\[[^\]]*\])?\s*\)\s*\(.*\)\s*(=.*)?$', s)
        if fp and '{BODY}' not in s:
            k.fields.append(('FNPTR', fp.group(2), fp.group(3) or '', s))
            continue
        if '(' in s.split('=')[0] or '{BODY}' in s:
            # a function declaration/definition, or operator
            if 'operator' in s or '(' in s:
                continue
        if 'operator' in s:
            continue
        s2 = s.replace('{INIT}', '').strip()
        s2 = re.sub(r'\s*=.*$', '', s2)  # default member initializer
        s2 = re.sub(r'\bmutable\b|\bvolatile\b|\balignas\s*\([^)]*\)|__declspec\s*\([^)]*\)', '', s2).strip()
        # bitfields
        s2 = re.sub(r'\s*:\s*\d+\s*$', '', s2)
        s2 = re.sub(r'\s*:\s*\d+\s*,', ',', s2)
        decl = parse_decl(s2)
        if decl is None:
            continue
        ty, names = decl
        for nm, dims, ptr in names:
            k.fields.append(((ty + ptr).strip(), nm, dims, s))


def split_dims(s):
    m = re.match(r'([A-Za-z_]\w*)\s*((?:\[[^\]]*\]\s*)*)$', s.strip())
    if not m:
        return s.strip(), ''
    return m.group(1), m.group(2).replace(' ', '')


def parse_decl(s):
    """'const Foo<int, X>* a, *b[3]' -> (type, [(name, dims, ptr)])"""
    # split at top-level commas
    parts = []
    depth = 0
    cur = ''
    for c in s:
        if c in '<([':
            depth += 1
        elif c in '>)]':
            depth -= 1
        if c == ',' and depth == 0:
            parts.append(cur)
            cur = ''
        else:
            cur += c
    parts.append(cur)
    first = parts[0].strip()
    m = re.match(r'^(.*?)([\*&\s]*)\b([A-Za-z_]\w*)\s*((?:\[[^\]]*\]\s*)*)$', first)
    if not m:
        return None
    ty = m.group(1).strip()
    if not ty or ty in ('return', 'delete', 'goto', 'case'):
        return None
    if not re.match(r'^[\w:<>,\s\*&]+$', ty + ' '):
        return None
    names = [(m.group(3), m.group(4).replace(' ', ''), m.group(2).replace(' ', ''))]
    for p in parts[1:]:
        mm = re.match(r'^\s*([\*&\s]*)([A-Za-z_]\w*)\s*((?:\[[^\]]*\]\s*)*)$', p)
        if mm:
            names.append((mm.group(2), mm.group(3).replace(' ', ''), mm.group(1).replace(' ', '')))
    return ty, names


def parse_file(path, rel):
    raw = path.read_text(encoding='utf-8', errors='replace')
    text = strip_pp(strip(raw))
    return parse_text(text, rel), text


def parse_text(text, rel, prefix=''):
    classes = []
    pos = 0
    while True:
        m = CLASS_RE.search(text, pos)
        if not m:
            break
        # skip 'enum class X {'
        before = text[max(0, m.start() - 12):m.start()]
        if re.search(r'\benum\s*$', before):
            pos = m.end()
            continue
        start = m.end() - 1
        end = match_brace(text, start)
        tmpl = bool(TEMPLATE_BEFORE.search(text[max(0, m.start() - 300):m.start()]))
        line = text.count('\n', 0, m.start()) + 1
        name = prefix + m.group(2)
        k = Klass(name, m.group(1), parse_bases(m.group(3)), text[start + 1:end - 1], rel, line, tmpl)
        parse_members(k)
        classes.append(k)
        # nested classes
        for nk in parse_text(k.body, rel, prefix=name + '::'):
            nk.line += line - 1
            classes.append(nk)
        pos = end
    return classes
