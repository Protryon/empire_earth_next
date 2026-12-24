# run it in the worktree to count: python3 -I unit_numbers_count.py
import re,subprocess,collections,sys
S=__file__.rsplit('/',1)[0]+'/unit_insert_codemod.py'
src=open(S).read(); ns={}
a=src.index('def close('); b=src.index('def arguments(')
exec('import re\n'+src[a:b],ns); close=ns['close']
MAKE=re.compile(r'(?<![\w:])(?:\w+::)*UnitHandle::(from_u64|from_raw)\b(\()?')
def testy(f,lines):
    out=[False]*len(lines)
    if '/tests/' in f or f.endswith('tests.rs') or '/examples/' in f or '/benches/' in f or 'golden' in f or 'test_fixture' in f: return [True]*len(lines)
    i=0
    while i<len(lines):
        if re.match(r'\s*#\[(cfg\(test\)|test\])',lines[i]):
            ind=len(lines[i])-len(lines[i].lstrip()); j=i+1
            while j<len(lines) and not (lines[j].strip() in('}','};') and len(lines[j])-len(lines[j].lstrip())==ind) and not (j==i+1 and lines[j].rstrip().endswith(';')): j+=1
            for k in range(i,min(j+1,len(lines))): out[k]=True
            i=j
        i+=1
    return out
fs=subprocess.run(['git','ls-files','crates/*.rs'],capture_output=True,text=True).stdout.split()
rows=[]
for f in fs:
    s=open(f).read()
    if 'UnitHandle::from_' not in s: continue
    lines=s.split('\n'); T=testy(f,lines)
    for m in MAKE.finditer(s):
        ln=s.count('\n',0,m.start()); 
        if lines[ln].strip().startswith('//'): continue
        if not m[2]: rows.append((T[ln],f,ln+1,'as a function','map(from_u64)')); continue
        e=' '.join(s[m.end():close(s,m.end()-1)-1].split())
        k='other'
        if re.fullmatch(r'(0x[\da-fA-F_]+|\d[\d_]*)(_?u\d+|_?usize)?',e): k='literal'
        elif re.search(r'\.raw(_u64)?\(\)$',e): k='from a handle (there and back)'
        elif re.search(r'\.as_handle\(\)$',e): k='as_handle()'
        elif re.search(r'\.handle\(\)$',e): k='view.handle()'
        elif re.fullmatch(r'\*?&?\w+',e):
            v=e.strip('*&'); fn=s.rfind('fn ',0,m.start()); body=s[fn:m.start()]
            d=list(re.finditer(rf'let (?:mut )?(?:\([^=;]*\b{v}\b[^=;]*\)|{v})(?:: [^=;]+)? =\s*([^;]*)',body))
            if d:
                r=' '.join(d[-1][1].split())
                k='let: '+('as_handle()' if '.as_handle()' in r else 'view.handle()' if '.handle()' in r else 'literal' if re.fullmatch(r'(0x[\da-fA-F_]+|\d[\d_]*)\w*',r) else 'raw()' if '.raw' in r else 'helper '+(re.match(r'(?:\w+::|\w+\.)*(\w+)\(',r) or [0,'?'])[1])
            elif re.search(rf'\b{v}: (&?u64|&?usize)',body[:body.find('{')+1] if '{' in body else body): k='parameter: number'
            elif re.search(rf'\|[^|]*\b{v}\b[^|]*\|',body): k='closure argument'
            elif re.search(rf'for [^{{]*\b{v}\b',body): k='loop over numbers'
            else: k='name, unresolved'
        elif re.search(r'\.\w+$',e): k='field'
        elif re.search(r'\]$',e): k='array element'
        elif re.search(r' as (u64|usize)$',e): k='cast'
        rows.append((T[ln],f,ln+1,k,e))
if __name__=='__main__':
    for t in (False,True):
        c=collections.Counter(re.sub(r'helper .*','helper fn',r[3]) for r in rows if r[0]==t)
        print('TEST' if t else 'PRODUCT',sum(c.values())); [print('  ',n,k) for k,n in c.most_common()]
    c=collections.Counter(r[3][12:] for r in rows if r[3].startswith('let: helper'))
    print(c.most_common(40))
    c=collections.Counter(r[1][7:] for r in rows if r[0]); print(c.most_common(25))
    for r in rows:
        if not r[0]: print(r[1][7:],r[2],r[3],'|',r[4][:70])
