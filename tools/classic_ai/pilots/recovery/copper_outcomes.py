"""Verify extended Classic games for pairs whose actual result differed at the time limit."""
import argparse
import csv
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_scores as scores

FIELDS = ("seed", "seat", "offset", "policy", "end_ms", "result", "sample_ms",
          "deposit_net_advantage", "land_combat_deaths", "workers", "army", "enemy_workers", "enemy_army")


def needed(rows, original, change):
    """Identify the unfinished side. Compare final results, even after the shared sample."""
    games = {}
    for row in rows:
        arm = row["policy"]
        if arm not in (original, change):
            continue
        key = (row["seed"], row["seat"], row["offset"])
        pair = games.setdefault(key, {})
        if arm in pair or row["result"] not in ("win", "loss", "draw", "cap"):
            raise ValueError(f"invalid game for {key}")
        pair[arm] = row
    if not games or original == change:
        raise ValueError("expected matched games")
    for key, pair in games.items():
        if len(pair) != 2 or any(pair[original][k] != pair[change][k]
                                 for k in ("roll_ms", "draws", "sample_ms")):
            raise ValueError(f"incomplete comparison for {key}")
        for arm in (original, change):
            if pair[arm]["result"] == "cap" and pair[original]["result"] != pair[change]["result"]:
                yield pair[arm]


def extend(root, longer, row):
    """Follow the same seed, player and overlay, checking all earlier ticks and events."""
    seed, player, arm = int(row["seed"]), int(row["seat"]), row["policy"]
    run = SimpleNamespace(seed=seed, seat=player, arm=arm,
                          path=root/f"rng{arm}{int(row['offset']):02d}"/str(seed))
    result = scores.bank.duel.copper.read_result(run.path)
    if int(row["end_ms"]) != result["game_ms"] or row["result"] != "cap":
        raise ValueError(f"expected original time limit in {run.path}")
    return {k: row[k] for k in FIELDS} | scores.follow(run, longer)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("longer", type=Path)
    parser.add_argument("--pair", nargs=4, action="append", required=True,
                        metavar=("ROOT", "CSV", "ORIGINAL", "CHANGE"))
    parser.add_argument("--plan", action="store_true", help="print required reruns before running them")
    args = parser.parse_args()
    writer, seen = None, set()
    for root, table, a, b in args.pair:
        with Path(table).open(newline="") as stream:
            for row in needed(csv.DictReader(stream), a, b):
                key = tuple(row[k] for k in FIELDS[:4])
                if key in seen:
                    continue
                seen.add(key)
                if args.plan:
                    print(*key)
                else:
                    data = extend(Path(root), args.longer, row)
                    if writer is None:
                        writer = csv.DictWriter(sys.stdout, fieldnames=list(data), lineterminator="\n")
                        writer.writeheader()
                    writer.writerow(data)


if __name__ == "__main__":
    main()
