"""Score a Classic roll panel on the common clock and on each pair's own clock."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_scores as audit
import copper_outcomes as outcomes
import copper_stability as stats


def folder_for(root, row, second=None, *, tag=None):
    """Rolls for opposite seats can use the same seed, policy and draw count."""
    seat = int(row["seat"])
    if seat not in (1, 2):
        raise ValueError("expected one of the two Classic seats")
    bank = second if second is not None and seat == 2 else root
    if tag is None:
        tag = f"rng{row['policy']}{int(row['offset']):02d}"
    return bank/tag/str(row["seed"])


def clocks(runs, original):
    """Use all offsets within each arm when finding the last simultaneous sample."""
    by_arm = {}
    for g in runs:
        by_arm.setdefault(g.arm, []).append(g)
    if original not in by_arm or len(by_arm) < 2:
        raise ValueError("expected a control and at least one alternative")
    if len({(g.seed, g.seat) for g in runs}) != 1:
        raise ValueError("only one map and seat at a time")
    offsets = sorted(g.offset for g in by_arm[original])
    if not offsets or offsets[0] != 0 or len(set(offsets)) != len(offsets):
        raise ValueError("expected distinct offsets including zero")
    ends = {}
    for name, games in by_arm.items():
        if sorted(g.offset for g in games) != offsets:
            raise ValueError(f"missing or duplicate offset for {name}")
        ends[name] = min(max(g.game[2][g.seat]) for g in games)
    return min(ends.values()), {name: min(stop, ends[original]) for name, stop in ends.items() if name != original}


def score(runs, original, *, observation="repair.wall"):
    """Keep the common table intact. Save replacements only where a pair can play longer."""
    common, by_pair = clocks(runs, original)
    rows = list(audit.score(runs, training=True, versus=original))
    controls = {g.offset: g for g in runs if g.arm == original}
    for row, g in zip(rows, runs, strict=True):
        if row["sample_ms"] != g.game[2][g.seat][common]["ms"]:
            raise ValueError(f"different common clock on {g.path}")
        if row["policy"] != original and g.roll_ms and row["order_ms"] is None:
            # A named passive receipt is allowed. The AI issues the same
            # orders, so all other events and all ticks must match.
            audit.check_replay(g, controls[g.offset].path, observation=observation)
    replacements = []
    for name, last in by_pair.items():
        if last > common:
            both = [g for g in runs if g.arm in (original, name)]
            for row in audit.score(both, training=True, versus=original):
                if row["sample_ms"] <= rows[0]["sample_ms"]:
                    raise ValueError("pair clock did not advance")
                replacements.append(dict(comparison=name, **row))
    return rows, replacements


def write(path, rows, default=None):
    fields = list(dict.fromkeys(key for r in rows for key in r))
    if not fields:
        fields = default
    if not fields:
        raise ValueError("expected records or explicit header")
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    return fields


def paired(rows, replacements, original, change):
    """Require complete pairs for a replacement. A missing policy must never quietly drop a map."""
    def key(r):
        return int(r["seed"]), int(r["seat"]), int(r["offset"]), r["policy"]
    data = {}
    for r in rows:
        if r["policy"] in (original, change):
            if key(r) in data:
                raise ValueError("duplicate main game")
            data[key(r)] = r
    updated = set()
    for r in replacements:
        if r["comparison"] != change:
            continue
        k = key(r)
        if k not in data or k in updated:
            raise ValueError("unexpected replacement")
        base = data[k]
        if (int(r["sample_ms"]) <= int(base["sample_ms"])
                or any(r[f] != base[f] for f in ("result", "end_ms", "roll_ms", "draws"))):
            raise ValueError("a replacement must be the same game scored later")
        updated.add(k)
        data[k] = r
    changed = {k[0] for k in updated}
    if any(k[0] in changed and k not in updated for k in data):
        raise ValueError("missing pair or offset at the later sample")
    return list(data.values())


def repair_pairs(rows, replacements, original, change):
    """Select both players in every pair with a delayed repair, on the pair clock."""
    games = paired(rows, replacements, original, change)
    def key(r):
        return int(r["seed"]), int(r["seat"]), int(r["offset"])

    affected = {key(r) for r in games if r["policy"] == change and int(r.get("holds") or 0)}
    keep = [r for r in games if key(r) in affected]
    if len(keep) != 2*len(affected):
        raise ValueError("missing repair control")
    return keep


def continuations(rows, extended, original, changes):
    """Only extend a cap for the opponent policy that already had a decision.

    The same control can be needed in two comparisons. A pair that hit
    two time limits stays unresolved even if another policy finished.
    """
    def key(r):
        return tuple(r[k] for k in outcomes.FIELDS[:4])

    plans = {a: {key(r): r for r in outcomes.needed(rows, original, a)} for a in changes}
    expect = {k: v for pairs in plans.values() for k, v in pairs.items()}
    found = set()
    for entry in extended:
        k = key(entry)
        if k not in expect or k in found or any(entry[f] != expect[k][f] for f in outcomes.FIELDS):
            raise ValueError("unexpected or changed continuation")
        if (entry["final_result"] not in ("win", "loss", "cap", "draw")
                or int(entry["final_ms"]) <= int(entry["end_ms"])
                or min(int(entry["verified_ticks"]), int(entry["verified_events"])) <= 0):
            raise ValueError("unverified or invalid continuation")
        found.add(k)
        yield dict(comparisons="/".join(a for a in changes if k in plans[a]), **entry)
    if found != set(expect):
        raise ValueError("missing a one-sided continuation")


def summary(rows, extended, original, change):
    """Record the decision and the experiment's common time for each matched pair."""
    follow = {tuple(r[k] for k in outcomes.FIELDS[:4]): r
              for r in extended if change in r["comparisons"].split("/")}
    for group in stats.blocks(rows, original, change):
        for a, b in group:
            info = dict(comparison=change, seed=a["seed"], seat=a["seat"], offset=a["offset"],
                        sample_ms=a["sample_ms"], order_ms=b.get("order_ms"), effect_ms=b.get("effect_ms"))
            for side, r in (("before_", a), ("after_", b)):
                later = follow.get(tuple(r[k] for k in outcomes.FIELDS[:4]), {})
                info[side+"result"] = later.get("final_result", r["result"])
                info[side+"end_ms"] = later.get("final_ms", r["end_ms"])
                info[side+"bronze_ms"] = r["bronze_ms"]
                for resource in ("gold", "iron"):
                    ms = r["three_"+resource+"_ms"]
                    info[side+resource+"_90"] = (int(bool(ms) and int(ms) <= 5_400_000)
                                                 if int(a["sample_ms"]) >= 5_400_000 else None)
            for k in ("deposit_net_advantage", "deposited", "deposited_iron", "deposited_gold",
                      "land_combat_deaths", "military_exchange", "lost_army", "workers", "army", "buildings"):
                info["delta_"+k] = int(b[k])-int(a[k])
            yield info


