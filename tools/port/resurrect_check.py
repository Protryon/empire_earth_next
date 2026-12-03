"""After merging: files a merged side deleted (since the merge base) but the result still has.
usage: python -I resurrect_check.py MERGE_COMMIT   (checks every parent pair of that merge)"""
import subprocess, sys
def git(*a): return subprocess.run(['git', *a], capture_output=True, text=True, check=True).stdout
m = sys.argv[1]
parents = git('rev-list', '--parents', '-n1', m).split()[1:]
tree = set(git('ls-tree', '-r', '--name-only', m).splitlines())
bad = []
for i, p in enumerate(parents):
    for q in parents[:i] + parents[i+1:]:
        base = git('merge-base', p, q).strip()
        for f in git('diff', '--no-renames', '--name-only', '--diff-filter=D', base, p).splitlines():
            if f in tree and f.endswith(('.cpp', '.h', '.inl', '.c')):
                bad.append((p[:9], f))
for p, f in sorted(set(bad)): print(f'RESURRECTED (deleted on {p}): {f}')
print('resurrect check:', 'FAIL' if bad else 'PASS')
sys.exit(1 if bad else 0)
