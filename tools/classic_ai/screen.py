"""Short paired Classic trials on a subset of a verified Prehistoric-to-Copper bank."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper
import pair
import pilot_metrics
import tech_audit
import scorecard
import sim
import sim_oracle
from overnight import report


def selection(bank, verified, seeds, minutes, seconds):
    """The bank limit is absolute. The requested exposure starts at each first Copper."""
    rows = {r["seed"]: r for r in bank}
    controls = {v["seed"]: v for v in verified}
    if len(rows) != len(bank) or len(controls) != len(verified):
        raise ValueError("duplicate seeds in the bank or controls")
    if not seeds or len(set(seeds)) != len(seeds) or minutes <= 0:
        raise ValueError("supply distinct seeds and a positive number of minutes")
    selected = []
    for seed in seeds:
        row, v = rows.get(seed), controls.get(seed)
        if not row or row["copper_ms"] is None or not v or v["candidate"] is not None or not v["verified_ticks"]:
            raise ValueError(f"missing verified Copper save for {seed}")
        if (row["sha256"], row["copper_ms"]) != (v["sha256"], v["start_ms"]):
            raise ValueError(f"wrong control for {seed}")
        cap = (row["copper_ms"] + 999) // 1000 + minutes * 60
        if cap > seconds:
            raise ValueError(f"{seed} needs a bank of at least {cap} seconds for this window")
        selected.append(dict(row, cap=cap, ticks=v["verified_ticks"]))
    return selected


def complete_ticks(folder, end):
    ticks = sim_oracle.tick_lines(folder / "ticks")
    if not ticks or sim_oracle.tick_gap(folder, ticks) or ticks[-1][1].get("ms") != str(end):
        raise ValueError(f"incomplete replay in {folder}")
    return ticks


def check_prefix(original, short, expected, end):
    """Both start from the same save. Require exact alignment, including the first tick."""
    full = sim_oracle.tick_lines(original / "ticks")
    prefix = complete_ticks(short, end)
    if len(full) != expected or sim_oracle.tick_gap(original, full):
        raise ValueError(f"incomplete verified replay in {original}")
    if prefix != full[:len(prefix)]:
        raise ValueError(f"short control differs from verified replay in {short}")
    return len(prefix)


def candidates(specs):
    paths = {}
    for spec in specs:
        name, sep, path = spec.partition("=")
        if (not sep or not re.fullmatch(r"[A-Za-z0-9_-]+", name) or name == "verified"
                or name in paths or not path):
            raise ValueError(f"expected a unique NAME=DIR, got {spec!r}")
        paths[name] = Path(path)
    return paths


def check_bank(args):
    config = json.loads((args.root / "config.json").read_text())
    bank = json.loads((args.root / "bank.json").read_text())
    if config != copper.configuration(args.exe, args.data, config["seconds"], [row["seed"] for row in bank]):
        raise ValueError("bank settings, executable or checkout changed")
    verified = json.loads((args.root / "verified/results.json").read_text())
    seeds = args.seeds or config["seeds"][:2]
    rows = selection(bank, verified, seeds, args.minutes, config["seconds"])
    for row in rows:
        if copper.digest(args.root / str(row["seed"]) / "copper.sav") != row["sha256"]:
            raise ValueError(f"checkpoint changed for {row['seed']}")
    return rows


def extension(base, key, minutes, names):
    """Reuse a completed window only for the same bank, duration and exact scripts."""
    if not key:
        return None
    if not re.fullmatch(rf"{minutes}m-\d+(?:-\d+)*", key) or key == base.name:
        raise ValueError("--extend needs another window in this bank with the same duration")
    previous = base.parent / key
    if not (previous / "verified/results.json").is_file():
        raise ValueError(f"missing completed controls in {previous}")
    for name in names:
        if not (previous / name).exists():
            continue
        if not (previous / name / "results.json").is_file():
            raise ValueError(f"unfinished policy in {previous / name}")
        for seat in copper.SEATS:
            path = Path(name) / f"p{seat}" / "sources.json"
            if (previous / path).read_bytes() != (base / path).read_bytes():
                raise ValueError(f"changed scripts for {name}, use a fresh name")
    return previous


def replay(args, base, job, stage, previous=None):
    row, policy, seat = job
    seed = row["seed"]
    source = args.root / str(seed)
    out = base / policy / (f"{seed}-p{seat}" if seat else str(seed))
    scripts = base / policy / f"p{seat}" if seat else args.root / "control"
    if previous and not out.exists():
        saved = previous / policy / out.name
        if (saved / "score.json").is_file():
            shutil.copytree(saved, out)
    cached = (out / "score.json").is_file()
    if cached:
        result = copper.read_result(out)
    else:
        result = copper.play(args, seed, out, scripts, row["cap"], source / "copper.sav", stage=stage())
    copper.check_load(source, out, row["copper_ms"])
    if result["outcome"] == "time-cap":
        if not 0 <= result["game_ms"] - row["cap"] * 1000 < 1000:
            raise ValueError(f"unexpected cap in {out}")
    elif result["outcome"] != "game-end":
        raise ValueError(f"unexpected game outcome in {out}")
    if seat:
        complete_ticks(out, result["game_ms"])
        ticks = None
    else:
        ticks = check_prefix(args.root / "verified" / str(seed), out, row["ticks"], result["game_ms"])
    players = copper.measures(result, out / "trace", row["copper_ms"])
    game = dict(seed=seed, candidate=seat, start_ms=row["copper_ms"], end_ms=result["game_ms"],
                verified_ticks=ticks, sha256=row["sha256"], players={str(p): v for p, v in players.items()})
    if cached:
        if json.loads((out / "score.json").read_text()) != game:
            raise ValueError(f"inconsistent cached score in {out}")
    else:
        copper.write(out / "score.json", game)
    print(policy, out.name, result["outcome"], ticks or "", "reused" if cached else "played", flush=True)
    return game


def paired_report(base, name):
    folders = [base / "verified", base / name]
    prices = scorecard.exchange.prices()
    tree = tech_audit.read_tree()
    deposits = "deposits" in re.split("[,+]", os.environ.get("EE_AI_EXP", ""))
    rows = []
    for seed, seat, games, end in scorecard.exchange.matched(folders):
        for folder, path, game in zip(folders, [str(seed), f"{seed}-p{seat}"], games):
            row = scorecard.position(folder, path, game, seat, end, prices)
            with (folder / path / "trace").open(errors="replace") as stream:
                row.update(pilot_metrics.inspect(stream, seat, game["start_ms"], end, tree, deposits))
            if game["candidate"] is None:
                baseline = row["net_advantage"]
            row["change_vs_control"] = row["net_advantage"] - baseline
            rows.append(row)
    summary = report.summarize(rows)
    for key in pilot_metrics.ORDERS + (pilot_metrics.DEPOSITS if deposits else ()):
        summary[key + "_control"] = sum(r[key] for r in rows[::2])
        summary[key] = sum(r[key] for r in rows[1::2])
    report.write(base / name / "positions.csv", rows)
    report.write(base / name / "summary.csv", [summary])
    print(name, " ".join(f"{k}={summary[k]}" for k in (
        "positions", "changed", "wins", "losses", "caps", "bronze", "paired_bronze", "bronze_seconds_diff",
        "lost_citizens_diff", "income_diff", "strength_diff", "net_advantage_diff")), flush=True)


def screen(args):
    start = time.monotonic()
    trials = candidates(args.candidate)
    rows = check_bank(args)
    key = f"{args.minutes}m-" + "-".join(str(r["seed"]) for r in rows)
    base = args.root / "screen" / key
    print(base, flush=True)
    (base / "verified").mkdir(parents=True, exist_ok=True)
    for name in trials:
        if (base / name).exists():
            raise ValueError(f"choose a fresh candidate name, {base / name} already exists")
    for name, path in trials.items():
        for seat, engine in zip(copper.SEATS, copper.duel.ENGINES):
            pair.prepare(base / name / f"p{seat}", path, engine)
    previous = extension(base, args.extend, args.minutes, trials)
    if previous:
        print("Reusing matching games from", previous, flush=True)
    # One writable data tree per worker, even when both seats of a seed run simultaneously.
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    local = threading.local()
    tree = sim.data_tree(args.data)
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="screen-") as pool_root:
        def stage():
            if not hasattr(local, "path"):
                local.path = sim.stage_tree(tree, Path(pool_root) / threading.current_thread().name)
            return local.path

        jobs = [(r, "verified", None) for r in rows]
        jobs.extend((r, name, seat) for r in rows for seat in copper.SEATS for name in trials)
        results = {"verified": [], **{name: [] for name in trials}}
        with ThreadPoolExecutor(args.jobs) as pool:
            for (_, name, _), game in zip(jobs, pool.map(lambda job: replay(args, base, job, stage, previous), jobs)):
                results[name].append(game)
    for name, games in results.items():
        copper.write(base / name / "results.json", games)
    for name in trials:
        paired_report(base, name)
    print(f"Screen completed in {time.monotonic() - start:.1f}s", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="verified copper.py bank")
    parser.add_argument("--candidate", action="append", required=True, metavar="NAME=DIR",
                        help="replacement Lua modules, repeat for concurrent policies")
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--minutes", type=int, default=20, help="minutes after first Copper (default 20)")
    parser.add_argument("--seeds", type=int, nargs="+", help="default to the first two verified seeds")
    parser.add_argument("--extend", metavar="WINDOW", help="reuse completed games at the same duration, e.g. 45m-54-57")
    parser.add_argument("--jobs", type=int, default=16)
    args = parser.parse_args()
    if args.jobs <= 0:
        parser.error("--jobs must be positive")
    args.root, args.exe = args.root.resolve(), args.exe.resolve()
    try:
        screen(args)
    except ValueError as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
