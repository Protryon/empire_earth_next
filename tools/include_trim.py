"""Drop the #include "..." lines a header or unit compiles without (clang-cl /Zs), checked against every user.

usage: python -I tools/include_trim.py [-j N] scan               every user's include set -> build/include_trim/incsets.json
       python -I tools/include_trim.py [-j N] headers HEADER ...  a header's includes, checked against its users
       python -I tools/include_trim.py [-j N] units UNIT.cpp ...  a unit's own includes

A header's users are the exe's units (tools/units.py, compiled as build.py does) and the game units of the WON and
Network Engine test programs (xbuild.py test_game_units: the tests/won and tests/net drivers, compiled with their
own include path and defines). The drivers compile game headers and .inl hosts outside the exe's units, so a trim
checked against the exe alone broke them twice (PORT_LEARNINGS "game headers, round 7"). Run `scan` first, again
after a merge; run from the repository root, never while a build of this worktree runs; follow every trim with a
link (build.py) and `xbuild.py wontest --no-run`: /Zs does not link (an inline a unit declares itself compiles
without its header and is unresolved at the link).

Kept: <...> includes, includes inside #if blocks, platform/ headers, a header's rust/<crate>/records.h (a header
naming a record keeps its records header) and headers with "Won" in the name (the WON lanes' files). A header that
does not compile alone (its users' include order is all a trial could check) is left as it is. Logs to
build/include_trim/trim.log; every file it changed is appended to build/include_trim/TRIMMED.txt."""
import concurrent.futures
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import clang_build  # noqa: E402
import units  # noqa: E402
import xbuild  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "build" / "include_trim"
SETS = OUT / "incsets.json"


def exe_jobs():
    res = {}
    for m in units.TARGET_MODULES["exe"]:
        for (mm, p, fl) in units.jobs_for(m):
            res["exe|" + str(pathlib.Path(p).resolve()).lower()] = ("exe", p, fl)
    return res


def driver_jobs():
    res = {}
    for name, src, first_inc in xbuild.test_game_units():
        res[f"drv|{name}|" + str(src.resolve()).lower()] = ("drv", src, first_inc)
    return res


TARGET = xbuild.Target(xbuild.host_target_name())
WIN_ENV = xbuild.windows_env()


def compile_job(job, tag, show=False):
    """(ok, output) of a /Zs compile of one user."""
    tag += "_" + hashlib.sha1(str(job[1]).lower().encode()).hexdigest()[:6]
    extra = ["/Zs"] + (["/showIncludes"] if show else [])
    if job[0] == "exe":
        obj = OUT / "obj" / tag / "x.obj"
        return clang_build.compile_to(job[1], job[2], obj, "-O1", None, extra, cache=None)
    cmd = xbuild.win_test_compile(TARGET, job[1], xbuild.test_include_path(job[2]))
    r = subprocess.run([*cmd[:-1], *extra, cmd[-1]], env=WIN_ENV, capture_output=True, text=True, errors="replace")
    return r.returncode == 0, r.stdout + r.stderr


def include_set(out):
    incs = set()
    for line in (out or "").splitlines():
        m = re.search(r"Note: including file:\s*(.*)$", line)
        if m:
            try:
                rp = pathlib.Path(m.group(1).strip()).resolve()
                incs.add(str(rp.relative_to(ROOT)).replace("\\", "/").lower())
            except ValueError:
                pass
    return sorted(incs)


def split_lines(p):
    raw = p.read_bytes().decode("latin-1")
    nl = "\r\n" if "\r\n" in raw else "\n"
    return raw.replace("\r\n", "\n").split("\n"), nl


def write_lines(p, lines, nl):
    p.write_bytes("\n".join(x for x in lines if x is not None).replace("\n", nl).encode("latin-1"))


def candidates(lines, header):
    """The includes a trial may drop: top level, project, not platform/, not a header's records header."""
    cand, depth = [], 0
    directives = [line.strip() for line in lines if line.strip().startswith("#")]
    guard = int(header and len(directives) > 1 and directives[0].startswith("#ifndef")
                and directives[1].startswith("#define"))
    for i, line in enumerate(lines):
        s = line.strip()
        if s.startswith(("#if", "#ifdef", "#ifndef")):
            depth += 1
        elif s.startswith("#endif"):
            depth -= 1
        elif line.startswith('#include "') and depth == guard and '"platform/' not in line:
            if header and re.match(r'#include "rust/\w+/records\.h"', line):
                continue
            cand.append(i)
    return cand


def gives_linkage(include, text):
    """Whether the include declares `extern const` a name the unit defines: without it the definition has internal
    linkage, compiles, and is unresolved at the link (EECPEngineHelpers.cpp's kHeightEpsilon)."""
    name = include[len('#include "'):].split('"')[0]
    h = ROOT / "include" / name
    if not h.exists():
        return False
    for m in re.finditer(r"extern\s+const\s+[\w:<>, *]+?\b(\w+)\s*(?:\[[^]]*\])?\s*;", h.read_text(encoding="latin-1")):
        if re.search(r"^\s*const\b[^;(]*\b%s\b\s*(?:\[[^]]*\])?\s*=" % m.group(1), text, re.M):
            return True
    return False


