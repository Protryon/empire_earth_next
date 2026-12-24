"""Measure research spending, actual receipts and work rates around each first gathering upgrade."""
import argparse
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_orders as orders
import copper_panel as panel
import tech_audit

LOG = panel.audit.LOG
TRIAL = "next next.print classic_lua trial.metals "
REQUEST = "next next.print classic_lua mining.request "
AXE = "next next.print classic_lua axe.request "
RES = {3: "wood", 5: "gold", 6: "iron"}
METALS = {4091: 5, 4092: 6, 6050: 5, 6093: 6, 9000: 5, 9030: 6, 12059: 5, 12058: 6, 14028: 5, 14029: 6}
HAND_AXE = 3061
MATERIAL = METALS | {HAND_AXE: 3}
KEYS = ("seed", "seat", "offset", "sample_ms")
TEN = 600_000


@dataclass
class History:
    requests: list
    payments: list
    samples: list
    loads: list
    refused: Counter


def funds(body):
    stock = orders.STOCK.search(body)
    if not stock:
        raise ValueError("missing stock at mining decision")
    return tuple(map(int, stock.groups()))


def history(lines, seat, stop, *, wood=False):
    """Count all accepted upgrades, including ones the normal research manager selected."""
    records = History([], [], [], [], Counter())
    last = -1
    prefixes = (AXE,) if wood else (TRIAL, REQUEST)
    choices = (HAND_AXE,) if wood else METALS
    relevant = (*prefixes, " - deposit ", "next.cmd research ")
    for line in lines:
        if f" p{seat} " not in line:
            continue
        if line.startswith("EE-GAME ") and " sample " in line:
            _, time, who, event, values = line.split(maxsplit=4)
            if who != f"p{seat}" or event != "sample":
                continue
            ms = int(time)
            gather = LOG.five(LOG.kv(values)["gather"])
            if len(gather) != 5 or min(gather) < 0 or (records.samples and ms <= records.samples[-1][0]):
                raise ValueError("invalid worker sample")
            records.samples.append((ms, {i: gather[i-2] for i in RES}))
            if ms == stop:
                return records
            continue
        if not line.startswith("EE-AI ") or not any(s in line for s in relevant):
            continue
        _, time, who, body = line.split(maxsplit=3)
        if who != f"p{seat}":
            continue
        ms = int(time)
        if not last <= ms <= stop:
            raise ValueError("event out of order or beyond the final sample")
        last = ms
        if body.startswith(prefixes):
            data = LOG.kv(body)
            tech, workers = int(data["id"]), int(data["workers"])
            if tech not in choices or workers < (16 if wood else 8):
                raise ValueError("invalid Hand Axe selection" if wood else "invalid mining selection")
            records.requests.append((ms, tech, workers, funds(body)))
        elif body.startswith("next next.cmd research "):
            m = tech_audit.ORDER.match(body)
            if not m:
                raise ValueError("unrecognized research order")
            tech = int(m[2])
            if tech in choices:
                if m[3] == "ok":
                    if m[4] != "none":
                        raise ValueError("accepted research with an error")
                    records.payments.append((ms, tech, funds(body)))
                else:
                    records.refused[tech] += 1
        elif body.startswith("- deposit "):
            data = LOG.kv(body)
            unit, kind, store, carried, credit = (int(data[k]) for k in ("unit", "res", "store", "carried", "amount"))
            if not 2 <= kind <= 6 or min(carried, credit) < 0 or int(data["t"]) != ms:
                raise ValueError("invalid load")
            records.loads.append((ms, unit, kind, store, carried, credit))
    raise ValueError("missing final sample")


def label(tech):
    name = RES[MATERIAL[tech]]
    return {"material" if tech == HAND_AXE else "metal": name}


def ledger(h):
    """Allow selections and accepted orders to differ. Never credit an earlier ordinary purchase to a trial."""
    unused = list(h.requests)
    results = []
    for ms, tech, stock in h.payments:
        request = next((r for r in unused if r[1] == tech and r[0] <= ms), None)
        if request:
            unused.remove(request)
        results.append((request, tech, ms, stock))
    results.extend((r, r[1], None, None) for r in unused)
    for request, tech, ms, stock in results:
        item = dict(tech=tech, **label(tech), paid_ms=ms, request_ms=None, workers=None,
                    request_stock=None, waited_ms=None, after=None, below_margin=None)
        if request:
            item.update(request_ms=request[0], workers=request[2], request_stock="/".join(map(str, request[3])),
                        waited_ms=ms-request[0] if ms is not None else None)
        if ms is not None:
            item.update(after="/".join(map(str, stock)), below_margin=int(stock[0] < 150 or stock[1] < 100))
        yield item


