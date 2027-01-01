"""Compare orders on fixed deployments or battery sizes at a common town."""
import argparse
import csv
from dataclasses import replace
import json
from pathlib import Path
from statistics import mean, median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from scenarios import Battle, GUNS, cost, prices
import score

METRICS = ("clear", "lost_fight", "guns_lost", "towers_down", "walls_down", "guards_lost",
           "own_cost", "guards_cost", "military_net", "structures_cost", "total_net",
           "tower_to_escort", "tower_to_gun", "guards_to_gun", "gun_to_tower", "gun_to_wall",
           "breached", "beyond_wall", "beyond_count", "beyond_guns", "rear_hit", "rear_damage", "rear_kill",
           "formations", "formation_orders", "launched", "riders_hit", "hit_first", "rider_losses")
GROUPS = ("label", "seed", "seat", "facing", "width", "gap", "start", "defense", "guns", "towers", "mounted", "guard", "escort",
          "unit", "opposing", "weight", "percent", "order", "response", "screen", "epoch")


def read(roots):
    """Revalidate every trace. A repeated deployment and policy must replay exactly."""
    settings, seen = {}, {}
    for root in roots:
        meta = json.loads((root / "setup.json").read_text())
        for key in ("exe", "overlay", "seconds", "arena"):
            if settings.setdefault(key, meta[key]) != meta[key]:
                raise ValueError(f"different {key} across runs")
        for name in ("economy.civ", "engagement.lua", "wings.lua", "trial_militia.lua",
                     "trial_siege.lua", "trial_guard_siege.lua", "trial_groups.lua"):
            digest = meta["harness"].get(name)
            if settings.setdefault(name, digest) != digest:
                raise ValueError(f"different {name} across runs")
        games = [Battle.read(r) for r in json.loads((root / "cases.json").read_text())]
        for battle, row in zip(games, score.score(root, quiet=True), strict=True):
            key = battle.encounter()
            digest = row["initial"], row["replay"]
            if key in seen:
                if seen[key] != digest:
                    raise ValueError("repeat with different checks or actions")
                continue
            seen[key] = digest
            row.update(clear=int(row["outcome"] == "clear"), lost_fight=int(row["outcome"] == "lost"),
                       guard=row["defending"], escort=row["attacking"],
                       screen=sum(u not in GUNS for u in battle.attack))
            yield battle, row


def groups(roots, axis, policies, by):
    if len(set(policies)) != 2 or len(set(by)) != len(by):
        raise ValueError("use two different orders and unique group fields")
    baseline, trial = policies
    seen, pairs = {}, {}
    for battle, row in read(roots):
        value = getattr(battle, axis)
        if value not in policies:
            continue
        key = replace(battle, **{axis:baseline}).encounter()
        if seen.setdefault(key, row["initial"]) != row["initial"]:
            raise ValueError("pair with different initial states")
        pairs.setdefault(key, {})[value] = row
    if not pairs:
        raise ValueError("no cases for this comparison")
    result = {}
    for key, pair in pairs.items():
        if len(pair) != 2:
            raise ValueError(f"unpaired engagement {key}")
        a, b = pair[baseline], pair[trial]
        group = tuple(a[f] for f in by)
        if group != tuple(b[f] for f in by):
            raise ValueError("different groups for the two arms of a pair")
        result.setdefault(group, []).append((a, b))
    return result


def overview(roots, by, metrics):
    if len(set(by)) != len(by) or len(set(metrics)) != len(metrics):
        raise ValueError("repeated field")
    rows = {}
    for _, row in read(roots):
        rows.setdefault(tuple(row[f] for f in by), []).append(row)
    if not rows:
        raise ValueError("empty panel")
    for group, items in rows.items():
        out = dict(zip(by, group, strict=True))
        out.update(games=len(items), seeds=len({r["seed"] for r in items}),
                   replays=len({r["replay"] for r in items}))
        for metric in metrics:
            values = [r[metric] for r in items]
            out[metric] = sum(values)
            out[metric+"_mean"] = round(mean(values), 3)
            out[metric+"_median"] = median(values)
        yield out


