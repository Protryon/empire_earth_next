"""Combine a balanced strategy panel, its changed-order windows and both players' field forces."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
from statistics import mean, median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_influence as influence
import copper_panel as panel

AT_END = "deposit_net_advantage military_exchange land_combat_deaths enemy_land_combat_deaths " \
         "workers army enemy_workers enemy_army deposited enemy_deposited lost_buildings enemy_lost_buildings " \
         "deposited_gold deposited_iron enemy_deposited_gold enemy_deposited_iron epoch enemy_epoch"
AFTER = "trained_other trained_temple trained_citizens ages_paid dead enemy_dead deposits enemy_deposits " \
        "metal enemy_metal lost_buildings enemy_lost_buildings military enemy_military exchange " \
        "tower enemy_tower raid enemy_raid working_minutes enemy_working_minutes"
FORCES = "field enemy_field field_minutes enemy_field_minutes raid_members enemy_raid_members " \
         "raid_hits enemy_raid_hits raid_citizens enemy_raid_citizens raid_lost_value enemy_raid_lost_value " \
         "push_members enemy_push_members push_citizens enemy_push_citizens"


def read(parts, name):
    for folder in parts:
        with (folder/(name+".csv")).open() as f:
            yield from csv.DictReader(f)


def brief(deltas):
    by_map = defaultdict(list)
    for key, delta in deltas.items():
        by_map[key[0]].append(delta)
    maps = {seed:mean(v) for seed, v in by_map.items()}
    values = list(deltas.values())
    x = mean(maps.values())
    return dict(n=len(deltas), total=round(sum(values), 3), positive=sum(v > 0 for v in values),
                negative=sum(v < 0 for v in values), median_pair=round(median(values), 3),
                mean=round(x, 3), median_map=round(median(maps.values()), 3),
                map_low=round((sum(maps.values())-max(maps.values()))/(len(maps)-1), 3)
                if len(maps) >= 2 else None, maps=len(maps))


def index(rows):
    by = {}
    for r in rows:
        key = (int(r["seed"]), int(r["seat"]), int(r["offset"]), r["policy"], int(r["minutes"]))
        if key in by:
            raise ValueError("duplicate time window")
        by[key] = r
    return by


def pairs_from(games, base, trial):
    if trial == "foreman":
        # Unlike the other tests, this one can change the Stone opening.
        # There must be no offset draws to align and the intervention
        # must precede both Copper times if those times differ.
        original = {(r["seed"], r["seat"]):r["roll_ms"] for r in games if r["policy"] == base}
        adjusted = []
        for r in games:
            if int(r["offset"]) != 0 or r["draws"]:
                raise ValueError("expected an unperturbed opening")
            other = original[r["seed"], r["seat"]]
            if other != r["roll_ms"]:
                if (not r["order_ms"] or not r["first_ms"] or
                        not int(r["first_ms"]) <= int(r["order_ms"]) < min(int(other), int(r["roll_ms"]))):
                    raise ValueError("unexpected change to the Copper clock")
            adjusted.append(r | {"roll_ms":other})
        games = adjusted
    return dict(influence.read_pairs(games, base, trial))


def windows(pairs, after, forces, times):
    """The raw windows start at the first different command, including repeats of the same age."""
    a, b = index(after), index(forces)
    for identity, pair in pairs.items():
        start = pair.trial.get("order_ms")
        if not start:
            continue
        if not pair.acted:
            raise ValueError(f"decision outside paired sample {identity}")
        end = min(int(p["end_ms"]) for p in (pair.base, pair.trial))
        for mins in times:
            stop = min(int(start)+60000*mins, end)
            previous = None
            for p in (pair.base, pair.trial):
                key = (*identity, p["policy"], mins)
                if key not in a or key not in b:
                    raise ValueError(f"missing window {key}")
                economy, army = a.pop(key), b.pop(key)
                if any(int(row["start_ms"]) != int(start) or int(row["span_ms"]) != stop-int(start)
                       for row in (economy, army)) or int(army["stop_ms"]) != stop:
                    raise ValueError(f"inconsistent window {key}")
                clocks = [row[side+k] for side in ("", "enemy_") for row, labels in
                          ((economy, ("first_sample", "last_sample", "samples", "covered_ms")),
                           (army, ("last_ms", "samples", "covered_ms"))) for k in labels]
                if previous is not None and previous != clocks:
                    raise ValueError(f"different coverage {key}")
                previous = clocks
                tag = {k:army[k] for k in ("seed", "seat", "offset", "policy", "minutes", "start_ms", "stop_ms",
                                           "span_ms", "target", "request_ms", "paid_ms", "wait_ms", "censored")}
                for table, label in [(army, "land"), (economy, "economy")]:
                    for side in ("", "enemy_"):
                        tag[side+label+"_ms"] = table[side+"covered_ms"]
                yield tag | {k:economy[k] for k in AFTER.split()} | {k:army[k] for k in FORCES.split()}
    if a or b:
        raise ValueError("orphan windows")


def summarize(pairs, details, times):
    """Include every start at the final cutoff. Summarize active windows as a distinct sample."""
    for k in AT_END.split():
        values = {key:int(g.trial[k])-int(g.base[k]) for key, g in pairs.items()}
        yield dict(when="last", metric=k, clipped=0) | brief(values)
    for mins in times:
        subset = [r for r in details if int(r["minutes"]) == mins]
        for metric in (AFTER+" "+FORCES).split():
            changes = {}
            clipped = 0
            for a, b in zip(subset[::2], subset[1::2], strict=True):
                if (a[metric] == "") != (b[metric] == ""):
                    raise ValueError("missing only one side of a comparison")
                if a[metric] == "":
                    continue
                key = tuple(int(a[k]) for k in ("seed", "seat", "offset"))
                changes[key] = float(b[metric])-float(a[metric])
                clipped += int(a["span_ms"]) < mins*60000
            if changes:
                yield dict(when=mins, metric=metric, clipped=clipped) | brief(changes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("base")
    parser.add_argument("trial")
    parser.add_argument("parts", nargs="+", type=Path)
    parser.add_argument("--minutes", nargs="+", type=int, default=[2, 10, 20])
    args = parser.parse_args()
    if sorted(set(args.minutes)) != args.minutes or args.minutes[0] <= 0:
        parser.error("use distinct positive increasing windows")
    games = list(read(args.parts, "games"))
    pairs = pairs_from(games, args.base, args.trial)
    details = list(windows(pairs, read(args.parts, "after"), read(args.parts, "forces"), args.minutes))
    totals = list(summarize(pairs, details, args.minutes))
    args.out.mkdir(exist_ok=True, parents=True)
    panel.write(args.out/"totals.csv", totals)
    panel.write(args.out/"details.csv", details, ["seed", "seat", "offset", "policy", "minutes"])
    print(len(pairs), "pairs,", len(details)//2//len(args.minutes), "interventions")
