"""Play a raid policy from Prehistoric against both seats of an existing Classic bank."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import copper
import pair


def play(args, src, seed, seat):
    out = args.output / (f"{seed}-p{seat}" if seat else str(seed))
    scripts = args.output / (f"p{seat}" if seat else "scripts")
    game = copper.play(args, seed, out, scripts, args.seconds)
    copper.duel.check_seats(copper.duel.ai_scorecard.start_fields(out / "trace"), copper.ENGINES)
    ticks = copper.sim_oracle.tick_lines(out / "ticks")
    if not ticks or copper.sim_oracle.tick_gap(out / "ticks", ticks):
        raise ValueError(f"incomplete checksum trace in {out}")
    # A full-game comparison uses the original uninterrupted checksum trace
    # as its identity. All control ticks must match with the observer enabled.
    baseline = copper.digest(src / "ticks")
    if not seat and copper.digest(out / "ticks") != baseline:
        raise ValueError(f"observer changed gameplay for seed {seed}")
    print(out, game["outcome"], len(ticks), flush=True)
    return dict(seed=seed, candidate=seat, start_ms=0, end_ms=game["game_ms"], sha256=baseline,
                verified_ticks=None if seat else len(ticks), uninterrupted_drift=None,
                players=copper.measures(game, out / "trace", 0))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="output directory for this set of seeds")
    parser.add_argument("banks", nargs="+", type=Path, help="copper.py banks with uninterrupted controls")
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--data", default="open")
    parser.add_argument("--jobs", type=int, default=3)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--observer", type=Path, help="control overlay with passive instrumentation only")
    group.add_argument("--candidate", type=Path, help="single-seat overlay including the same instrumentation")
    parser.add_argument("--name", default="fixes")
    parser.add_argument("--incumbent", type=Path, help="same optional baseline as copper.py")
    args = parser.parse_args()
    if not args.name or Path(args.name).name != args.name or args.name in ("..", "verified"):
        parser.error("choose a fresh directory name")
    args.root, args.exe = args.root.resolve(), args.exe.resolve()
    seeds = {}
    args.seconds = None
    for bank in args.banks:
        config = json.loads((bank / "config.json").read_text())
        args.seconds = args.seconds or config["seconds"]
        if config != copper.configuration(args.exe, args.data, args.seconds, config["seeds"],
                                           incumbent=args.incumbent):
            parser.error("the banks, simulator, data, AI settings and time caps must match")
        for seed in config["seeds"]:
            if seed in seeds:
                parser.error(f"duplicate seed {seed}")
            seeds[seed] = bank / str(seed)
    verified = args.root / "verified"
    if args.observer:
        args.output = verified
        pair.prepare(verified / "scripts", None, common=args.observer)
    else:
        controls = json.loads((verified / "results.json").read_text())
        if {g["seed"]: g["sha256"] for g in controls if g["verified_ticks"]} != {
                seed: copper.digest(src / "ticks") for seed, src in seeds.items()}:
            parser.error("different or unverified controls")
        args.output = args.root / args.name
        for seat, engine in zip(copper.SEATS, copper.duel.ENGINES):
            pair.prepare(args.output / f"p{seat}", args.candidate, engine, common=args.incumbent)

    def run(seed):
        # Both seats reuse the seed's writable stage sequentially.
        return [play(args, seeds[seed], seed, p) for p in (copper.SEATS if args.candidate else (None,))]

    with ThreadPoolExecutor(args.jobs) as pool:
        rows = [r for games in pool.map(run, seeds) for r in games]
    copper.write(args.output / "results.json", rows)


if __name__ == "__main__":
    main()
