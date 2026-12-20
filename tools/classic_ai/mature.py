"""Build timed checkpoints for a chosen difficulty and starting epoch, then verify both seats."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import conversion
import screen
import copper

AGES = {"prehistoric": 0, "industrial": 8, "ww2": 10, "digital": 12, "space": 14}
DIFFICULTIES = {"Easy": "0", "Medium": "1", "Hard": "2"}


def check_start(trace, difficulty):
    starts = copper.duel.ai_scorecard.start_fields(trace)
    copper.duel.check_seats(starts, copper.ENGINES)
    if starts["2"]["difficulty"] != DIFFICULTIES[difficulty]:
        raise ValueError(f"expected {difficulty} difficulty in {trace}")


def census(folder, report, epoch, requested):
    times = re.findall(r"SAVE 0 requested at game ms (\d+) ", (folder / "log").read_text())
    if len(times) != 1 or not requested <= int(times[0]) < requested + 2000:
        raise ValueError(f"missing or late checkpoint in {folder}")
    at = int(times[0])
    frames = report["samples"]
    initial = conversion.players(frames[0])
    if any(p["epoch"] != epoch for p in initial.values()):
        raise ValueError(f"wrong starting epoch in {folder}")
    sample = next((s for s in frames if s["game_ms"] == at), None)
    if not sample:
        raise ValueError(f"missing census at checkpoint in {folder}")
    with (folder / "trace").open() as f:
        workers = conversion.worker_samples(f, [at])[at]
    if workers.keys() != set(copper.SEATS):
        raise ValueError(f"missing worker counts in {folder}")
    sides = {}
    for seat, p in conversion.players(sample).items():
        sides[seat] = {k: p[k] for k in ("epoch", "strength", "citizens", "buildings", "army", "naval", "air")}
        sides[seat].update(workers[seat], economy=conversion.economy(p))
    return at, sides


def verify(args, seed, stage):
    """Require an exact continuation, including the sequence of successful orders."""
    src = args.root / str(seed)
    original = copper.play(args, seed, src, args.root / "control", args.seconds, stage=stage,
                           start_epoch=AGES[args.age], save_at=args.minute * 60000, difficulty=args.difficulty)
    check_start(src / "trace", args.difficulty)
    if original["outcome"] == "game-end" and original["game_ms"] < args.minute * 60000:
        print(f"{seed} ended before the checkpoint", flush=True)
        return dict(seed=seed, ended=True), None
    at, sides = census(src, original, AGES[args.age], args.minute * 60000)
    path = src / "checkpoint.sav"
    out = args.root / "verified" / str(seed)
    data = copper.play(args, seed, out, args.root / "control", args.seconds, path, stage=stage,
                       difficulty=args.difficulty)
    return assess(src, out, seed, original, data, at, sides)


def assess(src, out, seed, original, data, at, sides):
    """Retain the uninterrupted census even if we cannot use the save for trials."""
    path = src / "checkpoint.sav"
    sha = copper.digest(path)
    # The label is descriptive. Keep weak and collapsed economies in the census.
    mature = all(p["land_workers"] >= 60 for p in sides.values())
    row = dict(seed=seed, start_ms=at, sha256=sha, players=sides, mature=mature)
    try:
        copper.check_load(src, out, at)
        ticks = len(screen.complete_ticks(src, original["game_ms"]))
        verified = screen.check_prefix(src, out, ticks, data["game_ms"], after=at)
        if data["game_ms"] != original["game_ms"] or data["outcome"] != original["outcome"]:
            raise ValueError(f"changed game end for {seed}")
    except ValueError as error:
        print(seed, "rejected", str(error), flush=True)
        return dict(row, rejected=str(error)), None
    result = dict(seed=seed, start_ms=at, end_ms=data["game_ms"], sha256=sha, verified_ticks=verified,
                  candidate=None, players=copper.measures(data, out / "trace", at))
    copper.write(out / "score.json", result)
    print(seed, "verified", verified, "ticks", "mature" if mature else "underdeveloped", sides, flush=True)
    return row, result


def publish(root, games):
    """Keep every seed in the audit. Never publish a partially verified bank."""
    audit = [dict(row, verified_ticks=result["verified_ticks"] if result else None)
             for row, result in games]
    copper.write(root / "audit.json", audit)
    failed = [row["seed"] for row in audit if not row.get("ended") and not row["verified_ticks"]]
    if failed:
        raise ValueError(f"rejected continuations for seeds {failed}, see {root / 'audit.json'}")
    copper.write(root / "bank.json", [r for r, _ in games])
    (root / "verified").mkdir(exist_ok=True)
    copper.write(root / "verified/results.json", [v for _, v in games if v])


def trial(args, row, stage):
    seed, at = row["seed"], row["start_ms"]
    src = args.root / str(seed)
    save = src / "checkpoint.sav"
    if copper.digest(save) != row["sha256"]:
        raise ValueError(f"changed checkpoint for {seed}")
    results = []
    for seat in copper.SEATS:
        out = args.output / f"{seed}-p{seat}"
        data = copper.play(args, seed, out, args.output / f"p{seat}", args.seconds, save, stage=stage,
                           difficulty=args.difficulty)
        copper.check_load(src, out, at)
        screen.complete_ticks(out, data["game_ms"])
        result = dict(seed=seed, start_ms=at, end_ms=data["game_ms"], sha256=row["sha256"], verified_ticks=None,
                      candidate=seat, players=copper.measures(data, out / "trace", at))
        copper.write(out / "score.json", result)
        results.append(result)
    return results


def run(args):
    config = dict(copper.configuration(args.exe, args.data, args.seconds, args.seeds),
                  age=args.age, minute=args.minute)
    # Existing banks always used Hard. Retain their original configuration.
    if args.difficulty != "Hard":
        config["difficulty"] = args.difficulty
    if args.candidate:
        if config != json.loads((args.root / "config.json").read_text()):
            raise ValueError("different era, difficulty, seeds, window, executable or game data")
        bank = json.loads((args.root / "bank.json").read_text())
        rows = [r for r in bank if not r.get("ended")]
        checks = json.loads((args.root / "verified/results.json").read_text())
        if not rows or [(v["seed"], v["sha256"]) for v in checks if v["verified_ticks"]] != [
                (r["seed"], r["sha256"]) for r in rows]:
            raise ValueError("incomplete verified continuations")
        args.output = args.root / args.name
        args.output.mkdir()
        for seat, engine in zip(copper.SEATS, copper.duel.ENGINES):
            screen.pair.prepare(args.output / f"p{seat}", args.candidate, engine)
    else:
        args.root.mkdir(parents=True)
        screen.pair.prepare(args.root / "control", None)
        copper.write(args.root / "config.json", config)
        rows = [dict(seed=s) for s in args.seeds]

    tree = screen.sim.data_tree(args.data)
    def play(row):
        with tempfile.TemporaryDirectory(dir=screen.sim.STAGES, prefix="era-") as tmp:
            stage = screen.sim.stage_tree(tree, Path(tmp) / "stage")
            if args.candidate:
                return trial(args, row, stage)
            return verify(args, row["seed"], stage)

    screen.sim.STAGES.mkdir(exist_ok=True, parents=True)
    with ThreadPoolExecutor(args.jobs) as pool:
        games = list(pool.map(play, rows))
    if args.candidate:
        copper.write(args.output / "results.json", [g for pair in games for g in pair])
        screen.paired_report(args.root, args.name)
    else:
        publish(args.root, games)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--age", choices=AGES, required=True)
    parser.add_argument("--difficulty", choices=DIFFICULTIES, default="Hard")
    parser.add_argument("--minute", type=int, default=60)
    parser.add_argument("--minutes", type=int, default=15, help="game minutes after the save")
    parser.add_argument("--seeds", type=int, nargs="+", default=[35, 38])
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--candidate", metavar="NAME=DIR")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or min(args.minute, args.minutes, args.jobs) <= 0:
        parser.error("need distinct seeds and positive minutes and jobs")
    if args.candidate:
        [(args.name, args.candidate)] = screen.candidates([args.candidate]).items()
    args.root, args.exe = args.root.resolve(), args.exe.resolve()
    args.seconds = 60 * (args.minute + args.minutes)
    run(args)


if __name__ == "__main__":
    main()