def main():
    args = sys.argv[1:]
    jobs = 4
    if args and args[0] == "-j":
        jobs = int(args[1])
        args = args[2:]
    if not args or args[0] not in ("scan", "headers", "units"):
        sys.exit(__doc__)
    OUT.mkdir(parents=True, exist_ok=True)
    log = open(OUT / "trim.log", "a", encoding="utf-8")
    ALL = {**exe_jobs(), **driver_jobs()}

    if args[0] == "scan":
        def scan_one(key):
            ok, out = compile_job(ALL[key], "s_" + pathlib.Path(ALL[key][1]).stem, True)
            return key, ok, include_set(out)
        res = {}
        with concurrent.futures.ThreadPoolExecutor(jobs) as ex:
            for key, ok, incs in ex.map(scan_one, list(ALL)):
                if ok:
                    res[key] = incs
                else:   # not a user a trial can check (tests/net's session drivers are stale, nettest is off the gates)
                    print("does not compile, left out:", key, flush=True)
        SETS.write_text(json.dumps(res))
        print(len(res), "users that compile,", sum(k.startswith("drv|") for k in res), "of them the test programs'")
        return 0

    if args[0] == "units":
        def trim_unit(f):
            p = pathlib.Path(f)
            rp = str(p.resolve()).lower()
            us = [k for k in ALL if k.rsplit("|", 1)[-1] == rp]
            if not us:
                return f"{f}: no job"
            tag = p.stem

            def ok():
                return all(compile_job(ALL[k], tag)[0] for k in us)
            if not ok():
                return f"{f}: does not compile as is"
            lines, nl = split_lines(p)
            dropped = []
            for i in reversed(candidates(lines, False)):
                if gives_linkage(lines[i], "\n".join(x for x in lines if x)):
                    continue
                keep, lines[i] = lines[i], None
                write_lines(p, lines, nl)
                if ok():
                    dropped.append(keep)
                else:
                    lines[i] = keep
                    write_lines(p, lines, nl)
            msg = f"{f}: {len(us)} jobs, dropped {len(dropped)}: " + "; ".join(d[10:].split('"')[0] for d in dropped)
            print(msg, file=log, flush=True)
            if dropped:
                with open(OUT / "TRIMMED.txt", "a", encoding="utf-8") as t:
                    t.write(f + "\n")
            return msg
        t0 = time.time()
        with concurrent.futures.ThreadPoolExecutor(jobs) as ex:
            for m in ex.map(trim_unit, args[1:]):
                print(m, flush=True)
        print(f"{time.time() - t0:.0f} s")
        return 0

    sets = json.loads(SETS.read_text())
    last_fail = {}

    def users(h):
        hk = h.replace("\\", "/").lower()
        us = [k for k, v in sets.items() if hk in v and k in ALL]
        us.sort(key=lambda k: -last_fail.get(k, 0))
        return us

    def all_ok(us, tag):
        stop = [False]

        def one(k):
            if stop[0]:
                return True
            ok, _ = compile_job(ALL[k], tag + "_" + pathlib.Path(ALL[k][1]).stem)
            if not ok:
                stop[0] = True
                last_fail[k] = time.time()
            return ok
        with concurrent.futures.ThreadPoolExecutor(jobs) as ex:
            return all(list(ex.map(one, us)))

    def alone(h, job):
        """The errors of a unit including only the header (after an exe user's system includes and the LLE)."""
        stub = OUT / "stub" / (pathlib.Path(h).name.replace(".", "_") + ".cpp")
        stub.parent.mkdir(parents=True, exist_ok=True)
        pre = [line for line in open(job[1], encoding="latin-1").read().splitlines()
               if line.startswith("#include <") or line.startswith('#include "lle/LowLevelEngine.h"')]
        stub.write_text("\n".join(pre) + '\n#include "%s"\n' % h[len("include/"):])
        obj = OUT / "obj" / ("a_" + stub.stem) / "x.obj"
        ok, out = clang_build.compile_to(str(stub.resolve()), job[2], obj, "-O1", None,
                                         ["/Zs", "/clang:-ferror-limit=0"], cache=None)
        return frozenset(re.sub(r"^.*?error:", "", line).strip() for line in (out or "").splitlines() if "error:" in line)

    for h in args[1:]:
        h = h.replace("\\", "/")
        if "Won" in pathlib.Path(h).name:
            print(f"{h}: WON, skipped", flush=True)
            continue
        p = ROOT / h
        if not p.exists():
            continue
        us = users(h)
        if not us:
            print(f"{h}: no users", flush=True)
            log.write(f"{h}: no users\n")
            continue
        exe_us = [k for k in us if k.startswith("exe|")]
        if not exe_us:
            print(f"{h}: only test programs use it, skipped", flush=True)
            continue
        lines, nl = split_lines(p)
        cand = candidates(lines, True)
        t0 = time.time()
        job0 = ALL[exe_us[0]]
        errs0 = alone(h, job0)
        if errs0:
            msg = f"{h}: not self-contained, skipped"
            print(msg, flush=True)
            log.write(msg + "\n")
            continue
        dropped = []
        for i in reversed(cand):
            keep, lines[i] = lines[i], None
            write_lines(p, lines, nl)
            if alone(h, job0) <= errs0 and all_ok(us, p.stem):
                dropped.append(keep)
            else:
                lines[i] = keep
        write_lines(p, lines, nl)
        nd = sum(k.startswith("drv|") for k in us)
        msg = (f"{h}: {len(us)} users ({nd} test program units), {len(cand)} includes, dropped {len(dropped)} in "
               f"{time.time() - t0:.0f}s: {dropped}")
        print(msg, flush=True)
        log.write(msg + "\n")
        log.flush()
        if dropped:
            with open(OUT / "TRIMMED.txt", "a", encoding="utf-8") as t:
                t.write(h + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
