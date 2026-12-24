"""Follow a killed miner's patch using the owner's gathering orders and metal deliveries."""
import argparse
from collections import defaultdict
import csv
import json
from pathlib import Path
from statistics import median
import sys
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import raid_parties
import supply

LOG = panel.audit.LOG
SPAN = 300_000
KEYS = ("seed", "seat", "policy", "offset", "sample_ms")
METAL = {"5": "gold", "6": "iron"}


class Load(NamedTuple):
    time: int
    worker: str
    kind: str
    amount: int
    patch: int | None
    ordered: int | None


def folder(root, game):
    return root/f'rng{game["policy"]}{int(game["offset"]):02d}'/game["seed"]


def map_sites(root, scores):
    """Pool only fixed map identifiers. A losing seat may die before its first mine report."""
    maps, sites = {}, defaultdict(dict)
    for g in scores:
        path = folder(root, g)
        terrain = json.loads((path/"economy.json").read_text())["map"]
        seed = g["seed"]
        if str(terrain["seed"]) != seed or maps.setdefault(seed, terrain) != terrain:
            raise ValueError(f"changed map in {path}")
        lines = [s for s in LOG.path_lines(path/"game.log") if "supply.mines " in s]
        for side in (1, 2):
            for mine in supply.mines(supply.records(lines, side)):
                position = mine["kind"], mine["x"], mine["y"]
                if sites[seed].setdefault(mine["patch"], position) != position:
                    raise ValueError("a mine changed resource or position")
    return sites


def ledger(lines, owner, stop, sites):
    """Attribute metal by the last accepted gather order and a matching resource."""
    reports = defaultdict(list)
    for mine in supply.mines(supply.records((s for s in lines if "supply.mines " in s), owner, stop=stop)):
        reports[mine["patch"]].append(mine)
    commands = defaultdict(list)
    loads = []
    for line in lines:
        if " next.cmd gather " not in line and " - deposit " not in line:
            continue
        m = raid_parties.worker_orders.EVENT.match(line)
        if not m or int(m[2]) != owner or int(m[1]) > stop:
            continue
        t = int(m[1])
        data = LOG.kv(m[5])
        if m[4] == "next.cmd":
            if data["result"] != "ok":
                continue
            if data["n"] != "1":
                raise ValueError("cannot attribute a group gathering order to individuals")
            commands[data["first"]].append((t, int(data["a"])))
        elif m[4] == "deposit" and data["res"] in METAL and int(data["amount"]) > 0:
            worker, kind = data["unit"], METAL[data["res"]]
            ordered, patch = commands[worker][-1] if commands[worker] else (None, None)
            if patch not in sites or sites[patch][0] != kind:
                ordered, patch = None, None
            loads.append(Load(t, worker, kind, int(data["amount"]), patch, ordered))
    return reports, commands, loads


def link(deaths, start, owner, sites, commands, loads):
    """Use the current job for an active miner and the preceding load for a recent miner."""
    seen = set()
    for t, player, kind, victim in deaths:
        worker = victim.get("id")
        if player != owner or (worker and worker in seen):
            raise ValueError("unexpected owner or repeated victim")
        seen.add(worker)
        at_work = victim.get("doing") == kind
        order = next((c for c in reversed(commands.get(worker, ())) if c[0] <= t), None)
        recent = next((r for r in reversed(loads) if r.worker == worker and t-SPAN <= r.time <= t), None)
        patch = None
        if at_work and order and order[1] in sites and sites[order[1]][0] == kind:
            patch = order[1]
        elif not at_work and recent and recent.kind == kind:
            patch = recent.patch
        x, y = int(victim["x"]), int(victim["y"])
        distance2 = None if patch is None else (sites[patch][1]-x)**2 + (sites[patch][2]-y)**2
        yield dict(killed_ms=t, victim=worker, kind=kind, doing=victim.get("doing"), current=int(at_work),
                   after_copper=int(start is not None and t >= start), patch=patch, distance2=distance2,
                   earlier_ms=recent.time if recent else None, earlier_patch=recent.patch if recent else None)


