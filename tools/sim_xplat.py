"""TEST ONLY: the cross-platform determinism gate (docs/MODERNIZATION_PLAN.md G10): the same seeded EE-SIM games on
Windows x86_64, macOS arm64 and Linux x86_64, compared tick by tick.

  python -I tools/sim_xplat.py run [--name NAME] [--seeds 2,3] [--game-seconds 2700] [--data fetched|open|DIR]
                                   [--exe EXE] [--jobs 2]                        -> build/sim_xplat/NAME/
  python -I tools/sim_xplat.py compare DIR [DIR ...] [--until-ms MS]
  python -I tools/sim_xplat.py fetch [RUN_ID] [--into DIR]                       -> build/sim_xplat/ci-RUN_ID/<platform>/
  python -I tools/sim_xplat.py selftest

`run` plays the oracle's game (tools/sim_oracle.py: 2 computer players, Hard, no cheats, a random map from the seed)
for --game-seconds per seed, with:
  - ct-SEED.txt: EE-SIM's per-communications-tick checksum lines (--checksum-trace: the physics random seed, the
    out-of-synch checksum, the units' count and checksum sum, the computer players' checksum);
  - final-SEED.txt: the final state (--dump-at at the cap: every unit's and player's state, item by item);
  - trace-SEED.txt, report-SEED.json, log-SEED.txt: the AI decisions, the report, the log;
  - xplat.json: the platform, the commit, the exe and the data's identity.
NAME defaults to the platform (windows-x86_64, macos-arm64, linux-x86_64). --data fetched (the default) plays the
released media (tools/fetch_data.py, --without textures-4x) unpacked into build/sim_xplat/data (its own layout: the
checkout's data/ is not touched), with this checkout's data/db and data/ai as every run does; on CI the checkout's
own data/ (fetched there) is used. --data open plays the local tree built from the retail installs (the oracle's).
Compare only runs of the same data and commit: compare warns when xplat.json's data or commit differ.

`compare` takes run folders (or folders of run folders, e.g. what `fetch` downloads) and compares every pair, seed by
seed: the first divergent communications tick and its fields (sim_oracle ticks), the first differing AI decision,
and the final state (its lines without the raw object bytes, which hold pointers). It ends with one line per pair,
"identical" or the first divergence, and exits 0 only when every pair is identical.

`fetch` downloads the artifacts of a run of the sim-xplat workflow (.github/workflows/sim-xplat.yml; default: the
newest finished run) with gh: one folder per platform. Then compare them with a local run:
  python -I tools/sim_xplat.py run                          # Windows, the released data
  python -I tools/sim_xplat.py fetch                        # -> build/sim_xplat/ci-<id>/{linux-x86_64,macos-arm64}
  python -I tools/sim_xplat.py compare build/sim_xplat/windows-x86_64 build/sim_xplat/ci-<id>
"""
import argparse
import concurrent.futures
import hashlib
import io
import itertools
import json
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE / "harness"))
import sim  # noqa: E402
import sim_oracle  # noqa: E402

OUT = ROOT / "build" / "sim_xplat"
WORKFLOW = "sim-xplat.yml"
RAW_PREFIXES = ("raw ", "rawu ")   # the final dump's object bytes (pointers differ by run and platform)


def platform_name():
    arch = "arm64" if platform.machine().lower() in ("arm64", "aarch64") else "x86_64"
    osname = {"win32": "windows", "darwin": "macos"}.get(sys.platform, "linux")
    return f"{osname}-{arch}"


def seeds(text):
    return sim_oracle.seeds(text)


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True).stdout.strip()


# ------------------------------------------------------------------------------------------------------------ data

def fetched_layout():
    """the released media in this tool's own layout (tools/fetch_data.py --root): -> the data root"""
    layout = OUT / "data"
    for tracked in ("db", "ai"):   # fetch_data.py fills a checkout layout; the runs stage this checkout's db and ai
        (layout / "data" / tracked).mkdir(parents=True, exist_ok=True)
    r = subprocess.run([sys.executable, "-I", str(HERE / "fetch_data.py"), "--root", str(layout), "--without",
                        "textures-4x"], cwd=ROOT)
    if r.returncode:
        sys.exit("sim_xplat: fetch_data.py failed")
    return layout / "build" / "data-root", layout / "data" / ".fetched.json"


