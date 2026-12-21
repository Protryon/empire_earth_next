"""Collect Prehistoric Classic duels and branch both policies from first Copper."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import duel
import pair
import sim
import sim_oracle

ENGINES = ",".join(duel.ENGINES)
SEATS = (2, 3)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, obj):
    path.write_text(json.dumps(obj, indent=2) + "\n")


def configuration(exe, data, seconds, seeds, *, incumbent=None):
    config = dict(exe=digest(exe), overlay=sim.overlay_hash(sim.data_tree(data)), seconds=seconds, seeds=seeds)
    if incumbent is not None:
        config["incumbent"] = pair.fingerprint(incumbent)
    # Unlike the replacement script directory, these switches survive into every child.
    names = ("EE_AI_EXP", "EE_AI_PERSONALITY", "EE_AI_CHEATS", "EE_AI_DEMAND", "EE_AI_TEST_SPAWN",
             "EE_AI_NEXT_SCRIPT", "EE_AI_BINDING_TRACE", "EE_AI_SAVE_CHECK")
    switches = {k: os.environ[k] for k in names if os.environ.get(k)}
    if switches:
        config["switches"] = switches
    return config


def game_env(scripts):
    env = dict(os.environ, EE_AI_SCRIPTS=str(scripts))
    env.pop("TYPESAFE_API_KEY", None)
    return env


def play(args, seed, out, scripts, cap, save=None, *, stage=None, save_at=None, start_epoch=None,
         difficulty="Hard"):
    out.mkdir(parents=True)
    # Separate simultaneous experiments even if two banks have the same directory name.
    if stage is None:
        slot = hashlib.sha256(str(out.parent).encode()).hexdigest()[:16]
        stage = sim.prepare(args.data, f"copper-{slot}-{seed}")
    flags = ["--seed", str(seed), "--ai", "2", "--map-size", "Small", "--map-type", "Continental",
             "--difficulty", difficulty, "--cheats", "none", "--engine", ENGINES, "--game-seconds", str(cap),
             "--wall-timeout", "1800", "--sample-seconds", "60", "--ai-trace", "--trace", str(out / "trace"),
             "--checksum-trace", str(out / "ticks"), "--report", str(out / "report.json")]
    if save is not None:
        flags += ["--load-save", str(save)]
    elif start_epoch is not None:
        flags += ["--lobby", f"183=#{start_epoch}"]
    else:
        flags += ["--save-copper", str(out / "copper.sav")]
    if save_at is not None:
        if save is None and start_epoch is None:
            raise ValueError("a timed save requires a checkpoint or a designated starting age")
        flags += ["--save-at", f"{save_at}={out / 'checkpoint.sav'}"]
    with (out / "log").open("w") as log:
        subprocess.run(sim.command(args.exe, stage, flags), env=game_env(scripts),
                       stdout=log, stderr=subprocess.STDOUT, check=True, timeout=1900)
    return read_result(out)


def read_result(out):
    report = json.loads((out / "report.json").read_text())
    if report["exit_code"] or "SIM next.error" in (out / "log").read_text(errors="replace"):
        raise ValueError(f"failed simulation or Lua errors in {out}")
    return report


def capture(args, seed):
    out = args.root / str(seed)
    report = play(args, seed, out, args.root / "control", args.seconds)
    duel.check_seats(duel.ai_scorecard.start_fields(out / "trace"), ENGINES)
    epochs = [report["epoch_ms"][str(p)] for p in SEATS]
    if any(len(t) > 1 and t[1] <= t[0] for t in epochs):
        raise ValueError(f"expected a Prehistoric start in {out}")
    copper = min((t[2] for t in epochs if len(t) > 2), default=None)
    row = dict(seed=seed, copper_ms=copper)
    if copper is not None:
        if f"SAVE 0 requested at game ms {copper} " not in (out / "log").read_text():
            raise ValueError(f"missed Copper in {out}")
        row["sha256"] = digest(out / "copper.sav")
    print(row, flush=True)
    return row


def check_load(src, out, copper, *, seats=SEATS, engines=duel.ENGINES):
    expected = {str(p): e for p, e in zip(seats, engines, strict=True)}
    with (out / "ticks").open() as stream:
        header = stream.readline()
    if not header.startswith("LOADED ") or f" ms={copper} " not in header:
        raise ValueError(f"wrong checkpoint time in {out}")
    with (src / "trace").open(errors="replace") as stream:
        saved = {p: state for line in stream for p, state in re.findall(
            rf" {copper} p(\d+) next next.save (bytes=\d+ memory=\d+ hash=\w+)", line)}
    with (out / "trace").open(errors="replace") as stream:
        loaded = {p: (state, script) for line in stream for p, state, script in re.findall(
            r" p(\d+) next next.load (bytes=\d+ memory=\d+ hash=\w+) script=(\w+)\.main ", line)}
    if saved.keys() != expected.keys() or loaded != {p: (saved[p], e) for p, e in expected.items()}:
        raise ValueError(f"wrong scripts or AI memory in {out}")


def compare(src, out, *, allow_drift=False, trial_end_ms=None):
    traces = []
    for path in (src / "ticks", out / "ticks"):
        lines = sim_oracle.tick_lines(path)
        if not lines or sim_oracle.tick_gap(path, lines):
            raise ValueError(f"incomplete ticks in {path}")
        traces.append(lines)
    if trial_end_ms is not None:
        if not allow_drift:
            raise ValueError("checkpoint verification requires the complete trace")
        # A short experiment can match every tick it plays. Keep checking
        # the last one against the control, even if the trial trace is short.
        traces[0] = [line for line in traces[0] if int(line[1]["ms"]) <= trial_end_ms]
    status, detail = sim_oracle.load_difference(*traces)
    if status == "differs" and allow_drift:
        _, index, fields = detail
        return dict(equal_ticks=index, fields=fields)
    if status != "ok":
        raise ValueError(f"replay {out} {status} {detail}")
    return detail[1]


def measures(report, trace, start):
    winner = duel.classic_review.decisive_winner(report)
    seats = {}
    for p in SEATS:
        player = next(row for row in report["players"] if row["index"] == p)
        times = report["epoch_ms"][str(p)]
        bronze = times[3] if len(times) > 3 else None
        seats[p] = dict(bronze_ms=bronze, to_bronze_ms=None if bronze is None else bronze - start,
                        citizens=player["citizens"], economy=player["value"] + sum(player["resources"].values()),
                        army=player["army"], strength=player["strength"], towers=player["towers"],
                        raids=0, pushes=0, lost_citizens=0, lost_buildings=0,
                        result="cap" if winner is None else "win" if winner == p else "loss")
    with trace.open(errors="replace") as lines:
        for line in lines:
            event = re.match(r"debugstring EE-AI (\d+) p([23]) (.*)", line)
            if not event or int(event[1]) < start:
                continue
            seat = seats[int(event[2])]
            loss = re.match(r"cp losses citizens=(\d+) buildings=(\d+)", event[3])
            if loss:
                seat["lost_citizens"] += int(loss[1])
                seat["lost_buildings"] += int(loss[2])
            seat["raids"] += " army.raid sent=" in event[3]
            seat["pushes"] += " army.push sent=" in event[3]
    return seats


def resume(args, row, seat=None):
    seed, copper = row["seed"], row["copper_ms"]
    src = args.root / str(seed)
    save = src / "copper.sav"
    if digest(save) != row["sha256"]:
        raise ValueError(f"checkpoint changed in {src}")
    scripts = args.output / f"p{seat}" if seat else args.root / "control"
    out = args.output / f"{seed}-p{seat}" if seat else args.output / str(seed)
    report = play(args, seed, out, scripts, args.seconds, save)
    return assess(args, row, seat, out, report)


def assess(args, row, seat, out, report, rerun=play):
    seed, copper = row["seed"], row["copper_ms"]
    src = args.root / str(seed)
    check_load(src, out, copper)
    ticks = None if seat else compare(src, out, allow_drift=True)
    drift = None
    if isinstance(ticks, dict):
        drift = ticks
        print(seed, "differs from uninterrupted game", drift, flush=True)
        repeat = args.root / "repeat" / str(seed)
        rerun(args, seed, repeat, args.root / "control", args.seconds, src / "copper.sav")
        check_load(src, repeat, copper)
        # Both restarts must match from their first tick, without shifting the comparison.
        if digest(out / "ticks") != digest(repeat / "ticks"):
            raise ValueError(f"non-deterministic reload for seed {seed}")
        ticks = compare(out, repeat)
    print(out, report["outcome"], ticks, flush=True)
    return dict(seed=seed, candidate=seat, start_ms=copper, end_ms=report["game_ms"], verified_ticks=ticks,
                sha256=row["sha256"], uninterrupted_drift=drift,
                players=measures(report, out / "trace", copper))


def summarize(results):
    """One comparison per seed and player. A cap is never a win."""
    players = []
    for game in results:
        seat = game["candidate"]
        players.append((game["players"][seat], game["players"][5 - seat]))
    both = [(a["bronze_ms"] - b["bronze_ms"]) / 60000 for a, b in players
            if a["bronze_ms"] is not None and b["bronze_ms"] is not None]
    return dict(seeds=len({g["seed"] for g in results}), games=len(results),
                reached=[sum(p["bronze_ms"] is not None for p in side) for side in zip(*players)],
                both_reached=len(both), median_bronze_gap_minutes=statistics.median(both) if both else None,
                outcomes={k: sum(a["result"] == k for a, _ in players) for k in ("win", "loss", "cap")},
                mean_gap={k: statistics.mean(a[k] - b[k] for a, b in players)
                          for k in ("economy", "citizens", "towers", "army", "strength", "lost_citizens",
                                    "lost_buildings", "raids", "pushes")})


def experiment(args, pool, config):
    bank = json.loads((args.root / "bank.json").read_text())
    if config != json.loads((args.root / "config.json").read_text()) or [r["seed"] for r in bank] != args.seeds:
        raise ValueError("bank settings, executable or checkout changed")
    missing = [r["seed"] for r in bank if r["copper_ms"] is None]
    if missing:
        raise ValueError(f"no Copper checkpoint for seeds {missing}")
    args.output = args.root / ("verified" if not args.candidate else args.name)
    if args.candidate:
        verified = args.root / "verified/results.json"
        if not verified.is_file():
            raise ValueError("verify the bank before testing candidates")
        checks = json.loads(verified.read_text())
        if [(v["seed"], v["sha256"]) for v in checks if v["verified_ticks"]] != [
                (r["seed"], r["sha256"]) for r in bank]:
            raise ValueError("checkpoint verification does not cover this bank")
    args.output.mkdir()
    if args.candidate:
        for seat, engine in zip(SEATS, duel.ENGINES):
            pair.prepare(args.output / f"p{seat}", args.candidate, engine, common=args.incumbent)

    # A worker owns the seed's writable stage through both seat assignments.
    def run_seed(row):
        return [resume(args, row, p) for p in (SEATS if args.candidate else (None,))]

    results = [game for games in pool.map(run_seed, bank) for game in games]
    if args.candidate:
        summary = summarize(results)
        # Each candidate plays both sides of the same save. Match it to its own seat in the A/A replay.
        controls = {v["seed"]: v for v in checks}
        for label, drifted in (("exact", False), ("reload_only", True)):
            subset = [g for g in results if bool(controls[g["seed"]]["uninterrupted_drift"]) == drifted]
            if subset:
                summary[label] = summarize(subset)
                summary[label]["seed_ids"] = sorted({g["seed"] for g in subset})
        matched = [(game["players"][game["candidate"]],
                    controls[game["seed"]]["players"][str(game["candidate"])]) for game in results]
        summary["vs_unchanged_seat"] = dict(
            gained_bronze=sum(a["bronze_ms"] is not None and b["bronze_ms"] is None for a, b in matched),
            missed_bronze=sum(a["bronze_ms"] is None and b["bronze_ms"] is not None for a, b in matched),
            mean_gap={k: statistics.mean(a[k] - b[k] for a, b in matched) for k in summary["mean_gap"]})
        write(args.output / "summary.json", summary)
        print(summary)
    write(args.output / "results.json", results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--jobs", type=int, default=16)
    parser.add_argument("--seconds", type=int, default=5400)
    parser.add_argument("--seeds", type=int, nargs="+", default=list(range(16, 32)))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--verify", action="store_true")
    mode.add_argument("--candidate", type=Path)
    parser.add_argument("--name")
    parser.add_argument("--incumbent", type=Path, help="optional baseline modules for both seats")
    args = parser.parse_args()
    if args.candidate and (not args.name or Path(args.name).name != args.name or args.name == ".."):
        parser.error("--candidate requires --name and a fresh directory name")
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("duplicate seeds")
    args.root = args.root.resolve()
    args.exe = args.exe.resolve()
    with ThreadPoolExecutor(args.jobs) as pool:
        config = configuration(args.exe, args.data, args.seconds, args.seeds, incumbent=args.incumbent)
        if args.verify or args.candidate:
            return experiment(args, pool, config)
        args.root.mkdir(parents=True)
        pair.prepare(args.root / "control", None, common=args.incumbent)
        write(args.root / "config.json", config)
        rows = list(pool.map(lambda seed: capture(args, seed), args.seeds))
        write(args.root / "bank.json", rows)


if __name__ == "__main__":
    main()
