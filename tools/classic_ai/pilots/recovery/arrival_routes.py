"""Check observed positions before the first delivery or loss in a neutral roadwatch replay."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths
import arrivals
import game_log
import worker_orders


def first_exposure(steps, worker):
    """Compare the last accepted order with the preceding position sample."""
    hit = worker["hit_ms"] or worker["stop_ms"]
    seen = next((i for i, (t, d) in enumerate(steps) if t < hit and int(d["foes"]) > 0), None)
    # Exclude workers exposed in their first sample and contacts first
    # observed at the same time as damage.
    if not seen:
        return dict(clear_then_foe_before_hit=0, gather_before_foe=0, gathering_prior_sample=0,
                    tree_prior_sample=0, far_tree_prior_sample=0)
    t = steps[seen][0]
    order = next((o for o in reversed(worker["orders"]) if o["ms"] < t), None)
    prior = steps[seen - 1][1]
    gathering = prior["doing"] == "gather"
    tree = gathering and prior["job"].startswith("tree_")
    far = tree and arrival_paths.distance(worker["at"], prior["job"].rsplit(":", 1)[1]) > 12 ** 2
    return dict(clear_then_foe_before_hit=1, gather_before_foe=bool(order and order["action"] == "gather"),
                gathering_prior_sample=gathering, tree_prior_sample=tree, far_tree_prior_sample=far)


def locations(lines, seat, start, end):
    samples = defaultdict(list)
    queues = defaultdict(list)

    def observed():
        for line in lines:
            if "arrival.path " in line or "arrival.queue " in line:
                event = worker_orders.EVENT.match(line)
                if event and event[4] == "next.print" and int(event[2]) == seat and int(event[1]) <= end:
                    t, body = int(event[1]), event[5].partition(" | ")[0]
                    d = game_log.kv(body)
                    if body.startswith("classic_lua arrival.queue "):
                        x, y = map(int, d["at"].split(","))
                        queues[f"{x},{y-1}"].append((t, d))
                    elif body.startswith("classic_lua arrival.path "):
                        samples[int(d["id"])].append((t, d))
            yield line

    for worker in arrival_paths.paths(observed(), seat, start, end):
        born, key = worker["born_ms"], worker["worker"]
        track = samples[key]
        if not worker["at"]:
            continue
        if not track or track[0][1]["at"] != worker["at"] or not born <= track[0][0] <= born + 2000:
            raise ValueError(f"missing initial position for {key}")
        if any(t < born or t > born + 300000 for t, _ in track):
            raise ValueError(f"invalid route clock for {key}")
        # The simulator can place the recruit on another tile and a queue
        # can be rearranged. This is a local comparison, not a parent ID.
        purchases = [d for t, d in queues[worker["at"]] if 0 < born-t <= 40000]
        queue = purchases[0] if len(purchases) == 1 and purchases[0]["queue"] == "0" else None
        steps = [(t, d) for t, d in track if t < worker["stop_ms"] and d["inside"] == "0"]
        if not steps:
            continue
        first = steps[0][1]
        exposed = int(first["foes"]) > 0

        def uncovered(d):
            return int(d["foes"]) > 0 and d["army"] == "0" and d["towers"] == "0"

        first_job = next((d for _, d in steps if d["doing"] in ("gather", "build") and d["job"] != "-"), None)
        far_job = wood = farm = building = False
        if first_job:
            kind, xy = first_job["job"].rsplit(":", 1)
            far_job = arrival_paths.distance(worker["at"], xy) > 12 ** 2
            wood = kind.startswith("tree_")
            farm = kind == "b_farm"
            building = first_job["doing"] == "build"
        exposed_later = any(uncovered(d) for _, d in steps[1:])
        hit = worker["hit_ms"] or worker["stop_ms"]
        yield worker["outcome"], dict(
            observed=1, samples=len(steps), queue_matches=queue is not None,
            quiet_queue=bool(queue and queue["foes"] == "0"),
            quiet_to_exposed=bool(queue and queue["foes"] == "0" and exposed),
            exposed_to_quiet=bool(queue and int(queue["foes"]) > 0 and not exposed),
            exposed=exposed, exposed_no_cover=uncovered(first),
            clear_then_uncovered=not exposed and exposed_later,
            clear_then_uncovered_before_hit=not exposed and any(t < hit and uncovered(d) for t, d in steps[1:]),
            ever_uncovered=uncovered(first) or exposed_later,
            job_seen=first_job is not None, first_tree=wood, first_farm=farm, first_build=building, far_job=far_job,
            **first_exposure(steps, worker))


def rows(folder):
    (case, _), = arrivals.matched(folder, None, observer="roadwatch", label=None)
    groups = defaultdict(Counter)
    for outcome, row in locations(game_log.path_lines(folder / "game.log"), case["seat"], case["start_ms"], case["end_ms"]):
        groups["all"].update(row)
        groups[outcome].update(row)
    if not groups:
        raise ValueError(f"no positions in {folder}")
    for name, totals in groups.items():
        # Counter.update retains booleans for groups of one.
        yield case | dict(group=name) | {key: int(value) for key, value in totals.items()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+")
    data = [r for folder in parser.parse_args().folders for r in rows(folder)]
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
