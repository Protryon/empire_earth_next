"""casecheck.py M P1 P2: C++ cases present in one parent and gone in the merge M (the other parent deleted them):
does M's Rust mention the op more often than the deleting parent's Rust did? (a use the other side added or kept)"""
import re,subprocess,sys,io,tarfile,collections
def tree(rev):
    data=subprocess.run(['git','archive',rev,'rust/crates','src','include/ee'],capture_output=True,check=True).stdout
    cases=set(); rust=collections.Counter()
    tf=tarfile.open(fileobj=io.BytesIO(data))
    for m in tf:
        if not m.isfile(): continue
        n=m.name
        if n.endswith(('.cpp','.h','.inl')):
            t=tf.extractfile(m).read().decode('latin-1')
            for c in re.findall(r'\bcase\s+([\w:]+)\s*:',t): cases.add(c.split('::')[-1])
        elif n.endswith('.rs'):
            t=tf.extractfile(m).read().decode('utf-8','replace')
            rust.update(re.findall(r'\b[A-Za-z_][A-Za-z0-9_]{3,}\b',t))
    return cases,rust
M,P1,P2=sys.argv[1:4]
cm,rm=tree(M); c1,r1=tree(P1); c2,r2=tree(P2)
n=0
for (cx,rx,nx,cy,ry,ny) in ((c1,r1,P1,c2,r2,P2),(c2,r2,P2,c1,r1,P1)):
    for c in sorted(cx-cm):
        if c in cy: who='both parents had it'; base=min(rx[c],ry[c])
        else: who='deleted by '+ny; base=ry[c]
        if rm[c]>base and rm[c]>0:
            n+=1; print(f'  {c}: rust mentions merged {rm[c]}, {nx} {rx[c]}, {ny} {ry[c]} ({who})')
print('casecheck flagged',n)