def stamps(victims):
    """Group subsequent deaths on the same patch into one window, anchored at its first loss."""
    groups = defaultdict(list)
    for victim in victims:
        if victim["patch"] is None or not victim["after_copper"]:
            continue
        intervals = groups[victim["patch"]]
        if not intervals or victim["killed_ms"] > intervals[-1][0]["killed_ms"] + SPAN:
            intervals.append([])
        intervals[-1].append(victim)
    return sorted((g for seq in groups.values() for g in seq), key=lambda g: g[0]["killed_ms"])


def follow(t, patch, kind, old, stop, commands, loads):
    """Extend observation without letting the extension redefine the loss or the old crew."""
    end = min(stop, t + 2*SPAN)
    orders = {w: [ms for ms, p in seq if p == patch and t < ms <= end]
              for w, seq in commands.items() if w not in old}
    orders = {w: seq for w, seq in orders.items() if seq}
    later = [r for r in loads if r.kind == kind and t+SPAN < r.time <= end]
    arrivals = defaultdict(list)
    for r in loads:
        if (t < r.time <= end and r.patch == patch and r.worker in orders
                and r.ordered is not None and r.ordered > t):
            arrivals[r.worker].append(r.time)
    first = min(((times[0], w) for w, times in arrivals.items()), default=None)
    second = min((times[1] for times in arrivals.values() if len(times) >= 2), default=None)
    # An order records an instruction. The matching payment includes travel, gathering and return.
    return dict(follow_ms=end-t, next_five=sum(r.amount for r in later if r.patch == patch),
                all_next_five=sum(r.amount for r in later), follow_orders=len(orders),
                follow_first=len(arrivals), follow_twice=sum(len(a) >= 2 for a in arrivals.values()),
                follow_repeated=sum(len(a) > 1 for a in orders.values()),
                follow_order_ms=min((seq[0]-t for seq in orders.values()), default=None),
                paid_order_ms=orders[first[1]][0]-t if first else None,
                paid_delay_ms=first[0]-orders[first[1]][0] if first else None,
                follow_first_ms=first[0]-t if first else None,
                follow_twice_ms=second-t if second is not None else None)


def window(group, stop, reports, commands, loads):
    first = group[0]
    t, patch, kind = first["killed_ms"], first["patch"], first["kind"]
    end = min(stop, t+SPAN)
    observed = [r for r in loads if r.kind == kind and t-SPAN < r.time <= end]
    before = [r for r in observed if r.time <= t and r.patch == patch]
    after = [r for r in observed if r.time > t and r.patch == patch]
    old = {r.worker for r in before}
    fresh = [(ms, w) for w, orders in commands.items() if w not in old
             for ms, target in orders if target == patch and t < ms <= end]
    continued, workers = defaultdict(list), defaultdict(list)
    for r in after:
        if r.ordered > t and r.worker not in old:
            continued[r.worker, r.ordered].append(r.time)
            workers[r.worker].append(r.time)
    first_order = min((ms for ms, _ in fresh), default=None)
    first_two = min((times[1] for times in continued.values() if len(times) >= 2), default=None)
    starts = min((times[0] for times in workers.values()), default=None)
    twice = min((times[1] for times in workers.values() if len(times) >= 2), default=None)
    total = sum(r.amount for r in before)
    after_total = sum(r.amount for r in after)
    full = min((m["ms"] for m in reports[patch] if t < m["ms"] <= end
                and m["limit"] > 0 and m["workers"] >= m["limit"]), default=None)
    return dict(patch=patch, kind=kind, at_ms=t, deaths=len(group), current=sum(v["current"] for v in group),
                near=sum(v["distance2"] <= 9 for v in group),
                observed_ms=end-t, before=total, after=after_total,
                all_before=sum(r.amount for r in observed if r.time <= t),
                all_after=sum(r.amount for r in observed if r.time > t),
                prior_workers=len(old), later_workers=len({r.worker for r in after}),
                returning_workers=len(old & {r.worker for r in after}),
                prior_worker_metals=sum(r.amount for r in after if r.worker in old),
                new_orders=len({w for _, w in fresh}), new_workers=len({w for (w, _), a in continued.items() if len(a) >= 2}),
                new_first=len(workers), new_twice=sum(len(a) >= 2 for a in workers.values()),
                first_wait_ms=starts-t if starts else None, twice_wait_ms=twice-t if twice else None,
                order_wait_ms=first_order-t if first_order else None,
                second_wait_ms=first_two-t if first_two else None,
                full_wait_ms=full-t if full else None,
                last_minute=sum(r.amount for r in after if t+240_000 < r.time) if end == t+SPAN else None,
                **follow(t, patch, kind, old, stop, commands, loads))


