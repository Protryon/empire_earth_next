"""Compare worker jobs before distant combat deaths in Classic games and replays."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import game_log
import granary_pairs
import territory_rows
import worker_orders


def wall(unit):
    return unit.startswith(("b_wall_", "b_gate_"))


def count_jobs(casualties):
    """A recall can interrupt a job. A stop or ordinary move stays a distinct order."""
    counts = Counter()
    targets = set()
    for row in casualties:
        counts["identified"] += 1
        if row.get("d", -1) < 25:
            continue
        counts["distant"] += 1
        job = row["before_recall"] or row["before_contact"] or {}
        action = job.get("action")
        if action in ("repair", "gather", "build", "attack"):
            counts[action] += 1
        if action != "repair":
            continue
        targets.add(job["a"])
        if row["contact_ms"] - job["ms"] <= 180_000:
            counts["recent_repair"] += 1
        site = (row["site_before_recall"] if row["before_recall"] else row["site"]) or {}
        age = site.get("previous_hit_age_ms")
        if age is not None and age < 30_000:
            counts["hit_before_order"] += 1
        if "unit" not in site:
            counts["unknown_site"] += 1
            continue
        if wall(site["unit"]):
            counts["wall"] += 1
        if "x" in row and "y" in row and (row["x"] - site["x"])**2 + (row["y"] - site["y"])**2 <= 36:
            counts["near_site"] += 1
    keys = ("identified", "distant", "repair", "gather", "build", "attack", "recent_repair",
            "hit_before_order", "wall", "unknown_site", "near_site")
    return {k: counts[k] for k in keys} | {"repair_targets": len(targets)}


def measure(folder, seat, end):
    totals = Counter()

    def selected():
        for line in game_log.path_lines(folder / "game.log"):
            event = worker_orders.EVENT.match(line)
            if not event or (end is not None and int(event[1]) > end):
                continue
            # Enemy combat records supply the building's last hit time.
            if int(event[2]) != seat:
                yield line
                continue
            verb, body = event.group(4, 5)
            if verb == "building.lost":
                fields = game_log.kv(body)
                totals["lost_sites"] += 1
                totals["lost_completed"] += int(fields["built"])
                if end is not None and int(event[1]) > end - 600_000:
                    totals["lost_last_10m"] += 1
                if wall(fields["unit"]):
                    totals["lost_walls"] += 1
                    totals["lost_built_walls"] += int(fields["built"])
                    if end is not None and int(event[1]) > end - 600_000:
                        totals["walls_last_10m"] += 1
            elif verb == "next.cmd" and body.startswith("repair ") and game_log.kv(body)["result"] == "ok":
                totals["repair_orders"] += 1
            yield line

    jobs = worker_orders.order_summary(selected(), seat, per_death=True)
    keys = ("repair_orders", "lost_sites", "lost_completed", "lost_walls", "lost_built_walls")
    result = {k: totals[k] for k in keys}
    if end is not None:
        result.update(lost_last_10m=totals["lost_last_10m"], walls_last_10m=totals["walls_last_10m"])
    return result | count_jobs(jobs.get("casualties", ()))


def rows(runs, trial, reader=measure):
    results = {}
    for label, path in runs:
        folder = Path(path)
        config = json.loads((folder / "config.json").read_text())
        seat = config.get("candidate_seat", 1)
        if trial:
            if label == "control":
                raise ValueError("use a different label for the changed policy")
            with (folder / "positions.csv").open(newline="") as stream:
                base, candidate = csv.DictReader(stream)
            if (base["policy"], candidate["policy"]) != ("control", "candidate") or any(
                    base[k] != candidate[k] for k in ("seed", "first_sample_ms", "last_sample_ms")):
                raise ValueError(f"mismatched samples in {folder}")
            seed = int(base["seed"])
            start, end = int(config["checkpoint"]["at_ms"]), int(base["last_sample_ms"])
            key = seed, seat, start, end, "control"
            score = reader(territory_rows.control_folder(config), seat, end)
            if results.setdefault(key, score) != score:
                raise ValueError(f"inconsistent controls for {key}")
        else:
            seed, = config["seeds"]
            start, end = 0, None
        key = seed, seat, start, end, label
        if key in results:
            raise ValueError(f"duplicate game {key}")
        results[key] = reader(folder, seat, end)
    for (seed, seat, start, end, policy), score in results.items():
        yield dict(seed=seed, seat=seat, policy=policy, from_ms=start, through_ms=end, **score)


def paired_rows(scores, reader=measure):
    """Use the selected seat and shared cutoff even if one game ended earlier."""
    for pair in granary_pairs.score_pairs(scores):
        for row, path in pair:
            seat, end = int(row["seat"]), int(row["last_sample_ms"])
            yield dict(seed=int(row["seed"]), seat=seat, policy=row["policy"], from_ms=0,
                       through_ms=end, **reader(path.parent, seat, end))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--game", action="append", nargs=2, metavar=("LABEL", "FOLDER"),
                        help="full local_duel.py game, include all deaths through the end")
    source.add_argument("--trial", action="append", nargs=2, metavar=("LABEL", "FOLDER"),
                        help="local_trial.py result, compare through the last common sample")
    source.add_argument("--scores", action="append", nargs=3, type=Path, metavar=("CSV", "CONTROL", "TRIAL"),
                        help="paired full games, compare through the common sample in the scores")
    args = parser.parse_args()
    data = list(paired_rows(args.scores) if args.scores else rows(args.game or args.trial, bool(args.trial)))
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
