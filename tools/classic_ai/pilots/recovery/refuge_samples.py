"""Select Copper and later mass losses and measure the approaches to shelter in replays."""
import argparse
from bisect import bisect_right
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import refuges
import retreat_audit
import withdrawal_routes
import worker_orders


def worst(casualties, epochs):
    """First highest inclusive minute, chosen before looking at the orders."""
    losses = sorted((d for d in casualties if epochs[d["ms"], d["worker"]] >= 2), key=lambda d: d["ms"])
    times = [d["ms"] for d in losses]
    size, first = 0, 0
    for i, ms in enumerate(times):
        count = bisect_right(times, ms + 60_000) - i
        if count > size:
            size, first = count, i
    peak = losses[first:first + size]
    militia = sum((d["before_death"] or {}).get("withdrawal") == "militia" for d in peak)
    return dict(losses=len(losses), start_ms=times[first] if peak else None, peak=size,
                final_militia=militia, selected=int(size >= 8 and 2 * militia >= size))


def select(log, seat):
    epochs = {}

    def events():
        for line in game_log.path_lines(log):
            event = worker_orders.EVENT.match(line)
            if (event and int(event[2]) == seat and event[4] == "next.death"
                    and event[5].startswith("unit=citizen ")):
                d = game_log.kv(event[5])
                epochs[int(event[1]), int(d["id"])] = int(d["epoch"])
            yield line

    report = worker_orders.order_summary(events(), seat, per_death=True)
    return worst(report.get("casualties", ()), epochs)


def approach(x, y, goal, raiders):
    """Positive dot product means heading away from the mean attacker position."""
    n = len(raiders)
    dx = x * n - sum(u[0] for u in raiders)
    dy = y * n - sum(u[1] for u in raiders)
    return dx * (goal[0] - x) + dy * (goal[1] - y) > 0


def routes(folder):
    config, seed, _, _ = arrivals.source(folder)
    seat = config["candidate_seat"]
    log = folder / "game.log"
    report, probes = refuges.read(game_log.path_lines(log), seat)
    observed = list(refuges.join(report, probes))
    foes = withdrawal_routes.raiders(game_log.path_lines(log), seat)
    moves = list(retreat_audit.orders(game_log.path_lines(log), seat))
    losses = report.get("casualties", ())
    checked = withdrawal_routes.classify(moves, foes, losses)
    if len(observed) != len(moves):
        raise ValueError("missing shelter probes")
    contacts = {(d["before_contact"]["ms"], d["worker"]) for d in losses
                if (d["before_contact"] or {}).get("withdrawal") == "militia"}
    toward = sum(not approach(x, y, goal, foes[ms].values()) for ms, goal, crew in moves
                 for worker, (x, y, _) in crew.items() if (ms, worker) in contacts)
    group = sum(int(probes[ms]["dot"]) <= 0 for ms, _ in contacts)
    fields = {f"{name}_{key}": checked[name][key] for name in ("assignments", "before_contact")
              for key in ("start", "crossing", "destination", "clear")}
    return dict(seed=seed, seat=seat, orders=len(moves), **fields, toward_or_sideways=toward,
                group_toward_or_sideways=group,
                final_militia=sum((d["before_death"] or {}).get("withdrawal") == "militia" for d in losses))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--routes", action="store_true", help="measure surgewatch replays instead of selecting raids")
    parser.add_argument("folders", type=Path, nargs="+")
    args = parser.parse_args()
    if args.routes:
        rows = [routes(folder) for folder in args.folders]
    else:
        rows = [dict(seed=int(folder.name), seat=s, **select(folder / "game.log", s))
                for folder in args.folders for s in (1, 2)]
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
