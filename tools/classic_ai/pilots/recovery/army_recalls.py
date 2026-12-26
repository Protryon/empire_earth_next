"""Track each surviving soldier at the first order to withdraw from building fire."""
import argparse
import csv
from functools import cache
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_objectives as goals

march = goals.march
rolls = goals.rolls


POLICIES = ("smallBack", "guardBack", "restBack", "reserveBack", "coverBack")


@cache
def kinds():
    """Check the survivors against the game's base class table independently of Lua."""
    with march.escort.exchange.TREE.with_name("dbobjects.csv").open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        return {r["id"]: int(r["mAIKind"]) for r in rows if r["id"] and r["mIsEnabled"] == "1"}


def unsupported(team):
    """For the final rule even one active Sampson, ram or artillery piece excludes a recall."""
    if not 1 <= len(team) <= 16:
        raise ValueError("not a small attack group")
    for actor in team.values():
        if actor not in kinds() or actor in march.GUNS or kinds()[actor] in (16, 20):
            raise ValueError(f"unexpected class on a return without siege equipment: {actor}")


def sites(scores, trial="smallBack"):
    """Use exactly the first issued changes from verified pairs, once per seat and seed."""
    seen = set()
    for table in scores:
        with table.open() as f:
            records = list(csv.DictReader(f))
        for left, right in zip(records[::2], records[1::2], strict=True):
            key = int(left["seed"]), int(left["seat"])
            if ((left["policy"], right["policy"]) != ("home", trial)
                    or key in seen or key != (int(right["seed"]), int(right["seat"]))
                    or left["order_ms"] or int(left["offset"]) or int(right["offset"])):
                raise ValueError("expected unique unperturbed home and recall pairs")
            seen.add(key)
            if right["order_ms"]:
                yield *key, int(right["order_ms"])


def contact(lines, seat, at):
    first = next(march.decisions(lines, seat, prefixes=("army.recall ",)), None)
    if first is None or first[0] != at:
        raise ValueError("the first recall must coincide with the first changed order")
    data = first[2]
    hit = [(ms, event) for ms, player, verb, _, event in march.escort.events(lines, at+1)
           if verb == "hit" and player == 3-seat and int(event["owner"]) == seat and
           event["victim"] == data["hit"] and event["source"] == data["by"] and int(event["hp"]) > 0]
    if not hit or hit[-1][0] < at-5000:
        raise ValueError("no recent hit by that attacker on that soldier")
    return data, hit[-1][0]


def crew(logs, seat, at):
    """Check typed membership in both histories, then verify the actual selection at the recall."""
    data, hit = contact(logs[1], seat, at)
    group = int(data["id"])
    rosters = []
    for lines in logs:
        earlier = [(t, list(team.items())) for (t, g), team in goals.transfers.copper_batteries.teams(lines, seat).items()
                   if g == group and t < at]
        if len(earlier) != 1:
            raise ValueError("expected a single departure before the recall")
        rosters.append(earlier[0])
    if rosters[0] != rosters[1]:
        raise ValueError("departure differs before the recall")
    start, roster = rosters[0]
    alive = goals.survivors(logs[1], seat, group, start, dict(roster), at)
    if (len(alive) != int(data["n"]) or data["hit"] not in alive or hit < start
            or any(name in march.GUNS for name in alive.values())):
        raise ValueError("need a hit on a surviving soldier in a group without ranged siege")
    return dict(group=group, departure_ms=start, initial=len(roster), units=len(alive), hit_ms=hit,
                soldier=data["hit"], attacker=data["by"]), alive


def return_info(lines, seat, at, group, end, team):
    """Link first subsequent raid by an original member, including any class changes."""
    when = n = first = None
    first_size = 0
    tagged = set()
    _, members = march.members_after_upgrades(lines, seat, None, at, team)
    for ms, msg, data in march.decisions(lines, seat, prefixes=("army.returned ", "party.sent ")):
        if not at <= ms < end:
            continue
        if msg.startswith("army.returned "):
            if int(data["id"]) != group:
                continue
            if when is not None or ms-at != int(data["ms"]) or int(data["n"]) > len(team):
                raise ValueError("inconsistent return")
            when, n = ms, int(data["n"])
        else:
            here = {members[uid] for uid in data["members"].split(",") if uid in members}
            if here:
                if first is None:
                    first = ms
                if first == ms:
                    first_size += len(here)
                tagged.update(here)
    return dict(released_ms=when, released=n, first_raid_ms=first, in_first=first_size, raiders=len(tagged))


def measure(root, seed, seat, at, counts, seconds, periods=(300, 900, 1800), *, trial="smallBack"):
    prices = march.escort.exchange.prices()
    schedule = rolls.load_pairs(root, seed, seat, at, {"policy": "home"}, {"policy": trial},
                                counts, seconds, decision="departure")
    previous = None
    for n, pair in schedule.items():
        rows = rolls.cf.opening_rows([run for _, run, _ in pair])
        if rows[1]["order_ms"] != at:
            raise ValueError("extra draws moved the recall")
        logs = [(run.path/"game.log").read_text().splitlines() for _, run, _ in pair]
        info, team = crew(logs, seat, at)
        if trial == "coverBack":
            unsupported(team)
        if previous is not None and (info, tuple(team.items())) != previous:
            raise ValueError("a different contact or squad was sampled")
        previous = info, tuple(team.items())
        until = min(int(row["sample_ms"]) for row in rows)
        for sec in periods:
            end = at + 1000*sec
            if end > until:
                continue
            for (name, _, draws), lines, row in zip(pair, logs, rows, strict=True):
                joined = return_info(lines, seat, at, info["group"], end, team)
                combat = march.fight(lines, seat, team, at, end, prices, follow=True, structures=True)
                summary = {k: row[k] for k in ("result", "land_combat_deaths", "enemy_land_combat_deaths",
                                                "military_exchange", "deposited", "deposit_net_advantage",
                                                "workers", "army", "sample_ms")}
                yield dict(seed=seed, seat=seat, order_ms=at, count=n, draws="/".join(map(str, draws)),
                           policy=name, **info, seconds=sec, **joined, **combat, **summary)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="bank prefix before High and seat suffixes")
    parser.add_argument("scores", nargs="+", type=Path, help="paired copper_counterfire CSV files")
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    parser.add_argument("--seconds", type=int, choices=(9000, 12000), default=9000)
    parser.add_argument("--trial", choices=POLICIES, default="smallBack")
    parser.add_argument("--prepare", type=Path, help="stage matched extras at the recall")
    args = parser.parse_args()
    if len(args.counts) != len(set(args.counts)) or 0 not in args.counts or not all(0 <= i <= 10 for i in args.counts):
        parser.error("need different counts from zero to ten, including zero")
    rows = []
    for seed, seat, time in sites(args.scores, args.trial):
        root = Path(f"{args.root}{'High' if seed > 20000 else ''}{seat}")
        if args.prepare:
            plans = rolls.plan(root, seed, seat, time, {"policy": "home"}, {"policy": args.trial},
                                args.counts, args.seconds, decision="departure")
            rolls.prepare(args.prepare, plans)
        else:
            rows.extend(measure(root, seed, seat, time, args.counts, args.seconds, trial=args.trial))
    if not args.prepare:
        if not rows:
            parser.error("no qualifying contacts")
        writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
