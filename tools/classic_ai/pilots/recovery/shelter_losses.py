"""Relate first-delivery losses to accepted withdrawals on the same simulation clock."""
import argparse
from collections import Counter
import csv
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths
import arrivals
import game_log
import refuges
import retreat_audit
import withdrawal_routes
import worker_orders


def summarize(report, probes, loaded, start, end):
    """Identify the last order before contact separately from the one before death."""
    totals = Counter()
    for victim in report.get("casualties", ()):
        if victim["worker"] in loaded or not start <= victim["ms"] <= end:
            continue
        totals["combat_without_delivery"] += 1
        totals["moving"] += victim["now"] == "move"
        totals["last_militia"] += (victim["before_death"] or {}).get("withdrawal") == "militia"
        order = victim["before_contact"] or {}
        if "evacuation" not in order:
            continue
        move = report["evacuations"][order["evacuation"]]
        ms = move["ms"]
        d = probes[ms]
        if (ms != order["ms"] or victim["worker"] not in move["workers"] or ms >= victim["contact_ms"]
                or d["kind"] not in ("drop", "town", "tower") or d["land"] not in ("0", "1")):
            raise ValueError(f"invalid shelter observation at {ms}")
        totals["before_contact"] += 1
        totals[d["kind"]] += 1
        totals["toward_or_sideways"] += int(d["dot"]) <= 0
        totals["disconnected"] += d["land"] == "0"
        totals["recent"] += d["recent"] == "1"
        totals["enemy_near_goal"] += int(d["threat"]) != -1
        totals["hit_within_5s"] += victim["contact_ms"] - ms <= 5000
        totals["died_near_hit"] += refuges.distance2(d["at"], victim) <= 100
        totals["died_near_goal"] += refuges.distance2(d["to"], victim) <= 64
    keys = ("combat_without_delivery", "moving", "last_militia", "before_contact", "drop", "town", "tower",
            "toward_or_sideways", "disconnected", "recent", "enemy_near_goal", "hit_within_5s",
            "died_near_hit", "died_near_goal")
    return {k: totals[k] for k in keys}


def forecast(start, goal, enemies):
    """First three tiles on a straight line, keeping the raiders at their observed positions."""
    x, y = start
    dx, dy = goal[0] - x, goal[1] - y
    scale = 3 / max(3, hypot(dx, dy))
    def threats(a, b):
        return sum((a - u) ** 2 + (b - v) ** 2 <= r * r for u, v, r in enemies)
    return threats(x, y), threats(x + dx * scale, y + dy * scale)


def steps(log, seat, report, loaded, start, end):
    """Check rosters and targets, then use the last accepted militia order before contact."""
    groups = withdrawal_routes.raiders(game_log.path_lines(log), seat)
    moves = {ms: (goal, roster) for ms, goal, roster in retreat_audit.orders(game_log.path_lines(log), seat)}
    if groups.keys() != moves.keys():
        raise ValueError("incomplete positions")
    deaths = [d for d in report.get("casualties", ()) if d["worker"] not in loaded and start <= d["ms"] <= end]
    checked = withdrawal_routes.classify(((ms, *pair) for ms, pair in moves.items()), groups, deaths)
    totals = Counter(checked["before_contact"])
    for victim in deaths:
        order = victim["before_contact"] or {}
        if "evacuation" not in order:
            continue
        goal, roster = moves[order["ms"]]
        worker = roster[victim["worker"]]
        a, b = forecast(worker[:2], goal, groups[order["ms"]].values())
        totals["more" if b > a else "less" if b < a else "same"] += 1
    return {k: totals[k] for k in ("start", "crossing", "destination", "clear", "more", "less", "same")}


def measure(folder, scores, policy, *, positions=False):
    config, seed, _, end = arrivals.source(folder)
    seat, start = config["candidate_seat"], config["checkpoint"]["at_ms"]
    # The caller checks the observer ticks against the uninterrupted
    # game. Check the underlying deposits and casualty counts as well.
    with scores.open(newline="") as stream:
        score, = (row for row in csv.DictReader(stream)
                  if int(row["seed"]) == seed and int(row["seat"]) == seat and int(row["last_sample_ms"]) == end
                  and row["policy"] == policy)
    prior = arrival_paths.delivered_by(game_log.path_lines(Path(config["source"]) / "game.log"), seat, start)
    log = folder / "game.log"
    losses = arrival_paths.before_delivery(game_log.path_lines(log), score, prior=prior)
    loaded = prior | arrival_paths.delivered_by(game_log.path_lines(log), seat, end)
    lines = (line for line in game_log.path_lines(log)
             if (event := worker_orders.EVENT.match(line)) and int(event[1]) <= end)
    report, probes = refuges.read(lines, seat)
    # Verify every move, including those that preceded no losses.
    moves = sum(1 for _ in refuges.join(report, probes))
    counts = summarize(report, probes, loaded, start, end)
    if counts["combat_without_delivery"] != losses["combat_without_delivery"]:
        raise ValueError(f"combat deaths before a delivery differ for {folder}")
    if positions:
        extra = steps(log, seat, report, loaded, start, end)
        for keys in (("more", "less", "same"), ("start", "crossing", "destination", "clear")):
            if sum(extra[k] for k in keys) != counts["before_contact"]:
                raise ValueError(f"orders and exposure counts differ for {folder}")
        counts.update(extra)
    yield dict(seed=seed, seat=seat, policy=score["policy"], start_ms=start, end_ms=end, moves=moves, **counts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scores", type=Path)
    parser.add_argument("--game", action="append", nargs=2, required=True, metavar=("POLICY", "FOLDER"))
    parser.add_argument("--steps", action="store_true", help="require militia.path and militia.foes positions")
    args = parser.parse_args()
    results = [r for policy, folder in args.game for r in measure(Path(folder), args.scores, policy, positions=args.steps)]
    if len({(r["seed"], r["seat"], r["policy"]) for r in results}) != len(results):
        parser.error("duplicate trial")
    writer = csv.DictWriter(sys.stdout, fieldnames=results[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
