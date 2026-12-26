"""Check standing-force purchases against accepted commands, field strength and age timing."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_batteries as battery
import copper_columns as columns
import copper_flank as flank
import copper_replacements as recovery

forces, after = recovery.forces, recovery.after
pressure, panel = forces.pressure, forces.panel
KEYS = "seed seat offset".split()
MINUTE = 60000


def purchases(lines, seat, names, *, maintain_guns=False):
    """Match each marker to a distinct, successful one-unit order at the same tick."""
    commands = Counter()
    for line in lines:
        if f" p{seat} next next." not in line or not any(
                tag in line for tag in ("next.cmd train ", "army.refill ", "field.replace ")):
            continue
        event = pressure.EVENT.match(line)
        if not event:
            raise ValueError("malformed training event")
        ms, verb = int(event[1]), event[4]
        body = event[5].partition(" |")[0].removeprefix("classic_lua ")
        d = pressure.game_log.kv(body)
        if verb == "next.cmd" and body.startswith("train "):
            if d["result"] == "ok" and d["n"] == d["b"] == "1":
                commands[ms, d["a"]] += 1
        elif verb == "next.print" and body.startswith(("army.refill ", "field.replace ")):
            if names.get(d["tech"]) != d["name"] or commands[ms, d["tech"]] <= 0:
                raise ValueError("replacement missing a distinct training receipt")
            commands[ms, d["tech"]] -= 1
            if int(d["field"]) < int(d["army"]):
                raise ValueError("paid training cannot reduce the field army")
            if body.startswith("army.refill "):
                special = maintain_guns and d["name"] in battery.march.GUNS and int(d["army"]) >= 24
                if (not 0 <= int(d["have"]) < int(d["want"]) <= int(d["target"]) <= int(d["cap"])
                        or int(d["field"]) >= int(d["target"]) and not special):
                    raise ValueError("purchase beyond quota")
            elif 2*int(d["field"]) >= int(d["start"]):
                raise ValueError("purchase with more than half the original force")
            yield dict(ms=ms, **d)


def first_different(left, right):
    """An early purchase can be added, skipped or replaced by a different class."""
    for a, b in zip_longest(left, right):
        if a != b:
            return min(d["ms"] for d in (a,b) if d is not None)
    return None


def first_joint(purchase, lines, seat):
    """A rider order can precede the first purchase when both changes are enabled."""
    times = [ms for ms, *_ in flank.launches(lines, seat)]
    if purchase is not None:
        times.append(purchase)
    return min(times, default=None)


def periods(start, end, goals):
    """A fixed response horizon and, where relevant, an additional common funding window."""
    if not 0 < start < end:
        raise ValueError("intervention outside common exposure")
    if len({(g["target"], g["request_ms"]) for g in goals}) != 1:
        raise ValueError("different saving plans before the intervention")
    if goals[0]["target"] is not None:
        yield "saving", min([end, start + 10*MINUTE] + [g["paid_ms"] for g in goals if g["paid_ms"]])
    for n in (5, 15):
        yield f"{n}m", min(end, start + n*MINUTE)


def dispatched(lines, seat, start, stop):
    """These are assignments. The same soldier can leave twice in a long window."""
    raid = push = march = guns = 0
    for ms, body, d in battery.march.decisions(lines, seat):
        if start <= ms < stop:
            if body.startswith("army.raid sent="):
                raid += int(d["sent"])
            elif body.startswith("army.push sent="):
                push += int(d["sent"])
    for (ms, _), team in battery.teams(lines, seat).items():
        if start <= ms < stop:
            march += len(team)
            guns += sum(name in battery.march.GUNS for name in team.values())
    return dict(raid_sent=raid, push_sent=push, march_sent=march, march_guns=guns)


def window(data, seat, names, start, stop, stamps, bookings, ships):
    lines, views, goal, deaths = data
    field = forces.observed(views, stamps)
    field.update(samples=len(stamps), covered_ms=sum(b-a for a, b in zip(stamps, stamps[1:]) if b-a < 31000))
    loss = [Counter(), Counter()]
    for ms, ours, values in deaths:
        if start <= ms < stop:
            loss[0 if ours else 1].update(values)
    amounts = after.amounts(lines, seat, start, stop, names)
    measures = after.dispatch.windows(lines, seat, start, stop)
    killers = [d[-1] for d in after.dispatch.casualties.deaths(lines, seat, stop) if start <= d[0] < stop]
    if len(killers) != measures["dead"]:
        raise ValueError("unmatched citizen deaths")
    measures.update(dead_to_ships=sum(k in ships for k in killers),
                    dead_to_guns=sum(k in battery.march.GUNS for k in killers))
    measures.update(dispatched(lines, seat, start, stop))
    count = sum(start <= b["ms"] < stop for b in bookings)
    return (dict(stop_ms=stop, refills=count, military=loss[0]["military"], enemy_military=loss[1]["military"],
                 exchange=loss[1]["military"]-loss[0]["military"]) | goal | field | measures | amounts)


def pairs(rows, base, trial):
    groups = {}
    if trial == base:
        raise ValueError("identical policies")
    for row in rows:
        key = tuple(int(row[k]) for k in KEYS)
        side = row["policy"]
        if key[1] not in (1, 2) or side in groups.setdefault(key, {}) or side not in (base, trial):
            raise ValueError("invalid or repeated policy for game")
        groups[key][side] = row
    for key, by_side in sorted(groups.items()):
        if len(by_side) != 2 or by_side[base]["sample_ms"] != by_side[trial]["sample_ms"]:
            raise ValueError("missing game or unmatched clocks")
        yield key, [by_side[base], by_side[trial]]


def collect(roots, games, base, trial, *, maintain_guns=False, both=False, joint=False, join=False):
    names = pressure.priority.units()
    prices = after.battles.exchange.prices()
    ships = after.battles.classes(after.battles.exchange.TREE.with_name("dbobjects.csv"))
    receipts, responses = [], []
    for key, rows in pairs(games, base, trial):
        seat = key[1]
        end = min(int(r["end_ms"]) for r in rows)
        info = dict(zip(KEYS, key, strict=True))
        paths = [panel.folder_for(roots[seat-1], r)/"game.log" for r in rows]
        sources = [list(forces.audit.LOG.path_lines(p)) for p in paths]
        paid = list(purchases(sources[1], seat, names, maintain_guns=maintain_guns))
        original = list(purchases(sources[0], seat, names))
        if original and not both:
            raise ValueError("unexpected standing order in control")
        start = first_different(original, paid)
        if joint:
            if first_joint(None, sources[0], seat) is not None:
                raise ValueError("unexpected flank formation in control")
            start = first_joint(start, sources[1], seat)
        if join:
            if next(columns.support(sources[0], seat, end), None):
                raise ValueError("unexpected reinforcement in control")
            first = next(columns.support(sources[1], seat, end), None)
            if start is not None and (not first or start < first["ms"]):
                raise ValueError("purchases differed before the first reinforcement")
            start = first and first["ms"]
        if start is None:
            if rows[1]["order_ms"]:
                raise ValueError(f"order changed without intervention {key}")
            continue
        if start != int(rows[1]["order_ms"] or -1):
            raise ValueError(f"first intervention and first order change disagree {key}")
        receipts.extend(info | dict(policy=base) | p for p in original)
        receipts.extend(info | dict(policy=trial) | p for p in paid)
        data = []
        for lines in sources:
            goal = forces.pending(pressure.training_gaps(lines, seat, names), start, end)
            losses = list(after.battles.observe(lines, seat, end-1, prices, ships))
            data.append((lines, forces.views(lines, seat), goal, losses))
        common = data[0][1].keys() & data[1][1].keys()
        for tag, stop in periods(start, end, [d[2] for d in data]):
            stamps = sorted(t for t in common if start <= t < stop)
            for i, row in enumerate(rows):
                measures = window(data[i], seat, names, start, stop, stamps, paid if i else original, ships)
                if tag == "saving" and measures["ages_paid"]:
                    raise ValueError("included age payment")
                responses.append(info | dict(policy=row["policy"], period=tag) | measures)
    return receipts, responses


def write(out, orders, fights):
    # The reserve can cover the whole response. A game without a new
    # purchase still contributes its deployment and combat observations.
    game = KEYS + ["policy"]
    panel.write(out, fights, game + (
        "period stop_ms refills military enemy_military exchange target request_ms paid_ms wait_ms "
        "censored last_ms field power age low exposed field_minutes samples covered_ms start_ms span_ms "
        "dead deposits metal lost_buildings enemy_dead enemy_deposits enemy_metal enemy_lost_buildings "
        "dead_to_ships dead_to_guns raid_sent push_sent march_sent march_guns trained_citizens "
        "trained_fishing trained_temple trained_other ages_paid").split())
    panel.write(out.with_suffix(".orders.csv"), orders,
                game + "ms name tech age have want army field target cap requested".split())


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("roots", type=Path, nargs=2)
    cli.add_argument("games", type=Path)
    cli.add_argument("out", type=Path)
    cli.add_argument("--baseline", default="home")
    cli.add_argument("--trial", required=True)
    cli.add_argument("--both", action="store_true", help="both strategies have standing orders")
    cause = cli.add_mutually_exclusive_group()
    cause.add_argument("--joint", action="store_true", help="trial also adds flanking to the control")
    cause.add_argument("--join", action="store_true", help="compare from the first reinforcement")
    cli.add_argument("--maintain-guns", action="store_true", help="allow a separate gun target behind at least 24 troops")
    args = cli.parse_args()
    with args.games.open(newline="") as source:
        orders, fights = collect(args.roots, csv.DictReader(source), args.baseline, args.trial,
                                  maintain_guns=args.maintain_guns, both=args.both, joint=args.joint, join=args.join)
    write(args.out, orders, fights)
    print(len(orders), "verified replacements,", len(fights)//2, "response pairs")
