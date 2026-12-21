"""Follow the first and subsequent crews sent back to distant mines after a danger warning."""
import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import supply
import worker_orders
from worker_orders import game_log


def expired(warnings, ms):
    """Use only the newest nearby warning, even when an older one would qualify."""
    i = bisect_right(warnings, ms) - 1
    if i >= 0 and 30_000 < ms - warnings[i] <= 120_000:
        return warnings[i]
    return None


def observe(lines, seat, end, *, seed=None):
    """Observe through the common cutoff. Count deliveries by worker even after reassignment."""
    warnings, orders, sites = [], [], []
    loads = defaultdict(list)
    killed = {}
    started = cutoff = False
    for line in lines:
        if line.startswith("EE-GAME "):
            if line.startswith("EE-GAME 0 p0 start "):
                if started or (seed is not None and int(game_log.kv(line)["seed"]) != seed):
                    raise ValueError(f"expected one duel on seed {seed}")
                started = True
            elif line.startswith(f"EE-GAME {end} p{seat} sample "):
                cutoff = True
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or (t := int(m[1])) > end:
            continue
        verb, body = m[4], m[5]
        if verb == "next.print" and body.startswith("classic_lua supply.mines "):
            sites.append(line)
        elif verb == "next.print" and body.startswith("classic_lua militia.zone "):
            x, y = map(int, game_log.kv(body)["at"].split(","))
            warnings.append((t, x, y))
        elif verb == "next.cmd" and body.startswith("gather "):
            d = game_log.kv(body)
            if d["result"] == "ok":
                if d["n"] != "1":
                    raise ValueError(f"expected individual Classic gather orders at {t}")
                orders.append((t, int(d["a"]), int(d["first"])))
        elif verb == "deposit":
            d = game_log.kv(body)
            loads[int(d["unit"])].append((t, worker_orders.MINERALS.get(d["res"]), int(d["amount"])))
        elif (death := game_log.CITIZEN_DEATH.match(line)) and int(death[3]) > 0 and int(death[3]) != seat:
            if not game_log.off_map_citizen(line):
                killed[int(game_log.kv(body)["id"])] = t
    if seed is not None and not (started and cutoff):
        raise ValueError(f"missing duel or cutoff on {seed} p{seat}")
    if not sites or not loads:
        raise ValueError("need the mine and delivery traces for this seat")

    patches, nearby, counts = {}, {}, Counter()
    for r in supply.mines(supply.records(sites, seat)):
        patch, x, y = r["patch"], r["x"], r["y"]
        # These duels have a fixed origin and limit. Do not silently apply a
        # later town position to an earlier order if either changes.
        key = (x, y, r["origin"], r["kind"], r["limit"])
        if patches.setdefault(patch, key) != key:
            raise ValueError(f"mine, origin or limit changed for {patch}")
        tx, ty = map(int, r["origin"].split(","))
        if tx < 0 or (x - tx) ** 2 + (y - ty) ** 2 <= 24 ** 2:
            continue
        if patch not in nearby:
            nearby[patch] = sorted(t for t, a, b in warnings if (a - x) ** 2 + (b - y) ** 2 <= 10 ** 2)
        counts["observations"] += 1
        if r["workers"] > r["limit"]:
            counts["over"] += 1
            if expired(nearby[patch], r["ms"]) is not None:
                counts["over_recent"] += 1

    groups = defaultdict(dict)
    for ms, patch, worker in orders:
        if patch in nearby and (zone := expired(nearby[patch], ms)) is not None:
            # Keep receipt order for simultaneous dispatches. A repeated
            # command to the same worker never consumes a second place.
            groups[patch, zone].setdefault(worker, ms)
    for (patch, _), group in groups.items():
        *_, kind, limit = patches[patch]
        if len(group) <= limit:
            continue
        counts["windows"] += 1
        for position, (worker, start) in enumerate(group.items()):
            prefix = "first" if position < limit else "later"
            counts[prefix] += 1
            for minutes in (5, 10):
                cutoff = start + minutes * 60_000
                if cutoff > end:
                    continue
                prefix_at = f"{prefix}_{minutes}m_"
                deliveries = [(k, n) for t, k, n in loads.get(worker, ()) if start < t <= cutoff]
                metal = sum(n for k, n in deliveries if k == kind)
                counts[prefix_at + "observed"] += 1
                counts[prefix_at + "any"] += bool(deliveries)
                counts[prefix_at + "matching"] += metal > 0
                counts[prefix_at + "metal"] += metal
                counts[prefix_at + "deaths"] += start < killed.get(worker, 0) <= cutoff
    keys = "observations over over_recent windows first later".split()
    keys.extend(f"{group}_{minutes}m_{measure}" for group in ("first", "later") for minutes in (5, 10)
                for measure in ("observed", "any", "matching", "metal", "deaths"))
    return {key: counts[key] for key in keys}


def rows(scores, bank, swap, policy):
    for row in scores:
        # Classic starts tracing these sites at Copper.
        if row["policy"] != policy or int(row["epoch"]) < 2:
            continue
        seed, seat, end = row["seed"], int(row["seat"]), int(row["last_sample_ms"])
        if policy == "control":
            path = bank / seed / "control"
        else:
            path = bank / seed / "candidate" if seat == 1 else swap / seed
        counts = observe(game_log.path_lines(path / "game.log"), seat, end, seed=int(seed))
        yield dict(seed=seed, seat=seat, policy=policy, last_sample_ms=end, **counts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scores", type=Path, help="full-game territory_rows.py comparison")
    parser.add_argument("--bank", type=Path, required=True)
    parser.add_argument("--swap", type=Path, required=True)
    parser.add_argument("--policy", required=True)
    args = parser.parse_args()
    with args.scores.open(newline="") as source:
        result = list(rows(csv.DictReader(source), args.bank, args.swap, args.policy))
    if not result:
        parser.error("no games for that policy")
    writer = csv.DictWriter(sys.stdout, fieldnames=result[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(result)
