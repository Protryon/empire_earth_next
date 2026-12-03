"""Resolve a PORT_LEARNINGS.md merge conflict by union: keep both sides' lines (ours, then theirs), drop the base.
usage: python -I tools/port/pl_union.py PORT_LEARNINGS.md   (then check no conflict marker is left and `git add` it)"""
import sys
p=sys.argv[1]
b=open(p,'rb').read()
out=[];st=None
for l in b.split(b'\n'):
    s=l.rstrip(b'\r')
    if s.startswith(b'<<<<<<< '): st='o';continue
    if st and s.startswith(b'||||||| '): st='b';continue
    if st and s==b'=======': st='t';continue
    if st and s.startswith(b'>>>>>>> '): st=None;continue
    if st=='b': continue
    out.append(l)
open(p,'wb').write(b'\n'.join(out))
