"""Trace metal balances and purchases during observed interruptions to Bronze saving."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_temple as town

KEYS = ("seed", "seat", "offset", "policy", "sample_ms")
RELEASE = "next next.print classic_lua reserve.release "
LINE = "next next.print classic_lua reserve.line "


def events(lines, seat, end):
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, who, body = line.split(" ", 3)
        if who != f"p{seat}" or int(ms) > end:
            continue
        stock = town.orders.STOCK.search(body)
        if stock:
            yield int(ms), body, tuple(map(int, stock.groups()))


def signals(records):
    """Retain a queue limit only if the town has just sounded an evacuation."""
    last = None
    pulls = None
    gates = []
    first = None
    for ms, body, stock in records:
        if " next.print classic_lua militia.evacuate " in body:
            last = ms
            pulls = int(town.audit.LOG.kv(body)["workers"])
        if body.startswith(RELEASE) and first is None:
            m = town.audit.LOG.kv(body)
            if m["kind"] not in ("gold", "iron") or int(m[m["kind"]]) != 0 or int(m["need"]) <= 0:
                raise ValueError("unexpected metal release")
            first = dict(release_ms=ms, kind=m["kind"], miners_gold=int(m["gold"]), miners_iron=int(m["iron"]),
                         release_gold=stock[3], release_iron=stock[4], fled_ms=last, pulled=pulls)
        if body.startswith(LINE):
            d = town.audit.LOG.kv(body)
            room, queue = int(d["room"]), int(d["queue"])
            if (int(d["fled"]) != last or not 0 <= ms-last < 60_000 or d["kind"] not in ("gold", "iron")
                    or not 0 <= room < int(d["n"]) or (queue >= 2) != (room == 0)):
                raise ValueError("invalid queue limit")
            gates.append(ms)
    return dict(first or {}, limits=len(gates), limit_ms=gates[0] if gates else None)


def window(records, start, seconds):
    """Use the last logged balance before the cutoff. Include all receipts in the changed update."""
    stop = start + seconds*1000
    paid, deliveries = Counter(), Counter()
    first = {}
    last = None
    for ms, body, stock in records:
        if ms < start or ms >= stop:
            continue
        last = stock
        if body.startswith("next next.cmd train "):
            r = town.orders.TRAIN.match(body)
            if not r or (r[4] == "ok" and (int(r[1]) < 1 or r[1] != r[3])):
                raise ValueError("unexpected training receipt")
            if r[4] == "ok":
                paid[int(r[2])] += int(r[1])
        if body.startswith("- deposit "):
            d = town.orders.DEPOSIT.match(body)
            if not d:
                raise ValueError("missing deposit amount")
            if d[1] in ("5", "6"):
                key = "gold" if d[1] == "5" else "iron"
                first.setdefault(key, ms)
                deliveries[key] += int(d[2])
    if last is None:
        raise ValueError("no balance in decision window")
    data = dict(gold=last[3], iron=last[4], troops=sum(paid[t] for t in town.TROOPS),
                temple=sum(paid[t] for t in town.TEMPLE))
    data.update({v: paid[k] for k, v in town.TROOPS.items()})
    for r in ("iron", "gold"):
        data["deposited_"+r] = deliveries[r]
        data["first_"+r+"_ms"] = first.get(r)
    return {f"sec{seconds}_{k}": v for k, v in data.items()}


def report(root, rows, anchor):
    """Compare each offset at its own reference release or first changed order."""
    groups = {}
    for r in rows:
        n, s, i = (int(r[k]) for k in KEYS[:3])
        g = groups.setdefault((n, s, i), {})
        if r["policy"] in g:
            raise ValueError("duplicate game")
        g[r["policy"]] = r
    for (n, s, i), group in groups.items():
        if anchor not in group or len(group) < 2 or len({r["sample_ms"] for r in group.values()}) != 1:
            raise ValueError("unmatched reference or sample clock")
        end = int(group[anchor]["sample_ms"])
        records, meta = {}, {}
        for arm, r in group.items():
            log = root/f"rng{arm}{i:02d}"/str(n)/"game.log"
            records[arm] = list(events(town.audit.LOG.path_lines(log), s, end))
            meta[arm] = signals(records[arm])
        change = group[anchor]
        if anchor in ("line", "front", "cadence"):
            start = int(change["order_ms"]) if change.get("order_ms") else None
            if start and start < end and (not meta[anchor]["limits"] or meta[anchor]["limit_ms"] > start):
                raise ValueError("changed before the first queue limit")
        else:
            start = meta[anchor].get("release_ms")
        for arm, data in records.items():
            record = {k: group[arm][k] for k in KEYS} | meta[arm] | dict(start_ms=start)
            for seconds in (30, 120, 600):
                if start is not None and start + 1000*seconds <= end:
                    record.update(window(data, start, seconds))
            yield record


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("games", type=Path)
    p.add_argument("anchor")
    p.add_argument("output", type=Path)
    args = p.parse_args()
    data = town.panel.stats.read([args.games])
    town.panel.write(args.output, list(report(args.root, data, args.anchor)))
