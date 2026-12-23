"""Compare Copper fishing requests and producer filters with the matching roll of the same opening."""
import argparse
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fleet as fleet
import copper_growth as growth
import copper_panel as panel
import copper_scores as audit
import matched_spending

MODULES = {"home": [], "busy": ["econ.lua"], "oars": ["econ.lua"], "late": ["econ.lua", "spears.lua"]}
for name in ("portfire", "porthold"):
    MODULES[name] = MODULES["late"] + ["units.lua"]

# Extreme rolls selected in the original panel. Keep the two trials for each map together.
SELECTED = {1228: (5, 10), 1233: (0, 10), 1235: (0, 5), 1240: (0, 5)}
RECEIPTS = ("dock.extra", "dock.wait", "dock.reopen")


def extra(arm, fields):
    have, want, idle, short, wood, price, working = (
        int(fields[k]) for k in ("have", "want", "idle", "short", "wood", "price", "working"))
    if not (0 < have < want and idle >= 0 and wood >= price > 0 and working > 0):
        raise ValueError("impossible extra fishing request")
    if arm == "busy" and idle == 0 and short > 0:
        return
    if arm == "oars" and wood >= price*4 and not (idle > 0 and short > 0):
        return
    raise ValueError("unexpected request or ordinary demand")


def notices(lines, seat, arm, copper, bronze):
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.print classic_lua dock." not in line:
            continue
        _, ms, player, _, _, _, name, rest = line.split(" ", 7)
        if name not in RECEIPTS or player != f"p{seat}":
            continue
        ms, fields = int(ms), audit.LOG.kv(rest)
        if copper is None or ms < copper:
            raise ValueError("request changed before Copper")
        if name == "dock.extra":
            if bronze and ms >= bronze:
                raise ValueError("extra request outside Copper")
            extra(arm, fields)
        elif arm not in ("portfire", "porthold") or int(fields["dock"]) <= 0:
            raise ValueError("unexpected excluded producer")
        elif name == "dock.wait":
            threat = fields["threat"]
            if int(fields["n"]) < 1 or (threat != "recent" if arm == "porthold" else not threat.isdigit()):
                raise ValueError("unexpected danger report")
        elif int(fields["ms"]) < 0:
            raise ValueError("negative wait")
        yield ms, name, fields


def checks(events, row):
    """Compare the first reported intervention against both order streams and the tick trace."""
    first = events[0][0] if events else None
    for k in ("order_ms", "opponent_ms", "tick_ms"):
        if row.get(k) is not None and (first is None or row[k] < first):
            raise ValueError(f"{k} diverged before the first dock intervention")
    if events and events[0][1] == "dock.reopen":
        raise ValueError("no earlier exclusion")
    for left, right in zip(events, events[1:]):
        if right[0] < left[0] or (right[1] == "dock.extra" and right[0]-left[0] < 30_000):
            raise ValueError("events out of order or request too early")
    active = [(ms, k, f) for ms, k, f in events if ms <= row["sample_ms"]]
    waits = [int(f["dock"]) for _, k, f in active if k == "dock.wait"]
    return dict(first_action_ms=first, extra_requests=sum(k == "dock.extra" for _, k, _ in active),
                exclusions=len(waits), excluded_docks=len(set(waits)),
                reopens=sum(k == "dock.reopen" for _, k, _ in active))


def passive(run, base):
    """Identical commands must reproduce the entire game, allowing only the candidate's diagnostics."""
    def events(g):
        for line in audit.extension_rows.events(g.path):
            if not any(f" p{g.seat} next next.print classic_lua {k} " in line for k in RECEIPTS):
                yield line
    if ((run.path/"ticks").read_bytes() != (base.path/"ticks").read_bytes()
            or any(a != b for a, b in zip_longest(events(run), events(base)))):
        raise ValueError(f"passive intervention did not repeat {run.path}")


def spending(lines, seat, end):
    clock, totals = matched_spending.spending(lines, seat, end)
    ships = sum(audit.LOG.five(audit.LOG.kv(line)["boats"])[1] for line in lines
                if line.startswith("EE-AI ") and f" p{seat} cp spend " in line and int(line.split()[1]) <= end)
    return clock, dict(spending_ms=clock[-1], spent_wood=totals["wood"], naval_wood=ships)


def measure(g, row, base, events=None):
    lines = list(audit.LOG.path_lines(g.path/"game.log"))
    end = row["sample_ms"]
    if events is None:
        events = list(notices(lines, g.seat, g.arm, g.roll_ms, g.game[3][g.seat].get(3)))
    stats = checks(events, row)
    if g is not base and row.get("order_ms") is None:
        passive(g, base)
    stats.update(fleet.measure(lines, g.seat, end))
    actions = growth.history(lines, g.seat, g.roll_ms or (end+1), end)
    stats.update({"copper_on_"+k: v for k, v in growth.counts(actions, end).items()})
    first = stats["first_action_ms"]
    stats["next_paid_ms"] = next((ms for ms, k, _, _ in actions if first and k == "fisher" and ms >= first), None)
    sample = g.game[2][g.seat][end//30_000]
    if sample["ms"] != end:
        raise ValueError("wrong stock sample")
    stats.update({k: sample[k] for k in ("boats", "wood", "food", "stock_wood", "stock_food")})
    clock, amounts = spending(lines, g.seat, end)
    return clock, stats | amounts


def study(root, maps, arms):
    seen, games, opening = {}, [], []
    for n, offsets in maps.items():
        runs = [audit.load(root, n, a, MODULES[a], offset, seen, keep_openings=True)
                for offset in offsets for a in arms]
        # Hold the clock fixed across both the arms and the rolls on a map.
        bases = {g.offset: g for g in runs if g.arm == arms[0]}
        clock = None
        for g, row in zip(runs, audit.score(runs, versus=arms[0]), strict=True):
            previous = clock
            clock, counts = measure(g, row, bases[g.offset])
            if previous and clock != previous:
                raise ValueError(f"spending samples differ on {n}")
            games.append(row | counts)
            key = dict(seed=n, seat=g.seat, offset=g.offset, policy=g.arm, roll_ms=g.roll_ms)
            if g.roll_ms:
                opening.extend(key | x for x in growth.checkpoints(g, row["sample_ms"]))
    return games, opening


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("study", choices=("selected", "port", "expand"))
    parser.add_argument("seeds", nargs="*", type=int)
    args = parser.parse_args()
    if args.study == "selected":
        if args.seeds:
            parser.error("selected has a fixed list of games")
        maps = SELECTED
    else:
        if not args.seeds or len(set(args.seeds)) != len(args.seeds):
            parser.error("specify distinct seeds")
        maps = dict.fromkeys(args.seeds, growth.OFFSETS)
    arms = ("late", "portfire", "porthold") if args.study == "port" else ("home", "busy", "oars")
    games, opening = study(args.root, maps, arms)
    args.output.mkdir(exist_ok=True)
    panel.write(args.output/"games.csv", games)
    panel.write(args.output/"opening.csv", opening, ["seed", "seat", "offset", "policy", "roll_ms", "minutes"])
