"""Play candidate Classic scripts against a frozen Classic, both seats of every map, and score them in one table.

  python3 -I tools/classic_ai/arena.py run  BASE CAND [CAND ...] --seeds 1-8 --minutes 90 [--jobs 10]
  python3 -I tools/classic_ai/arena.py show BASE CAND [CAND ...] --seeds 1-8 --minutes 90

BASE and each CAND are directories of Classic modules (a full copy of data/ai/classic_lua, or an overlay of changed
files; it cannot add a module). Odd seeds start with Standard Low, even ones with Standard High resources. A finished game is kept in
build/sim/arena by the content of both players' scripts, the simulator, the seed and the length, so a rerun is free.
The unit of evidence is the map: both seats of a seed are averaged before anything is counted.
"""
import argparse
import hashlib
import json
import math
import os
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import game_log
import pair
import sim

ROOT = HERE.parents[1]
CACHE = ROOT / "build" / "sim" / "arena"
ENGINES = ("classic_alt", "classic_lua")   # seat 1, seat 2
DATA = ("db", "ai/lib")


def digest(paths):
    h = hashlib.sha256()
    for p in paths:
        h.update(p.name.encode() + b"\0" + p.read_bytes())
    return h.hexdigest()[:12]


def scripts_hash(folder):
    return digest(sorted(folder.rglob("*.lua")))


def world_hash(exe):
    files = [exe]
    for d in DATA:
        files += sorted(p for p in (ROOT / "data" / d).rglob("*") if p.is_file())
    return digest(files)


def game(job):
    """one game: (folder with game.log and report.json, seconds it took; 0 when cached)"""
    out, exe, base, cand, seat, seed, minutes, map_type, difficulty, extra, trace = job
    if (out / "done").exists():
        return out, 0
    started = time.monotonic()
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="arena-") as tmp:
        tmp = Path(tmp)
        pair.prepare(tmp / "scripts", cand if cand != base else None, candidate_engine=ENGINES[seat - 1], common=base)
        stage = sim.stage_tree(sim.data_tree("build/data-root"), tmp / "stage")
        work = tmp / "out"
        work.mkdir()
        flags = ["--seed", str(seed), "--ai", "1", "--map-size", "Small", "--map-type", map_type, "--difficulty",
                 difficulty, "--lobby", f"181=Standard - {'Low' if seed % 2 else 'High'}", "--pt-rate", "44", "--cheats",
                 "none", "--personality", "balanced", "--local-ai", ENGINES[0], "--engine", ENGINES[1],
                 "--game-seconds", str(minutes * 60), "--wall-timeout", "3000", "--sample-seconds", "60",
                 "--game-log", str(work / "game.log"), "--report", str(work / "report.json"), *extra]
        if trace:
            flags += ["--ai-trace", "--trace", str(work / "trace")]
        env = dict(os.environ, EE_AI_SCRIPTS=str(tmp / "scripts"))
        with (work / "log").open("w") as log:
            rc = subprocess.run(["nice", "-n", "10", *sim.command(exe, stage, flags)], env=env, stdout=log,
                                stderr=subprocess.STDOUT).returncode
        text = (work / "log").read_text(errors="replace")
        errors = [s for s in text.splitlines() if "SIM next.error" in s or "budget_exceeded" in s]
        if rc or not (work / "report.json").exists():
            raise RuntimeError(f"seed {seed} seat {seat}: rc {rc}\n" + text[-1500:])
        (work / "errors").write_text("\n".join(errors))
        (work / "done").write_text("")
        out.parent.mkdir(parents=True, exist_ok=True)
        if out.exists():
            shutil.rmtree(out)
        shutil.move(str(work), str(out))
    return out, time.monotonic() - started


def samples(folder):
    """{player: {minute: row}}, {player: {epoch: minute}}, {player: result}"""
    rows, epochs = {1: {}, 2: {}}, {1: {}, 2: {}}
    for line in (folder / "game.log").open(errors="replace"):
        parts = line.split(None, 4)
        if len(parts) < 4 or parts[0] != "EE-GAME" or parts[2] not in ("p1", "p2"):
            continue
        ms, p = int(parts[1]), int(parts[2][1])
        if parts[3] == "epoch":
            epochs[p][int(game_log.kv(parts[4])["to"])] = ms / 60000
        elif parts[3] == "sample" and ms % 60000 < 1500:
            f = game_log.kv(parts[4])
            got = [int(v) for v in f["collected_total"].split("/")]
            stock = [int(v) for v in f["stock"].split("/")]
            rows[p][ms // 60000] = dict(citizens=int(f["citizens"]), army=int(f["army"]), strength=int(f["strength"]),
                                       value=int(f["value"]), got=sum(got), metal=got[3] + got[4], food=got[0],
                                       stock=sum(stock), epoch=int(f["epoch"]), idle=int(f["idle"]),
                                       pop=int(f["pop"]), towers=int(f["towers"]))
    return rows, epochs


def outcome(folder):
    """+1 when seat 1 won, -1 when seat 2 did, 0 when the time ran out"""
    r = json.loads((folder / "report.json").read_text())
    alive = {p["index"]: p["result"] for p in r["players"] if p["index"] in (1, 2)}
    won = [i for i, v in alive.items() if v == 1]
    if len(won) == 1:
        return 1 if won[0] == 1 else -1
    return 0


def share(a, b):
    return 0.5 if a + b <= 0 else a / (a + b)


