"""Compare responses to a blocked mine from the same first-Copper snapshot."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import copper
import exchange
import pair
import scorecard
from raids import metrics

POLICIES = ("initial", "direct", "advance", "assault", "siege")
FIELDS = ("seed", "seat", "policy", "cutoff_ms", "end_ms", "result", "raids", "response_raids",
          "counter_raids", "counter_first_refused", "counter_attackers", "counter_hits",
          "counter_damage", "counter_cleared", "raid_worker_kills", "gold_tower_deaths",
          "tower_citizen", "land_tower_deaths", "lost_citizens", "enemy_lost_citizens",
          "gold_income", "income", "enemy_income", "military_exchange", "net_advantage")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("overlays", type=Path, help="prepare.py output with --fixes")
    parser.add_argument("--seed", type=int, default=30)
    parser.add_argument("--seat", type=int, choices=copper.SEATS, default=2)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--data", default="open")
    parser.add_argument("--seconds", type=int, default=5400)
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    args.root, args.exe = args.root.resolve(), args.exe.resolve()
    incumbent = args.overlays / "incumbent/classic_lua"
    engine = copper.duel.ENGINES[copper.SEATS.index(args.seat)]

    def stage(folder, name):
        pair.prepare(folder, args.overlays / name / "classic_lua", engine, common=incumbent)

    # All branches have learned the same routes. Only the response changes.
    stage(args.root / "control", "hold")
    row = copper.capture(args, args.seed)
    if row["copper_ms"] is None:
        parser.error("no Copper checkpoint")
    args.output = args.root / "hold"
    reference = copper.resume(args, row)
    if reference["uninterrupted_drift"]:
        raise ValueError("hold replay changed gameplay")
    copper.write(args.root / "checkpoint.json", dict(row, verified_ticks=reference["verified_ticks"]))

    def run(name):
        trial = argparse.Namespace(**vars(args))
        trial.output = args.root / name
        stage(trial.output / f"p{args.seat}", name)
        result = copper.resume(trial, row, args.seat)
        dest = trial.output / f"{args.seed}-p{args.seat}"
        copper.compare(args.root / str(args.seed), dest, allow_drift=True)
        return result

    with ThreadPoolExecutor(args.jobs) as pool:
        games = [reference, *pool.map(run, POLICIES)]
    copper.write(args.root / "results.json", games)
    end = min(game["end_ms"] for game in games)
    prices = exchange.prices()
    with (args.root / "response.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, FIELDS, extrasaction="ignore", lineterminator="\n")
        writer.writeheader()
        for name, game in zip(("hold", *POLICIES), games):
            folder = args.root / name
            case = str(args.seed) if name == "hold" else f"{args.seed}-p{args.seat}"
            # scorecard reads player numbers from JSON object keys.
            game = dict(game, players={str(i): p for i, p in game["players"].items()})
            result = scorecard.position(folder, case, game, args.seat, end, prices)
            with (folder / case / "trace").open(errors="replace") as lines:
                result.update(metrics.inspect(lines, args.seat, end))
            writer.writerow(result)


if __name__ == "__main__":
    main()