def groups(patches):
    """Exact repeats count once in the pooled description. Never pool across map or draw."""
    for policy in dict.fromkeys(r["policy"] for r in patches):
        yield policy, [r for r in patches if r["policy"] == policy]
    yield "distinct", list({tuple((k, v) for k, v in r.items() if k != "policy"): r
                            for r in patches}.values())


def summaries(patches):
    for policy, rows in groups(patches):
        for length in (SPAN, SPAN*2):
            complete = [r for r in rows if r["follow_ms"] >= length and r["before"] > 0]
            for site in ("all", "near", "far"):
                data = [r for r in complete if site == "all" or bool(r["near"]) == (site == "near")]
                if not data:
                    continue
                row = dict(sample=policy, through_ms=length, site=site, incidents=len(data),
                           maps=len({r["seed"] for r in data}))
                columns = ["deaths", "before", "after", "all_before", "all_after"]
                if length == 2*SPAN:
                    columns += ["next_five", "all_next_five"]
                for name in columns:
                    row[name] = sum(r[name] for r in data)
                row["restored"] = sum(r["after"] >= r["before"] for r in data)
                if length == 2*SPAN:
                    row["restored_later"] = sum(r["next_five"] >= r["before"] for r in data)
                for name in ("order", "first", "twice"):
                    times = [r[f"follow_{name}_ms"] for r in data
                             if r[f"follow_{name}_ms"] is not None and r[f"follow_{name}_ms"] <= length]
                    row[name] = len(times)
                    row[name+"_median_ms"] = median(times) if times else None
                for name in ("paid_order_ms", "paid_delay_ms"):
                    times = [r[name] for r in data if r["follow_first_ms"] is not None
                             and r["follow_first_ms"] <= length]
                    row["median_"+name] = median(times) if times else None
                yield row


def report(root, scores, choices):
    scores = list(scores)
    catalog = map_sites(root, scores)
    seen = set()
    for g, row in zip(scores, choices, strict=True):
        key = {k: g[k] for k in KEYS}
        if key != {k: row[k] for k in KEYS} or tuple(key.values())[:4] in seen:
            raise ValueError("mismatched or repeated game")
        seen.add(tuple(key.values())[:4])
        seat, stop = int(g["seat"]), int(g["sample_ms"])
        path = folder(root, g)/"game.log"
        lines = list(LOG.path_lines(path))
        deaths = []
        parties = list(raid_parties.measure(lines, seat, stop, miner_deaths=deaths))
        if len(deaths) != int(row["metal_at_work_or_recent"]) or len(parties) != int(row["parties"]):
            raise ValueError(f"changed raid accounting on {path}")
        sites = catalog[g["seed"]]
        reports, commands, loads = ledger(lines, 3-seat, stop, sites)
        start = int(g["roll_ms"]) if g["roll_ms"] else None
        linked = list(link(deaths, start, 3-seat, sites, commands, loads))
        totals = {}
        for kind in METAL.values():
            same = [r for r in loads if r.kind == kind]
            paid = sum(r.amount for r in same)
            if paid != int(g[f"enemy_deposited_{kind}"]):
                raise ValueError(f"{kind} receipts differ in {path}: {paid} vs {g['enemy_deposited_'+kind]}")
            totals[kind] = paid
            totals[kind+"_linked"] = sum(r.amount for r in same if r.patch is not None)
        yield (key | totals, [key | v for v in linked],
               [key | window(z, stop, reports, commands, loads) for z in stamps(linked)])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("folder", type=Path)
    args = p.parse_args()
    payments, victims, patches = [], [], []
    with (args.folder/"games.csv").open() as s, (args.folder/"choices.csv").open() as c:
        for game, kills, rows in report(args.root, csv.DictReader(s), csv.DictReader(c)):
            payments.append(game)
            victims.extend(kills)
            patches.extend(rows)
    panel.write(args.folder/"payments.csv", payments)
    panel.write(args.folder/"victims.csv", victims)
    panel.write(args.folder/"patches.csv", patches)
    panel.write(args.folder/"recovery.csv", list(summaries(patches)))
