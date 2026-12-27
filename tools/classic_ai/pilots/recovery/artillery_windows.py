"""Measure a paid floor for artillery from the first accepted supplemental order."""
from functools import cache
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_batteries as batteries
import transfer_stops as stops

march = batteries.march
FORT = ("b_guard_tower_", "b_wall_", "b_gate_")
EXTRA = "next next.print classic_lua gun.extra "


@cache
def catalog():
    return stops.town.troops.catalog(stops.town.exchange.TREE)


def receipts(lines, seat, end, classes):
    """Match a marker to exactly one previously accepted single order."""
    guns, extra = [], []
    receipt = None
    orders = stops.town.troops.orders
    for line in lines:
        if f" p{seat} " not in line or not (m := stops.town.local_bank.TRACE.match(line)) or int(m[2]) != seat:
            continue
        ms, body = int(m[1]), m[3]
        if ms > end:
            break
        if body.startswith("next next.cmd "):
            receipt = None
            order = orders.TRAIN.match(body)
            if order and order[4] == "ok" and classes.get(int(order[2])) in march.GUNS:
                qty, tech, count = map(int, order.group(1, 2, 3))
                guns.extend([ms] * orders.training_receipt.accepted(qty, count))
                stock = orders.STOCK.search(body)
                if qty == count == 1 and stock:
                    receipt = (ms, tech, int(stops.game_log.kv(body)["first"]), stock.groups())
        elif body.startswith(EXTRA):
            fields = stops.game_log.kv(body)
            tech = int(fields["tech"])
            stock = orders.STOCK.search(body)
            if (not receipt or receipt[:2] != (ms, tech) or not stock or receipt[3] != stock.groups()
                    or classes[tech] != fields["name"]):
                raise ValueError("artillery marker without matching payment")
            extra.append((ms, tech, receipt[2], int(fields["field"])))
            receipt = None
    return guns, extra


def engagement(lines, seat, end):
    """Track artillery identified by a typed departure or an observed volley, including older guns."""
    departures, seen = [], {}
    for (ms, group), roster in batteries.teams(lines, seat).items():
        if ms >= end:
            continue
        guns = {uid for uid, name in roster.items() if name in march.GUNS}
        for uid in guns:
            seen[uid] = min(ms, seen.get(uid, ms))
        departures.append((ms, group, guns))
    targets = {}
    for ms, _, data in march.decisions(lines, seat, prefixes=("fort.volley ",)):
        if ms < end and data["type"].startswith(FORT):
            target, uid = data["target"], data["gun"]
            targets.setdefault(target, ms)
            seen[uid] = min(ms, seen.get(uid, ms))
    hits, losses = [], []
    for ms, player, verb, _, d in march.escort.events(lines, end):
        if verb == "hit" and player == seat and int(d["owner"]) == 3-seat:
            if seen.get(d["source"], end) <= ms:
                hits.append((ms, d["source"], d["victim"]))
        if (verb == "building.lost" and player == 3-seat and d["built"] == "1"
                and int(d["last_owner"]) == seat and d["unit"].startswith(FORT)):
            targets.setdefault(d["id"], ms)
            losses.append((ms, d["unit"], seen.get(d["last"], end) <= ms))
    return departures, targets, hits, losses


def activity(fight, purchases, start, stop):
    departures, targets, hits, losses = fight
    paid, extras = purchases
    rows = [guns for ms, _, guns in departures if start <= ms < stop]
    # Only count targets identified by the end of this interval.
    shots = [(uid, target) for ms, uid, target in hits if start <= ms < stop and targets.get(target, stop) < stop]
    down = [(kind, gun) for ms, kind, gun in losses if start <= ms < stop]
    return dict(ordered=sum(start <= t < stop for t in paid), extra=sum(start <= r[0] < stop for r in extras),
                marches=len(rows), armed=sum(bool(g) for g in rows), guns=len(set().union(*rows)),
                firing=len({uid for uid, _ in shots}), hits=len(shots), struck=len({target for _, target in shots}),
                forts=len(down), towers=sum(kind.startswith(FORT[0]) for kind, _ in down),
                gun_kills=sum(gun for _, gun in down))


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / r["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    purchases = [receipts(lines, seat, end, catalog()) for lines in logs]
    if purchases[0][1]:
        raise ValueError("unexpected supplemental purchase by control")
    order = purchases[1][1][0] if purchases[1][1] else (None,) * 4
    start, tech, producer, field = order
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    stops.town.joined_fights.verify_ticks(*ticks, start)
    for row, lines, paid in zip((a, b), logs, purchases, strict=True):
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, at_ms=start, tech=tech, producer=producer, field=field)
        if start is not None:
            fight = engagement(lines, seat, end)
            for seconds in (600, 1200, 2400, "end"):
                stop = end if seconds == "end" else start + 1000 * seconds
                if stop <= end:
                    measures = activity(fight, paid, start, stop)
                    measures.update(stops.town.window(lines, seat, start, stop, prices))
                    result.update({f"{key}_{seconds}": value for key, value in measures.items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