def score(folder, seat, minutes, marks):
    """the candidate's view of one game"""
    rows, epochs = samples(folder)
    me, you = rows[seat], rows[3 - seat]
    result = outcome(folder) * (1 if seat == 1 else -1)
    out = {"result": result, "end": max(me) if me else 0}
    for m in marks:
        if m in me and m in you:
            for k in ("citizens", "army", "strength", "value", "got", "metal", "stock"):
                out[f"{k}@{m}"] = share(me[m][k], you[m][k])
                out[f"raw_{k}@{m}"] = me[m][k], you[m][k]
        else:   # over before the mark: the winner holds everything
            for k in ("citizens", "army", "strength", "value", "got", "metal"):
                out[f"{k}@{m}"] = 1.0 if result > 0 else 0.0 if result < 0 else 0.5
    out["epochs"] = epochs[seat], epochs[3 - seat]
    out["errors"] = len((folder / "errors").read_text().splitlines())
    # one number a game: the result, or who was ahead in economy, army and age at the cap
    if result:
        out["score"] = 1.0 if result > 0 else 0.0
    else:
        last = max(set(me) & set(you))
        out["score"] = 0.4 * share(me[last]["value"] + me[last]["stock"], you[last]["value"] + you[last]["stock"]) \
            + 0.4 * share(me[last]["strength"], you[last]["strength"]) \
            + 0.2 * share(me[last]["epoch"] + 1, you[last]["epoch"] + 1)
    return out


def seeds_of(text):
    out = []
    for part in text.split(","):
        a, _, b = part.partition("-")
        out += range(int(a), int(b or a) + 1)
    return out


def line(name, games, marks):
    """games: {seed: [score, score]}"""
    flat = [g for pair_ in games.values() for g in pair_]
    w = sum(g["result"] > 0 for g in flat)
    lo = sum(g["result"] < 0 for g in flat)
    maps = [statistics.mean(g["score"] for g in pair_) for pair_ in games.values()]
    mean = statistics.mean(maps)
    se = statistics.stdev(maps) / math.sqrt(len(maps)) if len(maps) > 1 else 0
    text = f"{name:<22} maps {len(maps):>3}  W{w:>3} L{lo:>3} open{len(flat) - w - lo:>3}  score {mean:.3f}±{se:.3f}"
    for m in marks:
        text += f" | {m}':"
        for k, label in (("citizens", "cit"), ("got", "inc"), ("metal", "met"), ("strength", "str"), ("value", "val")):
            text += f" {label} {statistics.mean(g[f'{k}@{m}'] for g in flat) * 100:.0f}"
    errors = sum(g["errors"] for g in flat)
    return text + (f"  LUA ERRORS {errors}" if errors else "")


def epoch_line(games):
    flat = [g for pair_ in games.values() for g in pair_]
    text = "    age minutes (candidate/base, reached):"
    for e in range(1, 12):
        a = [g["epochs"][0][e] for g in flat if e in g["epochs"][0]]
        b = [g["epochs"][1][e] for g in flat if e in g["epochs"][1]]
        if a or b:
            text += f" {e}: {statistics.median(a) if a else 0:.1f}/{statistics.median(b) if b else 0:.1f} ({len(a)}/{len(b)})"
    return text


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("mode", choices=("run", "show"))
    ap.add_argument("base", type=Path)
    ap.add_argument("cands", type=Path, nargs="+")
    ap.add_argument("--seeds", required=True)
    ap.add_argument("--minutes", type=int, default=90)
    ap.add_argument("--marks", default="")
    ap.add_argument("--map-type", default="Continental")
    ap.add_argument("--difficulty", default="Medium")
    ap.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 1) - 2), help="games at once")
    ap.add_argument("--exe", type=Path, default=ROOT / "build/game/ee-sim")
    ap.add_argument("--trace", action="store_true", help="also keep the AI trace (its own cache entry)")
    ap.add_argument("--sim-arg", action="append", default=[], help="an option passed to EE-SIM as it is")
    a = ap.parse_args()
    marks = [int(m) for m in a.marks.split(",") if m] or [m for m in (30, 60, 90, 120, 150) if m <= a.minutes]
    exe, seeds = a.exe.resolve(), seeds_of(a.seeds)
    base = a.base.resolve()
    world, base_hash = world_hash(exe), scripts_hash(base)
    jobs, where = [], {}
    for cand in a.cands:
        cand = cand.resolve()
        key = hashlib.sha256(repr((world, a.map_type, a.difficulty, a.minutes, a.trace, a.sim_arg)).encode()).hexdigest()[:10]
        for seed in seeds:
            for seat in (1, 2):
                out = CACHE / f"{key}-{base_hash}-{scripts_hash(cand)}" / f"{seed}-{seat}"
                where[cand, seed, seat] = out
                jobs.append((out, exe, base, cand, seat, seed, a.minutes, a.map_type, a.difficulty, a.sim_arg, a.trace))
    failed = []
    if a.mode == "run":
        jobs.sort(key=lambda j: j[5])   # every candidate's first maps first
        with ThreadPoolExecutor(a.jobs) as pool:
            futures = {pool.submit(game, j): j for j in jobs}
            for f in as_completed(futures):
                try:
                    f.result()
                except Exception as err:   # noqa: BLE001 - reported below, the other games go on
                    failed.append(str(err))
    for cand in a.cands:
        cand = cand.resolve()
        games = {}
        for seed in seeds:
            done = [where[cand, seed, s] for s in (1, 2)]
            if all((d / "done").exists() for d in done):
                games[seed] = [score(d, s, a.minutes, marks) for s, d in zip((1, 2), done)]
        if games:
            print(line(cand.name if cand.name != "classic_lua" else cand.parent.name, games, marks))
            print(epoch_line(games))
    for f in failed[:5]:
        print("FAILED", f)
    if failed:
        print(f"{len(failed)} games failed")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