def rate(h, resource, start, end):
    """Estimate worker time by carrying assignments forward until the next half-minute report."""
    if start < h.samples[0][0] or end > h.samples[-1][0] or start >= end:
        raise ValueError("missing rate interval")
    worker_ms = 0
    for (t, crew), (next_t, _) in zip(h.samples, h.samples[1:]):
        duration = min(next_t, end) - max(t, start)
        if duration > 0:
            worker_ms += duration * crew[resource]
    previous = {}
    cycles = []
    total = carried = loads = 0
    for ms, unit, kind, store, quantity, credit in h.loads:
        if not start <= ms < end:
            continue
        old = previous.get(unit)
        previous[unit] = ms, kind, store, quantity
        if kind != resource:
            continue
        total += credit
        carried += quantity
        loads += 1
        # Compare complete, consecutive loads. A different material, a partial
        # trip or a different destination breaks the sequence for this worker.
        if old and old[1:] == (resource, store, 15) and quantity == 15:
            cycles.append(ms-old[0])
    return dict(loads=loads, credit=total, carried=carried, worker_ms=worker_ms,
                per_minute=round(carried*60_000/worker_ms, 4) if worker_ms else None,
                cycles=len(cycles), median_ms=median(cycles) if cycles else None)


def intervals(pair, trial, *, wood=False):
    for tech in ((HAND_AXE,) if wood else (4091, 4092)):
        paid = next((ms for ms, t, _ in pair[trial].payments if t == tech), None)
        if paid is None:
            continue
        for phase, start in (("prior", paid-TEN), ("after", paid+120_000)):
            end = start + TEN
            for arm, h in pair.items():
                own = next((ms for ms, t, _ in h.payments if t == tech), None)
                complete = h.samples[0][0] <= start and end <= h.samples[-1][0]
                values = rate(h, MATERIAL[tech], start, end) if complete else {}
                yield dict(policy=arm, tech=tech, **label(tech), paid_ms=paid, own_ms=own,
                           phase=phase, start_ms=start, stop_ms=end, complete=int(complete), **values)


def analyze(root, rows, trial, other=None, *, wood=False):
    pairs = {}
    purchases, windows, totals = [], [], []
    for row in rows:
        key = tuple(int(row[k]) for k in KEYS)
        group = pairs.setdefault(key, {})
        if row["policy"] in group:
            raise ValueError("duplicate game in mining audit")
        group[row["policy"]] = row
    for key, group in sorted(pairs.items()):
        seed, seat, offset, stop = key
        identity = dict(zip(KEYS, key, strict=True))
        if set(group) != {"home", trial}:
            raise ValueError("missing arm or unmatched clock")
        pair = {}
        for arm in ("home", trial):
            row = group[arm]
            source = other if other is not None and seat == 2 else root
            path = source/f"rng{arm}{offset:02d}"/str(seed)/"game.log"
            h = history(LOG.path_lines(path), seat, stop, wood=wood)
            if arm == "home" and h.requests:
                raise ValueError("unexpected request on control")
            first = "copper_ms" if wood else "bronze_ms"
            if h.requests and (not row[first] or h.requests[0][0] < int(row[first])):
                raise ValueError("research selected too early")
            pair[arm] = h
            labels = identity | dict(policy=arm)
            purchases.extend(labels | item for item in ledger(h))
            summary = dict(requests=len(h.requests), accepted=len(h.payments), refused=sum(h.refused.values()))
            for i in ((3,) if wood else (5, 6)):
                name = RES[i]
                delivered = sum(r[-1] for r in h.loads if r[2] == i)
                if wood and sum(r[-1] for r in h.loads) != int(row["deposited"]):
                    raise ValueError(f"all receipts disagree for {path}")
                if not wood and int(row["deposited_"+name]) != delivered:
                    raise ValueError(f"worker receipts disagree for {path}")
                summary[name+"_paid"] = sum(MATERIAL[t] == i for _, t, _ in h.payments)
                summary[name+"_deposited"] = delivered
                summary[name+"_carried"] = sum(r[-2] for r in h.loads if r[2] == i)
            totals.append(labels | summary)
        windows.extend(identity | item for item in intervals(pair, trial, wood=wood))
    return purchases, windows, totals


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("folder", type=Path)
    p.add_argument("--trial", default="ore")
    p.add_argument("--second", type=Path, help="separate root for mirrored P2 games")
    p.add_argument("--wood", action="store_true", help="follow Hand Axe and wood deliveries instead of metals")
    args = p.parse_args()
    tables = analyze(args.root, panel.stats.read([args.folder/"games.csv"]), args.trial, args.second, wood=args.wood)
    for name, records in zip(("research", "rates", "timber" if args.wood else "metals"), tables, strict=True):
        panel.write(args.folder/(name+".csv"), records, [*KEYS, "policy"])