def data_root(kind):
    """--data -> (the data root for tools/sim.py --data, its identity)"""
    sys.path.insert(0, str(HERE))
    import open_data  # noqa: E402
    overlay = dict(db=open_data.db_hash(), ai=open_data.scripts_hash())
    if kind == "fetched":
        own = ROOT / "data" / ".fetched.json"
        if os.environ.get("CI") and own.exists():   # CI: the checkout's own data/ (fetch_data.py ran there)
            root, manifest = ROOT / "build" / "data-root", own
        else:
            root, manifest = fetched_layout()
        tags = {part: e.get("tag") for part, e in json.loads(manifest.read_text()).items() if isinstance(e, dict)}
        return str(root), dict(kind="fetched", releases=tags, **overlay)
    tree = sim.data_tree(kind)
    made = (tree / "open_data.json").read_text() if (tree / "open_data.json").exists() else ""
    return str(tree) if kind != "open" else "open", dict(kind=kind, tree=hashlib.sha256(made.encode()).hexdigest()[:16],
                                                          **overlay)


# ------------------------------------------------------------------------------------------------------------- run

def run(a):
    name = a.name or platform_name()
    d = OUT / name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    data, identity = data_root(a.data)
    exe = pathlib.Path(a.exe) if a.exe else sim.DEFAULT_EXE
    if not exe.exists():
        sys.exit(f"{exe}: no EE-SIM ({sim.BUILD_HINT})")
    seed_list = seeds(a.seeds)
    cap_ms = a.game_seconds * 1000
    info = dict(platform=platform_name(), commit=git("rev-parse", "HEAD"), dirty=bool(git("status", "--porcelain")),
                exe=exe.name, seeds=seed_list, game_seconds=a.game_seconds, data=identity)
    (d / "xplat.json").write_text(json.dumps(info, indent=1) + "\n")
    print(f"sim_xplat: {name}: seeds {seed_list}, {a.game_seconds} game s, data {identity}", flush=True)

    def game(seed):
        final = d / f"final-{seed}.txt"
        return sim_oracle.one(f"xplat-{name}", exe, seed, data, checksums=True, out=d, unstage=True,
                              game_seconds=a.game_seconds, extra=["--dump-at", f"{cap_ms}={final}"])

    bad = 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for seed, rc, size in pool.map(game, seed_list):
            ok = rc == 0 and (d / f"ct-{seed}.txt").exists() and (d / f"final-{seed}.txt").exists()
            bad += not ok
            ticks = len(sim_oracle.tick_lines(d / f"ct-{seed}.txt")) if (d / f"ct-{seed}.txt").exists() else 0
            print(f"seed {seed}: rc {rc}, {ticks} ticks, trace {size} bytes" + ("" if ok else " FAILED"), flush=True)
    print(f"sim_xplat: {d}" + (f" ({bad} failed)" if bad else ""))
    return 1 if bad else 0


# --------------------------------------------------------------------------------------------------------- compare

def final_lines(p):
    """the final dump without the raw object bytes"""
    return [l for l in p.read_text(errors="replace").splitlines() if not l.lstrip().startswith(RAW_PREFIXES)]


def first_line_difference(la, lb):
    for i, (x, y) in enumerate(zip(la, lb)):
        if x != y:
            return i
    return None if len(la) == len(lb) else min(len(la), len(lb))


