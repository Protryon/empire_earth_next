"""Join a column's battle windows to the matched whole game, once per changed decision."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_draws
from copper_panel import write


KEY = ("seed", "seat", "order_ms", "count")
MATCH = ("group", "target", "march_ms", "size", "guns", "before_dead", "before_guns_lost",
         "before_exchange")
FIGHT = ("dead", "guns_lost", "by_tower", "buildings", "towers", "citizens", "gun_damage", "exchange")
FINAL = ("land_combat_deaths", "enemy_land_combat_deaths", "workers", "army", "deposited",
         "military_exchange", "deposit_net_advantage")
PERIODS = (60, 300, 900)


def join(games, battles):
    """Keep a complete 15 minute window distinct from one clipped by either game's end."""
    windows = {}
    for row in battles:
        key = tuple(int(row[k]) for k in KEY)
        label = key, int(row["seconds"]), row["policy"]
        if label in windows:
            raise ValueError("duplicate combat observation")
        windows[label] = row
    for key, pair in assault_draws.decisions(games):
        a, b = pair
        start, stop = key[2], int(a["sample_ms"])
        if not start < stop <= min(int(r["end_ms"]) for r in pair):
            raise ValueError("invalid shared game clock")
        record = dict(zip(KEY, key)) | dict(draws=a["draws"], baseline=a["policy"], trial=b["policy"])
        for seconds in PERIODS:
            rows = [windows.pop((key, seconds, case["policy"]), None) for case in pair]
            elapsed = min(stop - start, 1000 * seconds)
            for row in rows:
                if (row is None or row["draws"] != a["draws"] or int(row["observed_ms"]) != elapsed
                        or int(row["complete"]) != int(elapsed == 1000 * seconds)):
                    raise ValueError("missing or mismatched combat window")
                if any(str(record.setdefault(k, row[k])) != row[k] for k in MATCH):
                    raise ValueError("different column, objective or prior casualties")
                if int(row["exchange"]) != int(row["killed"]) - int(row["lost"]):
                    raise ValueError("incorrect replacement cost")
            left, right = rows
            metrics = FIGHT
            if "target_down" in left:
                metrics += ("lead_damage", "battery_damage", "target_down")
            elif seconds == PERIODS[0]:
                record.update(engines_moved=left["moving"], formation_moved=right["moving"])
            for field in metrics:
                record[f"s{seconds}_{field}"] = int(right[field]) - int(left[field])
        record.update(observed_ms=min(stop-start, PERIODS[-1]*1000), sample_ms=stop,
                      original_result=a["result"], result=b["result"])
        for field in FINAL:
            record[field] = int(b[field]) - int(a[field])
        yield record
    if windows:
        raise ValueError("combat data with no matching pair")


def read(path):
    with path.open() as f:
        return list(csv.DictReader(f))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pair", nargs=2, action="append", metavar=("GAMES", "BATTLES"),
                        required=True, type=Path)
    args = parser.parse_args()
    rows = [row for games, battles in args.pair for row in join(read(games), read(battles))]
    if len({tuple(r[k] for k in (*KEY, "baseline", "trial")) for r in rows}) != len(rows):
        parser.error("same decision included twice")
    write(args.output, rows)
    print(len(rows), "matched decisions")
