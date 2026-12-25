"""Track the first accepted or refused order that changes, using equal windows in both games.

The event clock can land between economy samples. Count receipts, deposits
and deaths within the exact half-open window. Integrate positions only
between the first and last samples inside it and report the covered time.
"""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import training_receipt
import copper_dispatch as dispatch
import copper_spending as spending
import playtest_pressure as pressure

audit = dispatch.audit
battles = dispatch.confirm.battles
MINUTE = 60000


def position(samples, start, stop):
    inside = [v for v in samples if start <= v["ms"] < stop]
    result = dict(first_sample=inside[0]["ms"] if inside else None,
                  last_sample=inside[-1]["ms"] if inside else None, samples=len(inside))
    pairs = list(zip(inside, inside[1:]))
    if any(b["ms"] <= a["ms"] for a, b in pairs):
        raise ValueError("unordered economy samples")
    result["covered_ms"] = sum(b["ms"]-a["ms"] for a, b in pairs)
    for name in ("army", "workers", "working", "gather_gold", "gather_iron"):
        result["last_"+name] = inside[-1][name] if inside else None
        result[name+"_minutes"] = round(sum((a[name]+b[name])*(b["ms"]-a["ms"])
                                          for a, b in pairs)/(2*MINUTE), 3)
    return result


def amounts(lines, seat, start, stop, names):
    totals = Counter()
    for line in lines:
        if " next next.cmd " not in line:
            continue
        event = pressure.EVENT.match(line)
        if not event or int(event[2]) != seat or not start <= int(event[1]) < stop:
            continue
        msg = event[5]
        d = audit.LOG.kv(msg)
        if d["result"] != "ok":
            continue
        if msg.startswith("train "):
            name = names[d["a"]]
            key = ("citizens" if name in pressure.CITIZENS else "fishing" if "fishing_boat" in name
                   else "temple" if name in ("priest", "emissary", "prophet") else "other")
            totals[key] += training_receipt.accepted(d["n"], d["b"])
        elif msg.startswith("research ") and 0 < int(d["a"]) < 15:
            totals["ages"] += 1
    reported = spending.training(lines, seat, start, stop, names)
    if totals["citizens"] != reported["hired"] or sum(totals[k] for k in ("fishing", "temple", "other")) != reported["other_orders"]:
        raise ValueError("training receipt count changed")
    return {"trained_"+k: totals[k] for k in ("citizens", "fishing", "temple", "other")} | {"ages_paid": totals["ages"]}


def measure(root, row, start, end, windows, prices, ships, names):
    folder = dispatch.panel.folder_for(root, row)
    log = folder/"game.log"
    lines = list(audit.LOG.path_lines(log))
    seat = int(row["seat"])
    series = audit.bank.duel.read(log)[2]
    deaths = list(battles.observe(lines, seat, end-1, prices, ships))
    for mins in windows:
        stop = min(start+mins*MINUTE, end)
        record = dict(seed=int(row["seed"]), seat=seat, offset=int(row["offset"]),
                      policy=row["policy"], minutes=mins)
        record.update(dispatch.windows(lines, seat, start, stop))
        record.update(amounts(lines, seat, start, stop, names))
        for own, player, prefix in ((True, seat, ""), (False, 3-seat, "enemy_")):
            samples = position(series[player].values(), start, stop)
            loss = Counter()
            for ms, us, items in deaths:
                if us == own and start <= ms < stop:
                    loss.update(items)
            record.update({prefix+k:v for k, v in samples.items()})
            record.update({prefix+k:loss[k] for k in ("units", "military", "support", "tower", "troop", "raid")})
        record["exchange"] = record["enemy_military"]-record["military"]
        yield record


def collect(root, games, windows, original, trial):
    if any(t <= 0 for t in windows) or len(windows) != len(set(windows)):
        raise ValueError("expected different positive window lengths")
    prices = battles.exchange.prices()
    ships = battles.classes(battles.exchange.TREE.with_name("dbobjects.csv"))
    names = pressure.priority.units()
    groups = {}
    for row in games:
        key = tuple(row[k] for k in ("seed", "seat", "offset"))
        arm = row["policy"]
        if arm in groups.setdefault(key, {}):
            raise ValueError("duplicate game")
        groups[key][arm] = row
    for key, group in groups.items():
        if set(group) != {original, trial} or group[original]["sample_ms"] != group[trial]["sample_ms"]:
            raise ValueError(f"unpaired games on {key}")
        a, b = group[original], group[trial]
        start = b.get("order_ms")
        if start in (None, ""):
            continue
        start = int(start)
        end = min(int(r["end_ms"]) for r in (a, b))
        if start >= end:
            raise ValueError(f"decision outside the game on {key}")
        pair = []
        for r in (a, b):
            pair.append(list(measure(root, r, start, end, windows, prices, ships, names)))
        for u, v in zip(*pair, strict=True):
            if any(u[k] != v[k] for k in ("minutes", "first_sample", "last_sample", "samples",
                                         "span_ms", "covered_ms", "enemy_covered_ms")):
                raise ValueError(f"unmatched clocks on {key}")
            yield u
            yield v


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("games", type=Path)
    parser.add_argument("trial")
    parser.add_argument("--reference", default="home")
    parser.add_argument("--minutes", nargs="+", type=int, default=[2, 10, 20])
    args = parser.parse_args()
    with args.games.open() as f:
        rows = list(collect(args.bank, csv.DictReader(f), args.minutes, args.reference, args.trial))
    if rows:
        writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
