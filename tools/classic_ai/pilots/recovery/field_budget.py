"""Match paid farm towers to stone spending, replacements and the rest of each town's budget."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import farm_capacity as farms
import field_cover


def starts(lines, seat, start, stop, *, full_crew=False, alarm=False):
    """Read the stone on the receipt. A proposal and a rejected build cost nothing."""
    proposal = payment = None
    towers, paid, sites, spent = set(), set(), set(), 0
    hits = Counter()
    for line in lines:
        if " next." not in line and " combat hit " not in line:
            continue
        if not (e := farms.windows.worker_orders.EVENT.match(line)):
            continue
        ms, who, kind, body = int(e[1]), int(e[2]), e[4], e[5]
        if who != seat or not start <= ms < stop:
            continue
        if kind == "hit":
            d = farms.log.kv(body)
            if d["source"] in paid and int(d["owner"]) == 3 - seat:
                hits[d["source"]] += 1
        elif kind == "next.print" and body.startswith("classic_lua tower.fields "):
            d = farms.log.kv(body)
            # Earlier pilots recorded the elapsed time. The live rule
            # stores the expiry so the builder only needs one clock.
            age = 900000 + ms - int(d["until"]) if "until" in d else d.get("since")
            proposal = ms, d["site"], int(d["s"]), int(d["workers"]), int(d["covered"]), age
        elif kind == "next.cmd" and body.startswith("build "):
            payment = None
            d = farms.log.kv(body)
            if d["result"] == "ok" and 1 <= int(d["n"]) <= 3:
                payment = ms, d["b"], int(d["s"]), proposal if proposal and proposal[0] == ms else None
            proposal = None
        elif kind == "next.print" and body.startswith("classic_lua build.start "):
            if body.startswith("classic_lua build.start b_guard_tower_"):
                if (not payment or payment[0] != ms or int(payment[1]) <= 0 or payment[1] in towers):
                    raise ValueError("missing or duplicate tower order")
                _, tower, balance, plan = payment
                towers.add(tower)
                if plan:
                    if not 4 <= plan[4] <= plan[3]:
                        raise ValueError("invalid staffed farm coverage")
                    if full_crew and plan[3] != plan[4]:
                        raise ValueError("paid tower left staffed fields uncovered")
                    if alarm and (plan[5] is None or not 0 <= int(plan[5]) < 900000):
                        raise ValueError("missing or expired farm alarm")
                    cost = plan[2] - balance
                    if cost <= 0:
                        raise ValueError("expected a paid tower")
                    spent += cost
                    sites.add(plan[1])
                    paid.add(tower)
            payment = proposal = None
    return dict(tower_orders=len(towers), field_orders=len(paid), field_stone=spent,
                field_repeats=len(paid)-len(sites), field_hits=hits.total(), towers_with_hits=len(hits))


def budget(lines, seat, start, stop):
    totals = farms.military_budget(lines, seat, start, stop)
    buildings = Counter()
    for line in lines:
        if " cp spend " not in line or not (e := farms.windows.worker_orders.EVENT.match(line)):
            continue
        if int(e[2]) == seat and start <= int(e[1]) < stop:
            fields = farms.log.kv(e[5].partition(" |")[0])
            buildings.update(dict(zip(("food", "wood", "stone", "gold", "iron"),
                                      farms.log.five(fields["buildings"]), strict=True)))
    if sum(buildings.values()) != totals["spent_buildings"]:
        raise ValueError("construction payments do not add up")
    return totals | dict(building_stone=buildings["stone"])


def compare(roots, rows, horizons=(300, 900, 1800, 0)):
    draws = field_cover.assault_draws
    for key, pair in draws.decisions(rows):
        seed, seat, at, count = key
        policy = pair[1]["policy"]
        expected = {"watchFields": "home", "rushFields": "home", "safeFieldGap": "safePlots", "safeFieldAll": "safePlots",
                    "safeFieldAlarm": "safePlots"}
        if pair[0]["policy"] != expected.get(policy):
            raise ValueError("expected the fallback tower comparison")
        logs = [draws.draw_lines(roots, key, row) for row in pair]
        plan = field_cover.tower_order(logs[1], seat, at)
        end = field_cover.shared_end(pair, at)
        losses = [farms.deaths(log, seat, at, end, int(row["land_combat_deaths"]))
                  for log, row in zip(logs, pair, strict=True)]
        if losses[0]["dead_prior"] != losses[1]["dead_prior"]:
            raise ValueError("different losses before the order")
        for seconds in horizons:
            stop = at + seconds * 1000 if seconds else end
            if stop > end:
                continue
            clock = None
            for i, (source, lines) in enumerate(zip(pair, logs, strict=True)):
                payments = starts(lines, seat, at, stop, full_crew=source["policy"] == "safeFieldAll",
                                  alarm=source["policy"] in ("safeFieldAlarm", "watchFields", "rushFields"))
                if bool(payments["field_orders"]) != bool(i):
                    raise ValueError("farm tower on the wrong side")
                row = dict(seed=seed, seat=seat, order_ms=at, count=count, draws=pair[0]["draws"],
                           policy=source["policy"], first_tower=plan["tower"] if i else None,
                           seconds=seconds, observed_ms=stop-at, **payments, **budget(lines, seat, at, stop),
                           **farms.facts(lines, seat, at, stop), **farms.windows.deliveries(lines, seat, at, stop),
                           **{k: None if seconds else v for k, v in losses[i].items()})
                selected = row["sample_at"], row["from_ms"], row["through_ms"]
                if clock and clock != selected:
                    raise ValueError("inconsistent player samples")
                clock = selected
                yield row


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path)
    parser.add_argument("roots", nargs=2, type=Path)
    args = parser.parse_args()
    with args.games.open() as stream:
        data = list(compare(args.roots, list(csv.DictReader(stream))))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(data[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
