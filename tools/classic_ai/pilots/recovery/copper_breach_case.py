"""Repeat the order for two Sampsons to breach a settlement, perturbing the draws at contact."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_dispatch as dispatch
import copper_pursuit as pursuit
import copper_weapon_targets as weapons
import copper_after as after

audit, panel = pursuit.audit, pursuit.panel
SEED, SEAT, AT, GROUP, TARGET = 1727, 2, 3950094, 16, 16777320
PAIR = ("weapons", "breach")
UNITS = (33555342, 33555348)
BARRACKS = 16777232
ENTRY = b"local function group_step(g, view, mem, classic_land)\n"


def tag(arm, count):
    if arm not in PAIR or not 0 <= count <= 10:
        raise ValueError("unknown case")
    return f"{arm}case{count}" if count else arm


def inject(original, count):
    if original.count(ENTRY) != 1 or not 1 <= count <= 10:
        raise ValueError("expected one group step and one to ten draws")
    extra = f"""    if g.id == {GROUP} and view.time == {AT} then
        local draws = {{}}
        for i = 1, {count} do draws[i] = ai.random(0, 65535) end
        print(string.format("classic_lua rng.breach n={count} draws=%s", table.concat(draws, ",")))
    end
"""
    return original.replace(ENTRY, ENTRY+extra.encode())


def prepare(baseline, change, main, out):
    for path, arm in zip((baseline, change), PAIR, strict=True):
        for count in range(1, 11):
            root = out/("rng"+tag(arm, count)+"00")
            (root/"lib").mkdir(parents=True)
            (root/"lib"/"groups.lua").write_bytes(inject(path.read_bytes(), count))
            (root/"main.lua").write_bytes(main.read_bytes())


def draws(lines, count):
    events = list(pursuit.events(lines, SEAT, ("rng.breach",)))
    if not count and not events:
        return []
    if len(events) != 1 or events[0][0] != AT or int(events[0][2]["n"]) != count:
        raise ValueError("wrong draw event")
    values = [int(k) for k in events[0][2]["draws"].split(",")]
    if len(values) != count or any(not 0 <= v <= 65535 for v in values):
        raise ValueError("invalid draws")
    return values


def attack(lines):
    first = [d for d in dispatch.choices(lines, SEAT, "breach") if int(d["time"]) <= AT]
    if (tuple(d["unit"] for d in first) != UNITS or
            any(d["time"] != AT or d["site"] != TARGET or d["target"] != "b_settlement"
                or d["kind"] != "inf02_sampson" for d in first)):
        raise ValueError("wrong initial order")
    return first


def source(g):
    engine = audit.bank.duel.ENGINES[SEAT-1]
    return (g.path/"scripts"/engine/"trial_groups.lua").read_bytes()


def sites(lines, stop):
    """Separate the chosen wood drop-off from the barracks hit on the original route."""
    damage, receipts, lost, orders = Counter(), Counter(), {}, Counter()
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, clock, player, rest = line.split(" ", 3)
        at = int(clock)
        if at < AT-300000 or at >= stop:
            continue
        hit = weapons.HIT.match(rest)
        if at >= AT and player == "p2" and hit and int(hit[1]) in UNITS and hit[3] == "1":
            damage[int(hit[2])] += int(hit[4])
        if player != "p1":
            continue
        receipt = weapons.DEPOSIT.match(rest)
        if receipt and int(receipt[1]) == TARGET:
            d = audit.LOG.kv(rest.partition(" |")[0])
            res = {3:"wood", 5:"metal", 6:"metal"}.get(int(d["res"]), "other")
            receipts[("prior_" if at < AT else "")+res] += int(d["amount"])
        if at < AT:
            continue
        if rest.startswith("next next.cmd repair "):
            d = audit.LOG.kv(rest.partition(" |")[0])
            if d["result"] == "ok":
                orders[int(d["a"])] += 1
        if rest.startswith("cp building.lost "):
            d = audit.LOG.kv(rest.partition(" |")[0])
            unit = int(d["id"])
            if unit in (TARGET, BARRACKS):
                expected = "b_settlement" if unit == TARGET else "b_barracks"
                if d["unit"] != expected or unit in lost:
                    raise ValueError("invalid structure loss")
                lost[unit] = at
    result = {k:receipts[k] for k in ("prior_wood", "prior_metal", "prior_other", "wood", "metal", "other")}
    for name, unit in (("settlement", TARGET), ("barracks", BARRACKS)):
        result.update({name+"_lost":lost.get(unit), name+"_damage":damage[unit],
                       name+"_repairs":orders[unit]})
    return result


def score(bank, counts):
    if not counts or counts[0] != 0 or counts != sorted(set(counts)):
        raise ValueError("include the original comparison and use distinct, increasing counts")
    seen, originals = {}, {}
    names = pursuit.forces.pressure.priority.units()
    prices = after.battles.exchange.prices()
    ships = after.battles.classes(after.battles.exchange.TREE.with_name("dbobjects.csv"))
    for count in counts:
        pair, logs = [], []
        for arm in PAIR:
            g = audit.load(bank, SEED, tag(arm, count), ("lib/groups.lua",), 0, seen)
            if g.seat != SEAT or g.seconds != 9000:
                raise ValueError("wrong seat or duration")
            if count:
                if source(g) != inject(source(originals[arm]), count):
                    raise ValueError("other changes to group script")
                audit.compare(g, originals[arm], earliest=AT)
            else:
                originals[arm] = g
            lines = list(audit.LOG.path_lines(g.path/"game.log"))
            for i, value in enumerate(draws(lines, count)):
                audit.same(seen, ("at_contact", i), value, g.path)
            logs.append(lines)
            pair.append(g)
        diff = audit.compare(pair[1], pair[0], earliest=AT)
        if diff["order_ms"] != AT:
            raise ValueError("different first order")
        orders = attack(logs[1])
        clock = min(max(g.game[2][SEAT]) for g in pair)
        rows = [audit.position(g, clock) | dict(extra=count, order_ms=AT) for g in pair]
        if rows[0]["sample_ms"] != rows[1]["sample_ms"]:
            raise ValueError("different clocks")
        stop = min(r["end_ms"] for r in rows)
        for r, lines in zip(rows, logs, strict=True):
            yield "games", r
            for minutes in (2, 10, 20):
                until = min(stop, AT+60000*minutes)
                yield "sites", dict(extra=count, policy=r["policy"], minutes=minutes, stop_ms=until) | sites(lines, until)
            for d in orders:
                yield "units", dict(extra=count, policy=r["policy"]) | d | weapons.activity(
                    lines, SEAT, d, min(stop, AT+600000))
        windows = [after.measure(bank, r, AT, stop, [2, 10, 20], prices, ships, names) for r in rows]
        for window in zip(*windows, strict=True):
            for row in window:
                yield "after", row | dict(extra=count)
        for row in pursuit.forces.summary(bank, rows, [2, 10, 20, 50], names):
            yield "forces", row | dict(extra=count)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    make = sub.add_parser("prepare")
    for name in ("baseline", "change", "main", "out"):
        make.add_argument(name, type=Path)
    run = sub.add_parser("score")
    for name in ("bank", "out"):
        run.add_argument(name, type=Path)
    run.add_argument("counts", type=int, nargs="+")
    args = parser.parse_args()
    if args.action == "prepare":
        prepare(args.baseline, args.change, args.main, args.out)
    else:
        data = dict(games=[], units=[], sites=[], after=[], forces=[])
        for k, row in score(args.bank, args.counts):
            data[k].append(row)
        args.out.mkdir(parents=True, exist_ok=True)
        for k, rows in data.items():
            panel.write(args.out/(k+".csv"), rows)
            print(k, len(rows))
