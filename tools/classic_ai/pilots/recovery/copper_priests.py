"""Measure Priest availability, accepted conversion orders and observed changes of owner."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_frontier as frontier
import priest_orders

audit = frontier.audit
pressure = frontier.pressure
OBSERVE = ("temple.swap", "vigil.start", "temple.unit")
CONVERT = ("temple.swap", "vigil.start", "vigil.end")
PRIESTS = ("priest", "emissary")


def availability(lines, seat, end):
    """Sampled combinations of units and times, never summed as different units."""
    seen = set()
    for line in lines:
        if "classic_lua temple.unit " not in line:
            continue
        event = pressure.EVENT.match(line)
        if not event or int(event[2]) != seat or event[4] != "next.print":
            raise ValueError("unexpected temple observer")
        ms = int(event[1])
        if ms >= end:
            continue
        data = pressure.game_log.kv(event[5].split(" |")[0])
        unit = int(data["id"])
        if (ms, unit) in seen or data["kind"] not in PRIESTS or data["owner"] not in ("engine", "lua"):
            raise ValueError("unexpected or duplicate priest")
        seen.add((ms, unit))
        power, distance = int(data["power"]), int(data["next"])
        radius = min(6, int(data["range"])//100)
        inside = int(data["inside"])
        if distance < -1 or inside not in (0, 1):
            raise ValueError("invalid observation")
        eligible = data["owner"] == "engine" and not inside and data["order"] == "idle" and power >= 50
        close = radius >= 0 and 0 <= distance <= radius**2
        yield dict(ms=ms, **data, eligible=int(eligible), close=int(close), opportunity=int(eligible and close))


def summarize(views):
    return dict(samples=len(views), distinct=len({r["id"] for r in views}),
                moving=sum(r["order"] == "move" for r in views),
                idle=sum(r["order"] == "idle" for r in views),
                busy=sum(r["order"] == "attack" for r in views),
                powered=sum(int(r["power"]) >= 50 for r in views),
                eligible=sum(r["eligible"] for r in views),
                close=sum(r["close"] for r in views),
                opportunities=sum(r["opportunity"] for r in views),
                ready=len({r["id"] for r in views if r["opportunity"]}))


def spending(lines, seat, end, names):
    """Use training receipts for recruitment and the actual goal on death."""
    counts = Counter()
    for line in lines:
        if " next.cmd train " not in line and " cp unit.death " not in line:
            continue
        event = pressure.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) >= end:
            continue
        d = pressure.game_log.kv(event[5])
        if event[4] == "next.cmd" and d["result"] == "ok":
            name = names[d["a"]]
            if name in PRIESTS or name == "prophet":
                counts[name] += int(d["b"])
        elif event[4] == "unit.death" and d["unit"] in PRIESTS:
            counts["lost"] += 1
            counts["died_"+d["goal"]] += 1
    return {k:counts[k] for k in (*PRIESTS, "prophet", "lost", "died_idle", "died_move", "died_attack")}


def score(bank, seeds):
    records = dict(games=[], observations=[], passive=[])
    names = pressure.priority.units()
    prices = priest_orders.raid_parties.prices()
    for seed in seeds:
        groups, _ = frontier.confirm.opening.load_openings(seed, {
            "home": (bank, ()), "minister": (bank, ("army.lua",)), "chantry": (bank, ("army.lua",))}, [0])
        home, passive, direct = (group[0] for group in groups.values())
        audit.check_replay(passive, home.path, observation=OBSERVE)
        end = min(max(g.game[2][g.seat]) for g in (home, direct))
        seat = home.seat
        before = audit.position(home, end)
        now = audit.position(direct, end)
        cutoff = before["sample_ms"]
        if now["sample_ms"] != cutoff:
            raise ValueError("different comparison clocks")
        control = list(audit.LOG.path_lines(passive.path/"game.log"))
        active = list(audit.LOG.path_lines(direct.path/"game.log"))
        report = priest_orders.observe(active, seat, prices=prices)
        first = report["first_order_ms"]
        diff = audit.compare(direct, home, earliest=first if first is not None else cutoff)
        if first is None:
            audit.check_replay(direct, home.path, observation=CONVERT)
        elif diff["order_ms"] != first:
            raise ValueError("a command changed before the first accepted conversion")
        where = dict(seed=seed, seat=seat)
        views = list(availability(control, seat, cutoff))
        records["observations"].extend(where | r for r in views)
        records["passive"].append(where | dict(cutoff=cutoff) | summarize(views))
        for row, lines in [(before, control), (now, active)]:
            ownership = priest_orders.observe(lines, seat, cutoff-1, prices=prices)
            spent = spending(lines, seat, cutoff, names)
            if ownership["spell_orders"] or ownership["post_checks"] or ownership["orders_to_towers"]:
                raise ValueError("conversion test included another temple experiment")
            if row is now:
                row.update(diff)
            records["games"].append(row | spent | {"temple_"+k:v for k, v in ownership.items()})
    return records


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("seeds", nargs="+", type=int)
    args = parser.parse_args()
    data = score(args.bank, args.seeds)
    args.out.mkdir(exist_ok=True, parents=True)
    for name, rows in data.items():
        frontier.panel.write(args.out/(name+".csv"), rows, ["seed", "seat"])
    with (args.out/"plan").open("w") as f:
        for item in frontier.confirm.opening.unfinished(data["games"], False):
            print(*item, file=f)