def compare_seed(a, b, seed, until_ms=None, out=sys.stdout):
    """one seed of two runs -> None when identical, else the first divergence (a line)"""
    pa, pb = a / f"ct-{seed}.txt", b / f"ct-{seed}.txt"
    if not pa.exists() or not pb.exists():
        return f"no ct-{seed}.txt in {a if not pa.exists() else b}"
    la, lb = sim_oracle.tick_lines(pa), sim_oracle.tick_lines(pb)
    if until_ms is not None:
        cut = lambda l: [x for x in l if int(x[1].get("ms", 0)) <= until_ms]
        la, lb = cut(la), cut(lb)
    diff = sim_oracle.first_tick_difference(la, lb)
    if diff is not None:
        i, keys, _ = diff
        x, y = (la[i] if i < len(la) else None), (lb[i] if i < len(lb) else None)
        ct, ms = (x or y)[0], (x or y)[1].get("ms")
        print(f"    seed {seed}: FIRST DIVERGENT TICK CT {ct} (game ms {ms}): "
              + (", ".join(keys) if keys else "one run ends there"), file=out)
        if i > 0:
            print(f"      last equal {sim_oracle.show_tick(la[i - 1])}", file=out)
        print(f"      {a.name:>16} {sim_oracle.show_tick(x)}\n      {b.name:>16} {sim_oracle.show_tick(y)}", file=out)
        decided = decision_difference(a, b, seed)
        if decided:
            print(f"      first AI decision difference: {decided}", file=out)
        return f"tick CT {ct} (game ms {ms}): {', '.join(keys) or 'ends'}"
    decided = decision_difference(a, b, seed)
    if decided:
        print(f"    seed {seed}: ticks equal, AI decisions differ: {decided}", file=out)
        return f"AI decisions: {decided}"
    if until_ms is None:
        fa, fb = a / f"final-{seed}.txt", b / f"final-{seed}.txt"
        if not fa.exists() or not fb.exists():
            return f"no final-{seed}.txt in {a if not fa.exists() else b}"
        xa, xb = final_lines(fa), final_lines(fb)
        k = first_line_difference(xa, xb)
        if k is not None:
            show = lambda l: (l[k][:160] if k < len(l) else "(end)")
            print(f"    seed {seed}: ticks equal, final state differs at line {k + 1}:\n"
                  f"      {a.name:>16} {show(xa)}\n      {b.name:>16} {show(xb)}", file=out)
            return f"final state line {k + 1}"
    last = la[-1][1] if la else {}
    print(f"    seed {seed}: identical ({len(la)} ticks to game ms {last.get('ms')}"
          + (", final state equal" if until_ms is None else "") + ")", file=out)
    return None


def decision_difference(a, b, seed):
    """the first differing EE-AI decision line of two runs' traces, or None"""
    ta, tb = a / f"trace-{seed}.txt", b / f"trace-{seed}.txt"
    if not ta.exists() or not tb.exists():
        return None
    da, db = sim_oracle.decisions(ta), sim_oracle.decisions(tb)
    k = first_line_difference(da, db)
    if k is None:
        return None
    return f"line {k + 1}: {da[k][:120] if k < len(da) else '(end)'} | {db[k][:120] if k < len(db) else '(end)'}"


def run_dirs(paths):
    """run folders (holding xplat.json), directly or one level down"""
    out = []
    for p in map(pathlib.Path, paths):
        if (p / "xplat.json").exists():
            out.append(p)
        else:
            found = sorted(q for q in p.iterdir() if (q / "xplat.json").exists()) if p.is_dir() else []
            if not found:
                sys.exit(f"{p}: no run (xplat.json) in it or below it")
            out += found
    return out


def compare(a):
    dirs = run_dirs(a.dirs)
    if len(dirs) < 2:
        sys.exit("compare: name at least two runs")
    info = {d: json.loads((d / "xplat.json").read_text()) for d in dirs}
    summary, bad = [], 0
    for x, y in itertools.combinations(dirs, 2):
        ix, iy = info[x], info[y]
        label = f"{ix['platform']} ({x.name}) vs {iy['platform']} ({y.name})"
        print(label)
        for what in ("commit", "data", "game_seconds"):
            if ix.get(what) != iy.get(what):
                print(f"  WARNING: the runs differ in {what}: {ix.get(what)} != {iy.get(what)}")
        if ix.get("dirty") or iy.get("dirty"):
            print("  note: a run was made from a checkout with local changes")
        common = [s for s in ix["seeds"] if s in iy["seeds"]]
        first = None
        for seed in common:
            r = compare_seed(x, y, seed, a.until_ms)
            if r and first is None:
                first = f"seed {seed}: {r}"
        bad += first is not None or not common
        summary.append(f"{label}: " + ("identical" if first is None and common else first or "no common seed"))
    print("\n" + "\n".join(summary))
    print("xplat:", "PASS" if not bad else f"FAIL ({bad} of {len(summary)} pairs differ)")
    return 1 if bad else 0


# ----------------------------------------------------------------------------------------------------------- fetch

