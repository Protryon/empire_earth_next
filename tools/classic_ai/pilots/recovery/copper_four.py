"""Compare four emergency guards against uncapped recruitment and ordinary Classic."""
import argparse
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_openings as opening
import copper_relief as relief
import copper_scores as audit


def change_time(baseline, proposal, limited):
    if limited:
        if proposal != baseline[:4]:
            raise ValueError("payment time, unit, budget or stock differed before the cap")
        return baseline[4][0] if len(baseline) >= 5 else None
    if baseline or len(proposal) > 4:
        raise ValueError("unexpected emergency guard")
    return proposal[0][0] if proposal else None


def comparison(root, seed, offsets, limited, draft):
    if not limited and (draft or offsets != [0]):
        raise ValueError("use offset zero and the ordinary opening for the wider check")
    original = ("teamwatchman" if draft else "watchman") if limited else "home"
    trial = "teamfour" if draft else "four"
    modules = ("units.lua", "explore.lua") if draft else ("units.lua",)
    games, _ = opening.load_openings(seed, {original: (root, modules if limited else ()), trial: (root, modules)},
                                    offsets, single=(original,))
    base = games[original][0]
    if len(offsets) > 1 and (base.roll_ms or not games[trial][0].roll_ms):
        raise ValueError("vary offsets only when the cap allows Copper")
    end = min(max(g.game[2][base.seat]) for group in games.values() for g in group.values())
    clock = base.game[2][base.seat][end]["ms"]
    history = []
    for g in [base, *games[trial].values()]:
        orders = []
        report = relief.payments(audit.LOG.path_lines(g.path/"game.log"), g.seat, receipts=orders)
        if g is base:
            history = orders
            start = orders[4][0] if limited and len(orders) >= 5 else None
        else:
            start = change_time(history, orders, limited)
            if start is None:
                audit.check_replay(g, base.path)
        change = audit.compare(g, base, earliest=start or clock)
        if start is not None and g is not base and (change["order_ms"] != start or
                                                   start >= (g.roll_ms or 10**12)):
            raise ValueError("orders and emergency purchase times differ")
        row = audit.position(g, end)
        if row["sample_ms"] != clock:
            raise ValueError("unequal clocks")
        before, after = {}, {}
        if start and start < clock:
            before, after = (relief.relief_window(game, start, clock) for game in (base, g))
            if before["samples"] != after["samples"]:
                raise ValueError("unequal comparison windows")
        ages = g.game[3][g.seat]
        record = dict(reference=original, action_ms=start, got_copper_ms=ages.get(2), got_bronze_ms=ages.get(3),
                      compared_ms=min(600_000, clock-start) if before else None)
        for prefix, data in [("before_", before), ("after_", after)]:
            record.update({prefix+k: value for k, value in data.items()})
        yield row | change | report | record


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("seeds", nargs="+", type=int)
    p.add_argument("--offsets", type=int, nargs="+", default=[0])
    p.add_argument("--watchman", action="store_true")
    p.add_argument("--draft", action="store_true")
    group = p.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true")
    group.add_argument("--longer", type=Path)
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or args.offsets[0] != 0 or sorted(set(args.offsets)) != args.offsets:
        p.error("use distinct seeds and increasing offsets starting at zero")
    rows = [r for seed in args.seeds for r in comparison(args.root, seed, args.offsets, args.watchman, args.draft)]
    opening.output(rows, {r["policy"]: args.root for r in rows}, stalled=len(args.offsets) > 1,
                   reference=rows[0]["reference"], plan=args.plan, longer=args.longer)
