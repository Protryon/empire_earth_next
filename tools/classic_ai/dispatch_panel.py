"""Run a Classic change in alternating seats and audit dispatch decisions at each pair's last common sample."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import csv
import os
from pathlib import Path
import re
from statistics import mean, median
import sys
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import local_bank
import territory_rows

duel = local_bank.duel
ORDER = re.compile(r"EE-AI (\d+) p([12]) next next\.print classic_lua (.+?)(?: \||$)")
STARTS = ("army.raid sent=", "army.push sent=", "sea.raid start ", "army.retaliate ")
# Scheduled groups may still need recruits. Keep them separate from sorties.
GROUPS = ("army.attack id=", "army.wonder attack ", "army.call attack ")
MEASURES = (
    "land_combat_deaths", "enemy_land_combat_deaths", "military_exchange", "deposited",
    "deposit_net_advantage", "workers", "army", "strength", "epoch", "raids_sent", "lost_buildings",
)
BOTH = (
    "epoch", "copper_ms", "bronze_ms", "workers", "working", "boats", "idle", "gatherer_minutes",
    "army", "strength", "towers", "lost_army", "lost_buildings", "military_cost", "worker_cost",
    "land_combat_deaths", "land_off_map", "lost_land", "lost_boats", "support_cost", "raids_sent",
    "granary_sites", "initial_plots", "built_farm_samples", "staffed_farm_samples", "unfinished_farm_samples",
    "lost_farms", "lost_granaries", "low_metal_samples", "deposited", "stock",
    *("deposited_" + r for r in duel.RESOURCES),
)


def dispatch(lines, seat, end):
    """An alert lasts until explicitly cleared. A held check is not a cancelled launch."""
    counts = Counter()
    start = None
    for line in lines:
        if "next.error" in line:
            raise ValueError("Lua error in game")
        if "next.print classic_lua " not in line:
            continue
        m = ORDER.match(line)
        if not m or int(m[2]) != seat or int(m[1]) > end:
            continue
        ms, body = int(m[1]), m[3]
        if body.startswith("dispatch.defend "):
            if start is not None:
                raise ValueError("overlapping home alerts")
            start = ms
            counts["alerts"] += 1
        elif body == "dispatch.clear":
            if start is None or ms < start:
                raise ValueError("invalid alert end")
            counts["alert_ms"] += ms - start
            start = None
        elif body.startswith("dispatch.release "):
            why = duel.game_log.kv(body)["why"]
            if why not in ("home", "stalled"):
                raise ValueError(f"unknown release reason {why}")
            counts[why] += 1
        elif body.startswith("wall.abandon "):
            counts["walls_released"] += 1
            counts["untouched_cancelled"] += int(duel.game_log.kv(body)["cancelled"])
        elif body.startswith(STARTS + GROUPS):
            counts["sorties" if body.startswith(STARTS) else "offensive_groups"] += 1
            if start is not None:
                counts["during_alert"] += 1
    if start is not None:
        counts["alert_ms"] += end - start
    return {k: counts[k] for k in ("alerts", "alert_ms", "home", "stalled", "walls_released",
                                    "untouched_cancelled", "sorties", "offensive_groups", "during_alert")}


def score(root, labels, seed, prices, seconds=None):
    seat = 1 + seed % 2
    folders = [root / str(seed) / f"{seat}-{label}" for label in labels]
    rows = local_bank.paired_folders(*folders, seed, prices, at_seconds=seconds, candidate_seat=seat)
    if rows[0]["last_sample_ms"] != rows[1]["last_sample_ms"]:
        raise ValueError(f"sample mismatch on seed {seed}")
    for row, folder, label in zip(rows, folders, labels, strict=True):
        row = territory_rows.orient(row, seat)
        end = row["last_sample_ms"]
        log = folder / "game.log"
        row.update(territory_rows.deliveries(duel.game_log.path_lines(log), seat, end, row))
        with (folder / "trace").open(errors="replace") as trace:
            if any("next.error" in line for line in trace):
                raise ValueError(f"Lua error in {folder}")
        result = dict(seed=seed, seat=seat, policy=label, sample_ms=end, end_ms=row["end_ms"],
                      result=row["result"], military_exchange=row["military_exchange"],
                      deposit_net_advantage=row["deposit_net_advantage"])
        for prefix in ("", "enemy_"):
            for key in BOTH:
                result[prefix+key] = row[prefix+key]
        result.update(dispatch(duel.game_log.path_lines(log), seat, end))
        yield result


def report(root, labels, seeds, path, seconds=None):
    if len(set(seeds)) != len(seeds) or len(set(labels)) != 2 or not seeds:
        raise ValueError("expected distinct seeds and policies")
    prices = local_bank.exchange.prices()
    pairs = [tuple(score(root, labels, seed, prices, seconds)) for seed in seeds]
    with path.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=pairs[0][0], lineterminator="\n")
        writer.writeheader()
        for pair in pairs:
            writer.writerows(pair)
    for key in MEASURES:
        delta = [b[key] - a[key] for a, b in pairs]
        print(f"{key:22s} mean {mean(delta):+.2f} median {median(delta):+.2f} {delta}")
    if any(row["during_alert"] for pair in pairs for row in pair):
        raise ValueError("found an offensive launch under a home alert")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    p.add_argument("--labels", nargs=2, default=("ref", "central"))
    p.add_argument("--report-only", action="store_true")
    p.add_argument("--at-seconds", type=int)
    p.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--seconds", type=int, default=10800)
    p.add_argument("--resources", choices=duel.STARTING_STOCK, default="high")
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--common", type=Path, help="Classic modules for the opponent and default control")
    p.add_argument("--control", type=Path, help="optional changes on the control seat")
    p.add_argument("--candidate", type=Path, help="Classic modules for the candidate")
    args = p.parse_args()
    if (len(set(args.seeds)) != len(args.seeds) or len(set(args.labels)) != 2
            or not all(re.fullmatch(r"[a-zA-Z0-9_]+", label) for label in args.labels)):
        p.error("use distinct seeds and two distinct simple policy names")
    if not args.report_only:
        if not args.candidate or not args.common or args.jobs < 1:
            p.error("provide --candidate, --common and a positive job count")
        os.environ["EE_AI_EXP"] = "deposits,spending"

        def play(task):
            seed, label, overlay = task
            seat = 1 + seed % 2
            config = SimpleNamespace(seed=seed, candidate_seat=seat, candidate=overlay, local_player_limits=False,
                                     out=args.root / str(seed) / f"{seat}-{label}", exe=args.exe, data=args.data,
                                     seconds=args.seconds, resources=args.resources, reference=None, civ=None,
                                     opponent_civ=None)
            duel.play(config, common=args.common)

        tasks = [(s, label, mod) for s in args.seeds
                 for label, mod in zip(args.labels, (args.control, args.candidate), strict=True)]
        with ThreadPoolExecutor(max_workers=args.jobs) as executor:
            list(executor.map(play, tasks))
    report(args.root, args.labels, args.seeds, args.output, args.at_seconds)


if __name__ == "__main__":
    main()
