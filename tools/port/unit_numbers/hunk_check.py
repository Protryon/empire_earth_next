#!/usr/bin/env python3
"""python3 -I hunk_check.py WORKTREE [BASE]: what a mechanical rewrite changed besides names, BASE (HEAD) against the tree.

Lists the hunks whose number literals differ, the files whose count of asserts, panics or #[ignore] differs, and the
count of #[test] lines per crate before and after.
"""
import collections, re, subprocess, sys
root, base = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else 'HEAD'
def git(*a): return subprocess.run(['git', *a], cwd=root, capture_output=True, text=True, check=True).stdout
NUM = re.compile(r'(?<![\w.])-?(?:0x[0-9a-fA-F_]+|\d[\d_]*(?:\.\d*)?)(?:_?[uif]\d+|_?usize)?(?!\w)')
GUARD = re.compile(r'\b(?:assert\w*!|debug_assert\w*!|panic!|unreachable!)|#\[ignore|#\[should_panic')
TEST = re.compile(r'^\s*#\[test\]', re.M)
hunks, f = [], None
for l in git('diff', '--no-renames', '-U0', base, '--', 'crates').splitlines():
    if l.startswith('+++ '): f = l[6:]
    elif l.startswith('@@'): hunks.append([f, l.split('@@')[1].strip(), [], []])
    elif l.startswith('-') and not l.startswith('--- '): hunks[-1][2].append(l[1:])
    elif l.startswith('+'): hunks[-1][3].append(l[1:])
n = 0
for f, at, a, b in hunks:
    a, b = (collections.Counter(NUM.findall('\n'.join(x))) for x in (a, b))
    if a != b: n += 1; print('numbers', f, at, 'gone', dict(a - b), 'new', dict(b - a))
tests = collections.defaultdict(lambda: [0, 0])
for f in git('diff', '--no-renames', '--name-only', '--diff-filter=M', base, '--', 'crates/*.rs').split():
    a, b = git('show', f'{base}:{f}'), open(f'{root}/{f}', encoding='utf-8').read()
    x, y = len(GUARD.findall(a)), len(GUARD.findall(b))
    if x != y: print('asserts', f, x, '->', y)
    t = tests[f.split('/')[1]]; t[0] += len(TEST.findall(a)); t[1] += len(TEST.findall(b))
print(len(hunks), 'hunks,', n, 'with other numbers; #[test] lines in the changed files', dict(tests))
