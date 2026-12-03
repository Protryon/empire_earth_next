"""Every EeGameCpp op Rust still mentions should have a C++ case or a Rust arm; every C++ case's op should exist in the enum."""
import re,os,sys
root=sys.argv[1] if len(sys.argv)>1 else '.'
enum=set();
src=open(os.path.join(root,'rust/crates/ee_game/src/gamecpp/mod.rs'),encoding='utf-8').read()
m=re.search(r'pub enum EeGameCpp \{(.*?)\n\}',src,re.S)
for ln in m.group(1).split('\n'):
    mm=re.match(r'\s*([A-Z][A-Za-z0-9]+)\s*(=\s*\d+)?,',ln)
    if mm: enum.add(mm.group(1))
cases=set();cppuse=set()
for d in ('src','include'):
    for dp,_,fs in os.walk(os.path.join(root,d)):
        for f in fs:
            if f.endswith(('.cpp','.h','.inl')):
                t=open(os.path.join(dp,f),encoding='latin-1').read()
                if 'O::' in t or 'EeGameCpp::' in t:
                    cases|=set(re.findall(r'case\s+(?:O|EeGameCpp)::(\w+)',t))
                    cppuse|=set(re.findall(r'(?:\bO|EeGameCpp)::(\w+)',t))
arms=set();calls={}
for dp,_,fs in os.walk(os.path.join(root,'rust/crates')):
    for f in fs:
        if f.endswith('.rs'):
            t=open(os.path.join(dp,f),encoding='utf-8').read()
            for mm in re.finditer(r'(?:\bO|EeGameCpp)::(\w+)',t):
                n=mm.group(1)
                if n not in enum: 
                    continue
                tail=t[mm.end():mm.end()+400]
                # an arm: followed (after optional "| O::X" alternatives / guards) by "=>"
                if re.match(r'(\s*\|\s*(?:O|EeGameCpp)::\w+)*\s*(if [^=]*?)?=>',tail): arms.add(n)
                else: calls.setdefault(n,set()).add(f)
print('enum',len(enum),'cpp cases',len(cases),'rust arms',len(arms),'rust calls',len(calls))
bad=sorted(n for n in calls if n not in cases and n not in arms)
print('CALLED, NO ANSWER:',len(bad))
for n in bad: print('  ',n,sorted(calls[n]))
print('C++ names not in enum:',sorted(cppuse-enum-{'iterator'})[:40])
print('enum unused anywhere:',len(enum-set(calls)-cases-arms))