def batteries(roots, mode, by, metrics):
    """Pair each 2/4/6 comparison on the same terrain against the same defenders."""
    if mode not in ("escort", "budget") or len(set(by)) != len(by):
        raise ValueError("expected escort or budget and unique group fields")
    panels = {}
    for battle, row in read(roots):
        if not battle.footprint:
            raise ValueError("expected a shared staging footprint")
        guns = [u for u in battle.attack if u in GUNS]
        foot = [u for u in battle.attack if u not in GUNS]
        if len(guns) not in (2, 4, 6) or len(set(guns)) != 1 or len(set(foot)) != 1:
            raise ValueError("expected one line class and two, four or six guns")
        key = (battle.seed, battle.epoch, battle.seat, battle.facing, battle.gap, battle.width,
               battle.defense, battle.footprint, battle.order, battle.response, guns[0], foot[0])
        panel = panels.setdefault(key, {})
        if len(guns) in panel:
            raise ValueError("duplicate formation")
        panel[len(guns)] = (battle, row)
    if not panels:
        raise ValueError("no town comparisons")
    for pair in ((2, 4), (4, 6)):
        grouped = {}
        for panel in panels.values():
            if set(panel) != {2, 4, 6}:
                raise ValueError("incomplete battery comparison")
            (a, left), (b, right) = (panel[n] for n in pair)
            if left["site"] != right["site"]:
                raise ValueError("different staging sites")
            infantry = [u for u in a.attack if u not in GUNS]
            if mode == "escort":
                if infantry != [u for u in b.attack if u not in GUNS]:
                    raise ValueError("different escort")
            else:
                allowance = cost(panel[4][0].attack)
                if any(not 0 <= allowance-cost(t.attack) < prices()[infantry[0]] for t in (a,b)):
                    raise ValueError("different military budget")
            group = tuple(left[k] for k in by)
            if group != tuple(right[k] for k in by):
                raise ValueError("different group fields")
            grouped.setdefault(group, []).append((left, right))
        yield from differences(grouped, by, pair, metrics)


def differences(data, by, policies, metrics):
    for group, pairs in data.items():
        for metric in metrics:
            values = [(a[metric], b[metric]) for a,b in pairs]
            diffs = [b-a for a,b in values]
            yield dict(zip(by, group, strict=True)) | dict(
                control=policies[0], trial=policies[1], metric=metric, pairs=len(values),
                control_total=sum(a for a,b in values), trial_total=sum(b for a,b in values),
                mean_delta=round(mean(diffs), 3), median_delta=median(diffs),
                lower=sum(d < 0 for d in diffs), same=diffs.count(0), higher=sum(d > 0 for d in diffs))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("roots", nargs="+", type=Path)
    policies = p.add_mutually_exclusive_group(required=True)
    policies.add_argument("--orders", nargs=2, metavar=("CONTROL","TRIAL"))
    policies.add_argument("--responses", nargs=2, metavar=("CONTROL","TRIAL"))
    policies.add_argument("--overview", action="store_true", help="describe unique games by formation or policy")
    policies.add_argument("--batteries", choices=("escort", "budget"),
                          help="compare two, four and six guns with a fixed escort or a fixed army budget")
    p.add_argument("--by", choices=GROUPS, nargs="+", default=[])
    p.add_argument("--metrics", choices=METRICS, nargs="+", default=METRICS)
    p.add_argument("--out", type=Path)
    args = p.parse_args()
    if args.overview:
        rows = list(overview(args.roots, args.by, args.metrics))
    elif args.batteries:
        rows = list(batteries(args.roots, args.batteries, args.by, args.metrics))
    else:
        labels = args.orders or args.responses
        data = groups(args.roots, "order" if args.orders else "response", labels, args.by)
        rows = list(differences(data, args.by, labels, args.metrics))
    if args.out:
        score.csv_file(args.out, rows)
    else:
        table = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
        table.writeheader()
        table.writerows(rows)


if __name__ == "__main__":
    main()
