"""Check the first decision of a repair or siege rule, and score each pair on its own clock."""
import argparse
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_confirm as confirm

panel = confirm.panel
RULES = {
    "coverkind": ("shade", "lib/groups.lua", "attack.cover"),
    "frontbuild": ("home", "civ.lua", "repair.defer"),
    "approach": ("home", "civ.lua", "repair.defer"),
    "frontstore": ("home", "civ.lua", "repair.defer"),
}
COVER = re.compile(r"id=(\d+) class=(\w+) at=-?\d+,-?\d+ target=(\d+)")
DEFER = re.compile(r"worker=(\d+) to=(\d+) class=(\w+) built=([01]) walking=(\d+)")


def receipts(lines, seat, change, kinds):
    """Check the whole game. A late opportunity can come after the last paired sample."""
    marker = " next.print classic_lua " + RULES[change][2] + " "
    for line in lines:
        if marker not in line:
            continue
        prefix, value = line.split(marker, 1)
        who, time, player, phase = prefix.split()
        if (who, player, phase) != ("EE-AI", f"p{seat}", "next"):
            raise ValueError("decision on wrong seat or phase")
        details = value.split(" |", 1)[0].strip()
        if change == "coverkind":
            match = COVER.fullmatch(details)
            if not match or kinds.get(match[2]) not in (16, 20):
                raise ValueError(f"unrecognized siege support: {details}")
            yield dict(time=int(time), unit=int(match[1]), site=int(match[3]), kind=match[2])
        else:
            match = DEFER.fullmatch(details)
            if not match or match[1] == match[5]:
                raise ValueError(f"invalid repair crew: {details}")
            worker, site, kind, built, walking = match.groups()
            if int(built) and (change in ("frontbuild", "approach") or kind in {
                    "b_dock", "b_granary", "b_town_center", "b_capitol", "b_settlement"}):
                raise ValueError(f"unexpected deferral at a completed building: {details}")
            yield dict(time=int(time), unit=int(worker), site=int(site), kind=kind,
                       built=int(built), walking=int(walking))


def check(row, events):
    """One opportunity need not change an order, but a change must follow an opportunity."""
    if row.get("order_ms") is not None:
        if not events or events[0]["time"] < row["roll_ms"]:
            raise ValueError("missing or premature decision")
        for field in ("order_ms", "opponent_ms", "tick_ms"):
            at = row.get(field)
            if at is not None and at < events[0]["time"]:
                raise ValueError(f"{field} precedes first decision")
    return dict(receipts=len(events), involved=len({e["unit"] for e in events}),
                sites=len({e["site"] for e in events}),
                first_time=events[0]["time"] if events else None,
                first_unit=events[0]["unit"] if events else None,
                first_site=events[0]["site"] if events else None,
                first_kind=events[0]["kind"] if events else None)


def score(root, seeds, change, offsets, seat=None):
    base, module, marker = RULES[change]
    costs = confirm.battles.exchange.prices()
    table = confirm.battles.exchange.TREE.with_name("dbobjects.csv")
    ships = confirm.battles.classes(table)
    with table.open() as data:
        kinds = {r["id"]: int(r["mAIKind"]) for r in csv.DictReader(l for l in data if not l.startswith("#"))
                 if r["mAIKind"].isdigit()}
    seen = {}
    for seed in seeds:
        for offset in offsets:
            pair = [panel.audit.load(root, seed, a, () if a == "home" else (module,), offset, seen,
                                     keep_openings=True) for a in (base, change)]
            rows = list(panel.audit.score(pair, versus=base))
            if rows[1].get("order_ms") is None:
                panel.audit.check_replay(pair[1], pair[0].path, observation=marker)
            for g, row in zip(pair, rows, strict=True):
                if g.seconds != 9000 or (seat is not None and g.seat != seat):
                    raise ValueError(f"wrong seat or duration on {g.path}")
                lines = list(panel.audit.LOG.path_lines(g.path/"game.log"))
                events = list(receipts(lines, g.seat, change, kinds))
                if events and (g.arm != change or g.roll_ms is None or events[0]["time"] < g.roll_ms):
                    raise ValueError(f"unexpected decision on {g.path}")
                forces = confirm.military(lines, row, costs, ships)
                losses = confirm.structures.breakdown(lines, row, completed=True, both=True)
                yield row | check(row, events) | forces | losses


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("policy", choices=RULES)
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--offsets", nargs="+", type=int, default=[0])
    parser.add_argument("--seat", type=int, choices=(1, 2))
    args = parser.parse_args()
    games = list(score(args.root, args.seeds, args.policy, args.offsets, args.seat))
    panel.write(args.output, games)
    print(len(games)//2, "pairs,", sum(bool(r["receipts"]) for r in games), "active,",
          sum(r.get("order_ms") is not None for r in games), "changed")
