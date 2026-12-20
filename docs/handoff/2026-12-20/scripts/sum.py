import re, sys
lines = open(sys.argv[1], encoding='latin-1').read().splitlines()
a, b = int(sys.argv[2]), int(sys.argv[3])
s = {}
n = {}
for l in lines[a - 1:b]:
    m = re.search(r'TIMING-TEMP (graphic load|button load|texload)(.*?) ms=([0-9.]+)', l)
    if m:
        k = m.group(1)
        s[k] = s.get(k, 0) + float(m.group(3))
        n[k] = n.get(k, 0) + 1
for k in s:
    print(k, n[k], round(s[k], 1))
