"""Break down military replacement cost by location, cause and logged assignment at death."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import exchange

FIELDS = ("seed", "seat", "offset", "sample_ms")
BANDS = dict(zip(panel.audit.LOG.DISTANCE_BANDS, ("near", "middle", "far", "missing"), strict=True))
KILLER = {"t": "tower", "n": "naval", "s": "troop", "b": "building", "c": "civilian"}
ROLES = ("raid", "push", "departed")
COSTS = ("military", "support", "units", "warships", "warship_cost", "other_units", "other_cost",
         "near", "middle", "far", "missing", "tower", "naval", "troop", "building", "civilian", "other",
         "raid", "push", "departed", "unassigned", "raid_units", "push_units", "departed_units",
         "raid_tower", "push_tower", "departed_tower")


def classes(path):
    with path.open() as f:
        rows = csv.DictReader(line for line in f if not line.startswith("#"))
        return {r["id"] for r in rows if int(r["mCategory"]) == 4}


def roster(groups, body):
    """Use roster events at departure, on promotion, on release and when the group disappears."""
    body = body.removeprefix("next next.print ").removeprefix("classic_lua ")
    if body.startswith("army.roster "):
        # This list is printed on a land army's first departure. It is
        # evidence of a past order, not proof of its current destination.
        members = panel.audit.LOG.kv(body)["units"].split(",")
        if not all(m.isdecimal() for m in members):
            raise ValueError("invalid departure")
        groups.setdefault("departed", set()).update(members)
        return
    if not body.startswith(("army.raid done ", "army.push done ", "group gone ", "party.", "push.")):
        return
    d = panel.audit.LOG.kv(body)
    for key, tag in (("raid", "party"), ("push", "push")):
        current = groups.get(key)
        if body.startswith(tag+".sent "):
            group, members, size = groups.setdefault(key, (d["id"], set(), int(d["n"])))
            new = d["members"].split(",")
            if (group != d["id"] or size != int(d["n"]) or len(set(new)-members) != len(new)
                    or not all(m.isdecimal() for m in new)):
                raise ValueError("inconsistent group roster")
            members.update(new)
            if len(members) > size:
                raise ValueError("excess members")
        elif current is not None:
            group, members, size = current
            if body.startswith("army."+key+" done ") or (body.startswith("group gone ") and group == d["id"]):
                if len(members) != size:
                    raise ValueError("missing roster")
                groups.pop(key)
            elif body.startswith(tag+".swap ") and group == d["id"] and d["old"] in members:
                members.remove(d["old"])
                members.add(d["new"])


def charge(counts, name, data, band, seat, own, rosters, prices, ships):
    if name in ("pathpoint", "citizen", "boat"):
        return
    paid = Counter()
    exchange.charge(paid, name, prices)
    counts["units"] += 1
    counts.update(paid)
    if not paid["military"]:
        return
    cost = paid["military"]
    counts[band] += cost
    if name in ships:
        counts["warships"] += 1
        counts["warship_cost"] += cost
    else:
        counts["other_units"] += 1
        counts["other_cost"] += cost
    player, _, cause = data["killer"].split(":")
    hostile = int(player) == (3-seat if own else seat)
    kind = KILLER.get(cause, "other") if hostile else "other"
    counts[kind] += cost
    actor = data.get("id") if own else data.get("last") if hostile else None
    active = [k for k in ("raid", "push") if k in rosters and actor in rosters[k][1]]
    if len(active) > 1:
        raise ValueError("overlapping assignments")
    role = active[0] if active else "departed" if actor in rosters.get("departed", ()) else "unassigned"
    counts[role] += cost
    if role != "unassigned":
        counts[role+"_units"] += 1
        if kind == "tower":
            counts[role+"_tower"] += cost


def observe(lines, seat, stop, prices, ships):
    groups = {}
    for line in lines:
        if not line.startswith("EE-AI ") or not any(k in line for k in (
                ".death unit=", "army.roster ", "party.sent ", "party.swap ", "push.sent ", "push.swap ",
                "army.raid done ", "army.push done ", "group gone ")):
            continue
        event = panel.audit.bank.TRACE.match(line)
        if not event or int(event[1]) > stop:
            continue
        ms, own, body = int(event[1]), int(event[2]) == seat, event[3]
        if own and body.startswith("next next.print "):
            roster(groups, body)
        elif match := exchange.DEATH.match(body):
            side = Counter()
            loc = panel.audit.LOG.death_location(body)
            charge(side, match[1], panel.audit.LOG.kv(body), BANDS[loc["band"]], seat, own, groups, prices, ships)
            if side:
                yield ms, own, side
    if any(len(group[1]) != group[2] for tag, group in groups.items() if tag != "departed"):
        raise ValueError("incomplete last roster")


def check(totals, row, prefix):
    if totals["military"] != int(row[prefix+"military_cost"]) or totals["units"] != int(row[prefix+"lost_army"]):
        raise ValueError(f"loss totals disagree on {row['seed']} {row['policy']}")
    for keys in (BANDS.values(), [*KILLER.values(), "other"], [*ROLES, "unassigned"], ("warship_cost", "other_cost")):
        if sum(totals[k] for k in keys) != totals["military"]:
            raise ValueError("incomplete military accounting")


def report(root, games, original, trials):
    prices, ships = exchange.prices(), classes(exchange.TREE.with_name("dbobjects.csv"))
    grouped = {}
    for row in games:
        key = tuple(int(row[k]) for k in FIELDS)
        group = grouped.setdefault(key, {})
        if row["policy"] in group:
            raise ValueError("repeated game")
        group[row["policy"]] = row
    for key, group in grouped.items():
        if set(group) != {original, *trials}:
            raise ValueError("incomplete pair")
        seed, seat, off, stop = key
        records = {}
        for arm, game in group.items():
            path = root/f"rng{arm}{off:02d}"/str(seed)/"game.log"
            records[arm] = list(observe(panel.audit.LOG.path_lines(path), seat, stop, prices, ships))
        for trial in trials:
            start = int(group[trial]["order_ms"] or stop+1)
            if [r for r in records[original] if r[0] < start] != [r for r in records[trial] if r[0] < start]:
                raise ValueError("casualties changed before the order")
            for arm in (original, trial):
                for own, prefix in ((True, ""), (False, "enemy_")):
                    by_time = dict(before=Counter(), first=Counter(), later=Counter())
                    for ms, player, loss in records[arm]:
                        if player == own:
                            by_time["before" if ms < start else "first" if ms < start+600_000 else "later"].update(loss)
                    check(sum(by_time.values(), Counter()), group[arm], prefix)
                    for phase, costs in by_time.items():
                        yield dict(zip(FIELDS, key, strict=True), trial=trial, policy=arm, side="own" if own else "enemy",
                                   first_ms=start if start <= stop else None, phase=phase, **{k: costs[k] for k in COSTS})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("original")
    parser.add_argument("trials", nargs="+")
    args = parser.parse_args()
    if len({args.original, *args.trials}) != 1+len(args.trials):
        parser.error("duplicate arm")
    with (args.folder/"games.csv").open() as data:
        rows = list(report(args.root, csv.DictReader(data), args.original, args.trials))
    panel.write(args.folder/"casualties.csv", rows)