def fetch(a):
    sys.path.insert(0, str(HERE))
    import fetch_data  # noqa: E402
    repo = fetch_data.repo()
    run_id = a.run_id
    if not run_id:
        rows = json.loads(subprocess.run(["gh", "run", "list", "-R", repo, "--workflow", WORKFLOW, "--status",
                                          "completed", "--limit", "1", "--json", "databaseId"],
                                         capture_output=True, text=True, check=True).stdout)
        if not rows:
            sys.exit(f"no finished run of {WORKFLOW} in {repo}")
        run_id = str(rows[0]["databaseId"])
    into = pathlib.Path(a.into) if a.into else OUT / f"ci-{run_id}"
    if into.exists():
        shutil.rmtree(into)
    into.mkdir(parents=True)
    r = subprocess.run(["gh", "run", "download", run_id, "-R", repo, "--dir", str(into), "--pattern", "xplat-*"])
    if r.returncode:
        sys.exit("gh run download failed")
    # each artifact xplat-<platform> holds the run folder build/sim_xplat/<platform>
    for art in sorted(into.iterdir()):
        inner = next((p.parent for p in art.rglob("xplat.json")), None)
        if inner is None:
            continue
        dest = into / art.name.removeprefix("xplat-")
        if inner != dest:
            tmp = into / f".{art.name}"
            shutil.move(str(inner), str(tmp))
            shutil.rmtree(art)
            shutil.move(str(tmp), str(dest))
    print(f"run {run_id}: {', '.join(sorted(p.name for p in run_dirs([into])))} in {into}")
    return 0


# -------------------------------------------------------------------------------------------------------- selftest

def selftest():
    line = "CT {} pt={} tick={} ms={} rng=0000abcd oos={} units=10/00000001 ai=00000002 inputs=3\n"
    rows = [line.format(k, 14 * k, 14 * k, 350 * k, "00000000") for k in range(1, 6)]
    checks = []
    with tempfile.TemporaryDirectory() as tmp:
        def make(name, ct_rows, final, trace="x EE-AI a\n"):
            d = pathlib.Path(tmp, name)
            d.mkdir()
            (d / "xplat.json").write_text(json.dumps(dict(platform=name, commit="c", data={}, seeds=[2],
                                                          game_seconds=1)))
            (d / "ct-2.txt").write_text("".join(ct_rows))
            (d / "final-2.txt").write_text(final)
            (d / "trace-2.txt").write_text(trace)
            return d
        a = make("a", rows, "STATE x\nU 1 hp=1\n  raw 00ff\n")
        b = make("b", rows, "STATE x\nU 1 hp=1\n  raw 11ee\n")            # only the raw bytes differ
        c = make("c", rows[:3] + [rows[3].replace("oos=00000000", "oos=0000beef")] + rows[4:], "STATE x\n")
        e = make("e", rows, "STATE x\nU 1 hp=2\n")
        f = make("f", rows, "STATE x\nU 1 hp=1\n", trace="x EE-AI b\n")
        quiet = io.StringIO()
        checks.append(("equal", compare_seed(a, b, 2, out=quiet) is None))
        checks.append(("tick", compare_seed(a, c, 2, out=quiet) == "tick CT 4 (game ms 1400): oos"))
        checks.append(("until", compare_seed(a, c, 2, until_ms=1050, out=quiet) is None))
        checks.append(("final", compare_seed(a, e, 2, out=quiet) == "final state line 2"))
        checks.append(("decision", (compare_seed(a, f, 2, out=quiet) or "").startswith("AI decisions: line 1")))
        checks.append(("dirs", run_dirs([tmp]) == sorted([a, b, c, e, f])))
    for what, ok in checks:
        print(f"selftest {what}: {'ok' if ok else 'FAILED'}")
    return 0 if all(ok for _, ok in checks) else 1


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0], epilog=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--name", help="the run's folder under build/sim_xplat (default: the platform)")
    r.add_argument("--seeds", default="2,3")
    r.add_argument("--game-seconds", type=int, default=2700)
    r.add_argument("--data", default="fetched", help="fetched (the released media), open, or a data root")
    r.add_argument("--exe", help=f"EE-SIM (default {sim.DEFAULT_EXE})")
    r.add_argument("--jobs", type=int, default=2)
    c = sub.add_parser("compare")
    c.add_argument("dirs", nargs="+")
    c.add_argument("--until-ms", type=int, help="compare the ticks up to this game ms only (no final state)")
    f = sub.add_parser("fetch")
    f.add_argument("run_id", nargs="?")
    f.add_argument("--into")
    sub.add_parser("selftest")
    a = ap.parse_args()
    return {"run": run, "compare": compare, "fetch": fetch}.get(a.cmd, lambda _: selftest())(a)


if __name__ == "__main__":
    sys.exit(main())
