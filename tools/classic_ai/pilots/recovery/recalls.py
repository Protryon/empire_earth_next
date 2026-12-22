"""Join accepted quick recalls to position probes in the watchzone and watchfire pilots."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import worker_orders


def distance2(a, b):
    x, y = map(int, a.split(","))
    i, j = map(int, b.split(","))
    return (x - i) ** 2 + (y - j) ** 2


FIRE_FIELDS = ("hit_citizen", "hit_soldier", "hit_water", "hit_other", "unknown_range",
               "outside_range", "outside_buffer", "outside_gather", "home_closer")


def count_fire(counts, site, hit):
    """Use the ship position at the hit, as seen by the defender."""
    victim = hit["victim"]
    if victim in ("ship", "boat"):
        counts["hit_water"] += 1
    elif victim in ("citizen", "soldier"):
        counts["hit_" + victim] += 1
    else:
        counts["hit_other"] += 1
    reach = int(hit["range"])
    if reach <= 0:
        counts["unknown_range"] += 1
        return
    origin = hit["from"]
    worker = 10000 * distance2(origin, site["at"])
    counts["outside_range"] += worker > reach ** 2
    # Match the policy's two-tile margin and always cover the impact tile.
    if worker > max((reach + 200) ** 2, 10000 * distance2(origin, hit["at"])):
        counts["outside_buffer"] += 1
        counts["outside_gather"] += site["action"] == "gather"
        counts["home_closer"] += 10000 * distance2(origin, site["town"]) < worker


def measure(lines, seat, *, fire=False):
    sites, jobs, zones, hits = {}, {}, {}, {}

    def probe():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if event and int(event[2]) == seat and event[4] == "next.print":
                t, body = int(event[1]), event[5]
                if body.startswith("classic_lua militia.zone "):
                    zone = game_log.kv(body)
                    # One hit can start two zones. The first matching radius wins.
                    zones.setdefault((t, zone["at"], int(zone["flee"]) ** 2), zone["source"])
                elif fire and body.startswith("classic_lua recall.fire "):
                    hit = game_log.kv(body)
                    # The militia stops at the first covering zone, including
                    # when two ships hit the same tile during one update.
                    hits.setdefault((t, hit["at"]), hit)
                elif body.startswith("classic_lua recall.job "):
                    job = game_log.kv(body)
                    jobs[t, int(job["worker"]), int(job["target"])] = job
                elif body.startswith("classic_lua recall.site "):
                    site = game_log.kv(body)
                    sites[t, int(site["worker"])] = site
            yield line

    report = worker_orders.order_summary(probe(), seat, include_interruptions=True)
    totals = report["interruptions"].get("danger_zone", {})
    if totals.get("unidentified"):
        raise ValueError("missing danger-zone move roster")
    if len(sites) != totals.get("identified", 0):
        raise ValueError("recall probes and accepted moves differ")
    quick = [q for q in report["quick_recalls"] if q["reason"] == "danger_zone"]
    counts = Counter()
    for q in quick:
        site = sites[q["ms"], q["worker"]]
        center, radius = site["zone"], int(site["r2"])
        if site["town"] != f"{q['x']},{q['y']}" or distance2(site["at"], center) > radius:
            raise ValueError("recall location does not match the zone or order")
        since = int(site["since"])
        source = zones.get((since, center, radius), "unknown")
        counts[source] += 1
        if fire and source == "naval":
            if (since, center) not in hits:
                raise ValueError("missing firing ship for naval zone")
            count_fire(counts, site, hits[since, center])
        counts["new_zone"] += since > q["gather_ms"]
        counts["home_inside"] += distance2(site["town"], center) <= radius
        job = jobs.get((q["gather_ms"], q["worker"], q["target"]))
        if job is None:
            counts["no_job_probe"] += 1
        else:
            counts["wood"] += job["job"] == "wood"
            counts["worker_inside"] += int(job["from"])
            counts["job_inside"] += int(job["dest"])
            counts["same_tile"] += job["at"] == site["at"]
    row = dict(selections=len(sites), quick=len(quick), workers=len({q["worker"] for q in quick}),
               hit=totals.get("recent_hit", 0), no_delivery=totals.get("no_delivery"))
    for key in ("wood", "no_job_probe", "worker_inside", "job_inside", "same_tile", "home_inside",
                "new_zone", "naval", "militia", "raid", "unknown"):
        row[key] = counts[key]
    if fire:
        row.update((key, counts[key]) for key in FIRE_FIELDS)
    return row


def rows(root, *, fire=False):
    schedule, observer = ("ships.txt", "watchfire") if fire else ("recalls.txt", "watchzone")
    for line in Path(__file__).with_name(schedule).read_text().splitlines():
        _, seed, seat, at, stop, *_ = line.split()
        log = root / observer / f"{seed}.{seat}.{at}" / "game.log"
        metrics = measure(game_log.path_lines(log), int(seat), fire=fire)
        yield dict(seed=seed, seat=seat, save_s=at, stop_s=stop, **metrics)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="parent of the observer trial folders")
    parser.add_argument("--fire", action="store_true", help="report range at the naval hits in ships.txt")
    args = parser.parse_args()
    results = list(rows(args.root, fire=args.fire))
    writer = csv.DictWriter(sys.stdout, fieldnames=results[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
