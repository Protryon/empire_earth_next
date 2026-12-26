"""Distinguish existing work from dispatch into known fighting around distant worker deaths."""
import argparse
from bisect import bisect_left
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_miner_return as metal
import worker_orders as orders

panel = metal.panel
JOBS = ("build", "repair", "gather")
RECENT, HOT, NEAR = 180_000, 30_000, 6


def attacks(lines, seat, end):
    events = []
    for line in lines:
        if " combat hit " not in line or not (event := orders.EVENT.match(line)):
            continue
        t, who = map(int, event.group(1, 2))
        if who != 3-seat or t > end:
            continue
        fields = orders.game_log.kv(event[5])
        if int(fields["owner"]) != seat:
            continue
        if events and events[-1][0] > t:
            raise ValueError("unordered attacks")
        events.append((t, int(fields["victim"]), int(fields["x"]), int(fields["y"])))
    return events


def near(a, b):
    return (a[0]-b[0])**2 + (a[1]-b[1])**2 <= NEAR**2


def classify(victim, hits, sites):
    """Use the last accepted job before contact. Do not blame a later recall or step."""
    job = victim["before_recall"] or victim["before_contact"] or {}
    action = job.get("action", "unknown")
    incident = victim["contact_ms"]
    point = victim["x"], victim["y"]
    d = victim["d"]
    if min(*point, d) < 0:
        raise ValueError("unlocated worker")
    out = dict(band="far" if d >= 25 else "edge" if d >= 13 else "town", action=action,
               own=victim["own"], tower=victim["tower"], recent=0, attacked=0, near_loss=0, near_mine=0,
               mine=0, at_mine=0)
    if action not in JOBS or incident is None:
        return out
    stamp = job["ms"]
    if not stamp < incident <= victim["ms"]:
        raise ValueError("job issued after contact")
    patch = sites.get(job["a"]) if action == "gather" else None
    if patch:
        out.update(mine=1, at_mine=int(near(point, patch[1:])))
    if incident-stamp > RECENT:
        return out
    out["recent"] = 1
    target = job["a"] if action == "repair" else job["b"] if action == "build" else None
    # Only use hits strictly before the order, and on a different unit.
    for _, i, x, y in hits[bisect_left(hits, (stamp-HOT,)):bisect_left(hits, (stamp,))]:
        if i == victim["worker"]:
            continue
        if i == target:
            out["attacked"] = 1
        if near((x, y), point):
            out["near_loss"] = 1
        if patch and near((x, y), patch[1:]):
            out["near_mine"] = 1
    return out


def summarize(rows):
    values = Counter()
    for r in rows:
        values["lost"] += 1
        values["uncovered"] += r["own"] == 0
        values["close_tower"] += 0 <= r["tower"] <= 6
        job = r["action"] if r["action"] in JOBS else "other"
        values[job] += 1
        if job == "other":
            values["fight"] += r["action"] == "attack"
            values["move"] += r["action"] == "move"
        if r["recent"]:
            values["recent_"+job] += 1
            values["recent_near_"+job] += r["near_loss"]
        for k in ("mine", "at_mine", "attacked", "near_mine"):
            values[k] += r[k]
    keys = ("lost", "uncovered", "close_tower", "other", "fight", "move", *JOBS,
            *("recent_"+k for k in JOBS), *("recent_near_"+k for k in JOBS),
            "attacked", "mine", "at_mine", "near_mine")
    return {k: values[k] for k in keys}


def report(banks, scores):
    # Use fixed mineral IDs for the offline audit. Include the opponent's
    # observations. A player's own records can stop before a deposit is seen.
    sites = {}
    for seat, root in enumerate(banks, 1):
        for seed, found in metal.map_sites(root, [r for r in scores if int(r["seat"]) == seat]).items():
            mapped = sites.setdefault(seed, {})
            for i, record in found.items():
                if mapped.setdefault(i, record) != record:
                    raise ValueError("different mine locations")
    seen = set()
    for row in scores:
        meta = {k: row[k] for k in ("seed", "seat", "offset", "policy", "sample_ms")}
        if tuple(meta.values()) in seen or row["seat"] not in ("1", "2"):
            raise ValueError("duplicate or invalid game")
        seen.add(tuple(meta.values()))
        seat, end = int(row["seat"]), int(row["sample_ms"])
        path = metal.folder(banks[seat-1], row)/"game.log"
        lines = [s for s in metal.LOG.path_lines(path) if (m := orders.EVENT.match(s)) and int(m[1]) <= end]
        deaths = orders.order_summary(lines, seat, per_death=True).get("casualties", [])
        if len(deaths) != int(row["land_combat_deaths"]) or len({d["worker"] for d in deaths}) != len(deaths):
            raise ValueError("combat deaths disagree")
        hits = attacks(lines, seat, end)
        data = [classify(v, hits, sites.get(row["seed"], {})) for v in deaths]
        for band in ("town", "edge", "far"):
            yield meta | dict(band=band) | summarize(v for v in data if v["band"] == band)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("banks", type=Path, nargs=2)
    p.add_argument("scores", type=Path)
    p.add_argument("out", type=Path)
    args = p.parse_args()
    with args.scores.open(newline="") as f:
        results = list(report(args.banks, list(csv.DictReader(f))))
    panel.write(args.out, results)
    print(len(results)//3, "games,", sum(r["lost"] for r in results), "confirmed losses")


if __name__ == "__main__":
    main()
