"""Classic post-Copper scorecard. Read one starting age per invocation."""
import argparse
import json
from pathlib import Path
import re
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import classic_review

AGES = ("Prehistoric", "Stone", "Copper", "Bronze", "Dark", "Middle", "Renaissance", "Imperial",
        "Industrial", "WW1", "WW2", "Modern", "Digital", "Nano", "Space")


def milestones(times, events):
    """The driver fills every age through the starting age with the same timestamp."""
    start = max(i for i, ms in enumerate(times) if ms == times[0])
    result = {}
    for age in range(max(3, start + 1), min(len(AGES), len(times) + 1)):
        entered = times[age - 1]
        completed = times[age] if age < len(times) else None
        orders = [ms for ms, k, a in events if a == age and k == "order" and ms >= entered]
        accepted = [ms for ms, k, a in events if a == age and k == "accepted" and ms >= entered]
        order = orders[0] if orders else None
        paid = accepted[0] if accepted else None
        result[AGES[age]] = dict(entered=entered, order=order, accepted=paid, completed=completed,
                                 orders=len(orders), acceptances=len(accepted))
    return AGES[start], result


def read_game(folder, run, engine="classic_lua"):
    row, _ = classic_review.extract(folder, run, engine)
    seat = row["seat"]
    trace = folder / "runs" / (run["id"] + ".trace.txt")
    events = []
    counts = dict(attack_groups=0, attack_slots=0, raids=0, pushes=0, deployments=0, lost=0, enemy_lost=0)
    at_bronze = None
    times = row["epoch_ms"]
    bronze = times[3] if len(times) > 3 else None
    copper = times[2] if len(times) > 2 else None
    with trace.open() as stream:
        for line in stream:
            m = re.match(r"debugstring EE-AI (\d+) p([23]) (.*)", line)
            if not m or copper is None or int(m[1]) < copper:
                continue
            ms, player, body = int(m[1]), int(m[2]), m[3]
            if bronze is not None and ms >= bronze and at_bronze is None:
                at_bronze = counts.copy()
            loss = re.match(r"cp losses citizens=(\d+)", body)
            if loss:
                counts["lost" if player == seat else "enemy_lost"] += int(loss[1])
            if player != seat:
                continue
            order = re.search(r"classic_lua epoch.advance from=\d+ to=(\d+) ", body)
            accepted = re.match(r"next next.cmd research n=1 a=(\d+) .*?result=ok ", body)
            if order:
                events.append((ms, "order", int(order[1])))
            if accepted:
                events.append((ms, "accepted", int(accepted[1])))
            group = re.search(r"classic_lua army.attack id=.*? slots=(\d+)", body)
            if group:
                counts["attack_groups"] += 1
                counts["attack_slots"] += int(group[1])
            for key, text in (("raids", "raid sent="),
                              ("pushes", "push sent="), ("deployments", "deploy town=")):
                if "classic_lua army." + text in body:
                    counts[key] += 1
    row["start"], row["advances"] = milestones(times, events)
    row["post_copper"] = counts if copper is not None else None
    if at_bronze is not None:
        row["post_bronze"] = {k: counts[k] - at_bronze[k] for k in counts}
        row["post_bronze"]["seconds"] = (run["report"]["game_ms"] - bronze) / 1000
    return row


def summarize(rows):
    if not rows or len({r["start"] for r in rows}) != 1:
        raise ValueError("expected one starting epoch and at least one game")
    print(f'{len(rows)} starts in {rows[0]["start"]}')
    def median(values):
        return f"{statistics.median(values) / 60000:.2f}" if values else "-"
    for age in AGES[3:]:
        trials = [r["advances"][age] for r in rows if age in r["advances"]]
        if not trials:
            continue
        reached = [t for t in trials if t["completed"] is not None]
        timed = [t for t in reached if t["orders"] == t["acceptances"] == 1
                 and t["entered"] <= t["order"] <= t["accepted"] <= t["completed"]]
        phases = [median([t[b] - t[a] for t in timed]) for a, b in
                  (("entered", "order"), ("order", "accepted"), ("accepted", "completed"))]
        print(f'{age} eligible={len(trials)} requested={sum(bool(t["orders"]) for t in trials)} '
              f'accepted={sum(bool(t["acceptances"]) for t in trials)} reached={len(reached)}/{len(rows)} '
              f'median_min={median([t["completed"] for t in reached])} '
              f'phase_min={"/".join(phases)} timed={len(timed)}')
    active = [r["post_copper"] for r in rows if r["post_copper"] is not None]
    if active:
        print("post-Copper totals", {k: sum(r[k] for r in active) for k in active[0]})
    bronze = [r["post_bronze"] for r in rows if "post_bronze" in r]
    if bronze:
        print("from Bronze", {k: sum(r[k] for r in bronze) for k in bronze[0]})
    print("means", {k: round(statistics.mean(r[k] for r in rows), 4)
                    for k in ("citizens", "army", "strength", "score")})
    wins = sum(r["winner"] == r["seat"] for r in rows)
    capped = sum(r["outcome"] == "time-cap" for r in rows)
    print(f"wins={wins} losses={len(rows)-wins-capped} capped={capped}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bench", type=Path, nargs="+")
    parser.add_argument("--json", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", help="explicit complete seed blocks to include")
    args = parser.parse_args()
    rows = [read_game(d, run) for d in args.bench
            for run in json.loads((d / "results.json").read_text())["runs"]
            if not args.seeds or run["seed"] in args.seeds]
    if args.seeds and set(args.seeds) != {r["seed"] for r in rows}:
        parser.error("missing seed")
    classic_review.seat_pairs(rows)
    summarize(rows)
    if args.json:
        args.json.write_text(json.dumps(rows, indent=2) + "\n")


if __name__ == "__main__":
    main()
