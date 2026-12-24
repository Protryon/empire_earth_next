"""Compare farm pauses while preserving untouched games and one-sided continuations."""
import argparse
from collections import defaultdict
from functools import lru_cache
from pathlib import Path
from statistics import mean, median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import copper_plot_risk as risk

IDENTITY = ("seed", "seat", "offset", "policy")
OUTCOMES = ("deposit_net_advantage", "military_exchange", "land_combat_deaths", "workers", "army",
            "deposited", "enemy_deposited", "food", "wood", "gold", "iron", "completed_farm",
            "completed_granary", "linked", "repeats", "same")


def key(row):
    return tuple(row[k] for k in IDENTITY)


def index(rows):
    lookup = {}
    for row in rows:
        if key(row) in lookup:
            raise ValueError(f"duplicate game {key(row)}")
        lookup[key(row)] = row
    return lookup


@lru_cache(maxsize=256)
def trips(bank, seed, seat, offset, arm):
    # A reused control may have two different common clocks. Cache the full history.
    return risk.game(Path(bank), int(seed), int(seat), int(offset), arm)[1]


def outcomes(name, bank, folder, base, trial):
    def read(tab):
        return panel.stats.read([folder/(tab+".csv")])
    games = index(read("games"))
    required = index(panel.outcomes.needed(games.values(), base, trial))
    extended = index(read("extensions")) if required else {}
    if extended.keys() != required.keys():
        raise ValueError(f"missing or unexpected continuation in {folder}")
    supplies, structures, early = (index(read(tab)) for tab in ("supplies", "structures", "builders"))
    for k, row in games.items():
        if row["policy"] not in (base, trial):
            raise ValueError(f"wrong policy on {k}")
        stop = int(row["sample_ms"])
        other = games[k[:3]+(trial,)]
        changed = bool(other["order_ms"]) and int(other["order_ms"]) < stop
        details = early.pop(k, None)
        if changed != bool(details):
            raise ValueError(f"unmatched first decision on {k}")
        cargo, losses = supplies.pop(k), structures.pop(k)
        if not all(r["sample_ms"] == row["sample_ms"] for r in (cargo, losses, details or row)):
            raise ValueError(f"mismatched clock on {k}")
        matched = [r for r in trips(bank, *k) if r["death"] <= stop]
        count = sum(t["repeat"] for t in matched)
        if details and (len(matched), count) != (int(details["all_linked"]), int(details["all_repeat"])):
            raise ValueError(f"mismatched plot trips on {k}")
        extra = extended.get(k, {})
        if extra and any(extra[field] != row[field] for field in panel.outcomes.FIELDS):
            raise ValueError(f"extension disagrees on {k}")
        info = dict(panel=name, trial=trial)
        game = info | {field: row[field] for field in IDENTITY + (
            "roll_ms", "draws", "sample_ms", "order_ms", "end_ms", "result", "epoch", "bronze_ms",
            "workers", "army", "enemy_workers", "enemy_army", "land_combat_deaths", "enemy_land_combat_deaths",
            "military_exchange", "deposited", "enemy_deposited", "deposit_net_advantage")}
        game.update({field: cargo[field] for field in ("food", "wood", "stone", "gold", "iron", "fields_samples",
                     "fields_staffed", "fields_finished", "fields_unfinished", "alerts", "pauses")})
        game.update({field: losses[field] for field in ("completed_farm", "completed_granary")})
        game.update(changed=int(changed), linked=len(matched), repeats=count,
                    same=sum(t["same"] for t in matched),
                    final_result=extra.get("final_result", row["result"]), final_ms=extra.get("final_ms", row["end_ms"]))
        yield game, info | details if details else None, info | extra if extra else None
    if supplies or structures or early:
        raise ValueError(f"unmatched auxiliary records in {folder}")


def summarize(rows, base, trial):
    pairs = index(rows)
    maps = defaultdict(set)
    for row in rows:
        if row["policy"] == trial:
            maps[row["seed"], row["seat"]].add(row["offset"])
    if (not maps or len(pairs) != len(maps)*8 or
            any(values != {"0", "1", "5", "10"} for values in maps.values())):
        raise ValueError("expected both games at each of four offsets")
    for metric in OUTCOMES:
        values, typical = [], []
        for seed, seat in sorted(maps):
            changes = [int(pairs[seed, seat, i, trial][metric]) - int(pairs[seed, seat, i, base][metric])
                       for i in maps[seed, seat]]
            values.extend(changes)
            typical.append(mean(changes))
        yield dict(panel=rows[0]["panel"], trial=trial, maps=len(maps), pairs=len(values), metric=metric,
                   total=sum(values), average=mean(values), median_map=median(typical), median_pair=median(values),
                   positive_maps=sum(x > 0 for x in typical), negative_maps=sum(x < 0 for x in typical),
                   positive_pairs=sum(x > 0 for x in values), negative_pairs=sum(x < 0 for x in values))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--panel", nargs=5, required=True, action="append",
                        metavar=("NAME", "BANK", "FOLDER", "BASE", "TRIAL"))
    args = parser.parse_args()
    games, results, windows, extensions, seen = [], [], [], [], set()
    for name, bank, folder, base, trial in args.panel:
        if (name, trial) in seen:
            raise ValueError(f"duplicate comparison {name} {trial}")
        seen.add((name, trial))
        rows = []
        for game, early, extra in outcomes(name, bank, Path(folder), base, trial):
            rows.append(game)
            if early:
                windows.append(early)
            if extra:
                extensions.append(extra)
        results.extend(summarize(rows, base, trial))
        games.extend(rows)
    args.output.mkdir(parents=True, exist_ok=True)
    panel.write(args.output/"games.csv", games)
    panel.write(args.output/"results.csv", results)
    panel.write(args.output/"windows.csv", windows, ["panel", "trial", *IDENTITY])
    panel.write(args.output/"extensions.csv", extensions, ["panel", "trial", *IDENTITY])


if __name__ == "__main__":
    main()