def panel(root, seeds, arms, offsets, original, folder, *, observation="repair.wall"):
    names = [name for name, _, _ in arms]
    if (len(set(names)) != len(names) or len(set(seeds)) != len(seeds)
            or not set(offsets) <= set(range(11))):
        raise ValueError("expected unique arms, maps and offsets from zero through ten")
    rows, extra, seen = [], [], {}
    for seed in seeds:
        runs = [audit.load(root, seed, name, modules, i, seen, focus=focus, keep_openings=True)
                for name, modules, focus in arms for i in offsets]
        a, b = score(runs, original, observation=observation)
        rows.extend(a)
        extra.extend(b)
    folder.mkdir(parents=True, exist_ok=True)
    fields = write(folder/"games.csv", rows)
    write(folder/"later.csv", extra, ["comparison", *fields])


def combine(inputs, output, original, changes, *, finish=False):
    main = list(stats.read([p/"games.csv" for p in inputs]))
    extra = list(stats.read([p/"later.csv" for p in inputs]))
    if (not main or original in changes or len(set(changes)) != len(changes)
            or {r["policy"] for r in main} != {original, *changes}
            or {r["comparison"] for r in extra} - set(changes)):
        raise ValueError("unexpected policy in panel")
    all_games = sorted(main, key=lambda r: int(r["seed"]))
    extra.sort(key=lambda r: int(r["seed"]))
    expected = {r["seed"] for r in all_games}
    reports = []
    for name in changes:
        both = paired(all_games, extra, original, name)
        if {r["seed"] for r in both} != expected:
            raise ValueError(f"missing map for {name}")
        for clock, games in (("common", all_games), ("pair", both)):
            groups = stats.blocks(games, original, name)
            for metric in stats.METRICS + ["buildings", "enemy_buildings"]:
                reports.append(dict(policy=name, clock=clock, **stats.summarize(groups, metric)))
    output.mkdir(parents=True, exist_ok=True)
    fields = write(output/"games.csv", all_games)
    write(output/"later.csv", extra, ["comparison", *fields])
    write(output/"spread.csv", reports)
    if finish:
        extra_runs = list(stats.read([p/"extensions.csv" for p in inputs if (p/"extensions.csv").exists()]))
        extra_runs.sort(key=lambda r: (int(r["seed"]), int(r["offset"]), r["policy"]))
        final = list(continuations(all_games, extra_runs, original, changes))
        write(output/"extensions.csv", final, ["comparisons", *outcomes.FIELDS])
        write(output/"pairs.csv", [x for name in changes for x in summary(
            paired(all_games, extra, original, name), final, original, name)])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="task", required=True)
    run = commands.add_parser("score")
    run.add_argument("root", type=Path)
    run.add_argument("output", type=Path)
    run.add_argument("seeds", type=int, nargs="+")
    run.add_argument("--arm", type=audit.arm, action="append", required=True)
    run.add_argument("--versus", required=True)
    run.add_argument("--observation", choices=("repair.wall", "repair.supply", "field.loss"), default="repair.wall",
                     help="Ignore only this diagnostic when checking an otherwise unchanged order stream.")
    run.add_argument("--offsets", nargs="+", type=int, default=[0, 1, 5, 10])
    join = commands.add_parser("combine")
    join.add_argument("output", type=Path)
    join.add_argument("inputs", type=Path, nargs="+")
    join.add_argument("--versus", required=True)
    join.add_argument("--changes", nargs="+", required=True)
    join.add_argument("--finish", action="store_true", help="check and join all one-sided extensions")
    watch = commands.add_parser("repairs")
    watch.add_argument("input", type=Path)
    watch.add_argument("target", type=Path)
    watch.add_argument("--versus", default="home")
    watch.add_argument("--change", default="hold")
    args = parser.parse_args()
    if args.task == "score":
        panel(args.root, args.seeds, args.arm, args.offsets, args.versus, args.output, observation=args.observation)
    elif args.task == "repairs":
        rows = list(stats.read([args.input/"games.csv"]))
        extra = list(stats.read([args.input/"later.csv"]))
        pairs = repair_pairs(rows, extra, args.versus, args.change)
        write(args.target, pairs, list(rows[0]))
        for r in pairs:
            if r["policy"] == args.change:
                print(r["seed"], r["seat"], r["offset"])
    else:
        combine(args.inputs, args.output, args.versus, args.changes, finish=args.finish)
