"""Rust calls of C++ host functions (extern ee_*host*) with a named op: is there a C++ case for the op?"""
import re,os,sys
root=sys.argv[1] if len(sys.argv)>1 else '.'
cases=set(); cppfuncs=set()
for d in ('src','include/ee'):
    for dp,_,fs in os.walk(os.path.join(root,d)):
        for f in fs:
            if f.endswith(('.cpp','.h','.inl')):
                t=open(os.path.join(dp,f),encoding='latin-1').read()
                cases|=set(re.findall(r'case\s+(EE_\w+)',t))
                cppfuncs|=set(re.findall(r'\b(ee_\w+)\s*\(',t))
rustdef=set()
files=[]
for dp,_,fs in os.walk(os.path.join(root,'rust/crates')):
    for f in fs:
        if f.endswith('.rs'):
            p=os.path.join(dp,f); t=open(p,encoding='utf-8').read(); files.append((p,t))
            rustdef|=set(re.findall(r'pub (?:unsafe )?extern "C" fn (ee_\w+)',t))
bad=[]
for p,t in files:
    for m in re.finditer(r'\b(ee_\w+)\(\s*(EE_[A-Z0-9_]+)\s*,',t):
        fn,op=m.groups()
        if fn in rustdef: continue      # a Rust function: Rust answers
        if op not in cases: bad.append((fn,op,os.path.relpath(p,root),t.count('\n',0,m.start())+1))
print('rust->C++ host calls with no C++ case:',len(bad))
for b in sorted(set(bad)): print('  ',*b)
