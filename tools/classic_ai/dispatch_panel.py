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
import stockpiles
import territory_rows

duel = local_bank.duel
ORDER = re.compile(r"EE-AI (\d+) p(\d+) next next\.print classic_lua (.+?)(?: \||$)")
STARTS = ("army.raid sent=", "army.push sent=", "sea.raid start ", "army.retaliate ")
RELEASES = ("home", "stalled", "losing", "attrition")
# Scheduled groups may still need recruits. Keep them separate from sorties.
GROUPS = ("army.attack id=", "army.wonder attack ", "army.call attack ")
MEASURES = (
    "relative_military_exchange", "military_exchange", "military_loss_gap_pp",
    "military_loss_pct", "enemy_military_loss_pct", "deposited", "enemy_deposited",
    "after_military_lead", "deposit_net_advantage", *stockpiles.MEASURES,
    "recent_relative_military_exchange", "recent_military_exchange", "recent_military_loss_gap_pp",
    "recent_deposited", "recent_enemy_deposited", "recent_after_military_lead",
    "land_combat_deaths", "enemy_land_combat_deaths", "workers", "enemy_workers",
    "army", "enemy_army", "strength", "enemy_strength", "epoch", "raids_sent", "lost_buildings",
)
OPENING_FIELDS = (
    "granary_sites", "initial_plots", "built_farm_samples", "staffed_farm_samples", "unfinished_farm_samples",
)
BOTH = (
    "epoch", "copper_ms", "bronze_ms", "workers", "working", "boats", "idle", "gatherer_minutes",
    "army", "strength", "towers", "lost_army", "lost_buildings", "military_cost", "worker_cost",
    "land_combat_deaths", "land_off_map", "lost_land", "lost_boats", "support_cost", "raids_sent",
    *OPENING_FIELDS,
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
            if why not in RELEASES:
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
    return {k: counts[k] for k in ("alerts", "alert_ms", *RELEASES, "walls_released",
                                    "untouched_cancelled", "sorties", "offensive_groups", "during_alert")}


def progress(lines, seat, end):
    """Count symptoms visible in a player's orders, up to the shared cutoff.

    The log has one gun per battery and the current goal, which may have
    moved slightly from the original stalled objective saved by dispatch.
    Treat these as diagnostics, not simulation invariants.
    """
    counts = Counter()
    last_guard, steps, weapons, hits = {}, {}, {}, {}
    disabled = set()
    paused = []
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, player, *rest = line.split(maxsplit=3)
        if not rest or player != f"p{seat}" or int(ms) > end:
            continue
        time = int(ms)
        msg = rest[0]
        if msg.startswith("combat hit ") and weapons:
            shot = dict(re.findall(r"(source|victim)=(\d+)", msg))
            group = weapons.get((shot.get("source"), shot.get("victim")))
            if group:
                hits[group] = time
            continue
        if not msg.startswith("next next.print "):
            continue
        body = msg.removeprefix("next next.print ").removeprefix("classic_lua ").split(" |")[0]
        if not body.startswith(("dispatch.", "group next ", "army.", "fort.volley ", "spear.party ")):
            continue
        data = dict(re.findall(r"(\w+)=(\S+)", body))
        group = data.get("id")
        if body.startswith("fort.volley "):
            if "gun" in data:
                weapons[data["gun"], data["target"]] = data["group"]
        elif group and "mission" in data and "slots" in data:
            if body.endswith((" navy", " air", " space", " spaceship")):
                disabled.add(group)
        elif body.startswith("dispatch.guard "):
            previous, at = last_guard.get(group, (-20000, None))
            if time - previous < 20000 and at == data["at"]:
                counts["repeat_guard"] += 1
            last_guard[group] = time, data["at"]
        elif body.startswith("dispatch.release ") and data.get("why") == "stalled":
            if group in hits and 0 <= time - hits[group] < 15000:
                counts["recent_fire"] += 1
            if data["task"] in ("attack", "push", "raid"):
                x, y = map(int, data["at"].split(","))
                paused.append((time, x, y))
                paused = paused[-8:]
        elif group not in disabled:
            if body.startswith("group next "):
                to = data["to"]
                history = steps.setdefault(group, [])
                if (len(history) == 2 and time - history[0][0] <= 2500
                        and history[0][1] == to != history[1][1]):
                    counts["fast_return"] += 1
                history.append((time, to))
                steps[group] = history[-2:]
            elif body.startswith("army.task ") and (" territory " in body or " location " in body):
                to = data["at"]
            elif body.startswith(("army.push sent=", "spear.party ")):
                to = data.get("at") or f'{data["x"]},{data["y"]}'
            else:
                continue
            x, y = map(int, to.split(","))
            if any(0 <= time - t < 180000 and (x - a)**2 + (y - b)**2 <= 36 for t, a, b in paused):
                counts["near_retired"] += 1
    return {k: counts[k] for k in ("near_retired", "fast_return", "repeat_guard", "recent_fire")}


def strategy_metrics(row):
    """Keep the tactical bill separate from each side's ability to replace it."""
    result = {}
    for prefix in ("", "recent_"):
        inputs = {k: row[prefix + k] for k in
                  ("deposited", "enemy_deposited", "military_cost", "enemy_military_cost")}
        if prefix:
            result.update({prefix + k: v for k, v in inputs.items()})
            if all(v is None for v in inputs.values()):
                result.update({prefix + k: None for k in local_bank.exchange.strategic_exchange(0, 0, 0, 0)})
                continue
        if any(v is None for v in inputs.values()):
            raise ValueError("incomplete replacement context")
        metrics = local_bank.exchange.strategic_exchange(**inputs)
        if not prefix and metrics["military_exchange"] != row["military_exchange"]:
            raise ValueError("inconsistent military exchange or seat")
        result.update({prefix + k: v for k, v in metrics.items()})
    return result


def exchange_row(row, folder, seat, label, prices, *, start_ms=None):
    """Summarize one side of an already time-matched pair, with the changed seat first."""
    row = territory_rows.orient(row, seat)
    end = row["last_sample_ms"]
    log = folder / "game.log"
    row.update(territory_rows.deliveries(duel.game_log.path_lines(log), seat, end, row,
                                         recent_prices=prices, start_ms=start_ms or 0))
    with (folder / "trace").open(errors="replace") as trace:
        if any("next.error" in line for line in trace):
            raise ValueError(f"Lua error in {folder}")
    result = dict(seed=row["seed"], seat=seat, policy=label, sample_ms=end, end_ms=row["end_ms"],
                  result=row["result"], **strategy_metrics(row),
                  deposit_net_advantage=row["deposit_net_advantage"])
    # These counts describe each game's own finish and stay outside
    # the paired deltas. Seat orientation was already applied above.
    result.update({k: v for k, v in row.items() if k.startswith(("finish_", "enemy_finish_"))})
    for prefix in ("", "enemy_"):
        for key in BOTH:
            # Resumed logs lack the first planting at existing granaries.
            if start_ms is None or key not in OPENING_FIELDS:
                result[prefix+key] = row[prefix+key]
    return result


def candidate_seat(seed, reverse):
    return 2 - seed % 2 if reverse else 1 + seed % 2


def score(root, labels, seed, prices, seconds=None, *, reverse=False):
    seat = candidate_seat(seed, reverse)
    folders = [root / str(seed) / f"{seat}-{label}" for label in labels]
    rows = local_bank.paired_folders(*folders, seed, prices, at_seconds=seconds, candidate_seat=seat)
    if rows[0]["last_sample_ms"] != rows[1]["last_sample_ms"]:
        raise ValueError(f"sample mismatch on seed {seed}")
    previous = None
    for row, folder, label in zip(rows, folders, labels, strict=True):
        result, clocks = full_game(row, folder, seat, label, prices)
        if previous is not None and previous != clocks:
            raise ValueError(f"spending periods differ on seed {seed}")
        previous = clocks
        yield result


def full_game(row, folder, seat, label, prices):
    """Fresh openings have both starting reserves and full spending periods."""
    log = folder / "game.log"
    end = row["last_sample_ms"]
    result = exchange_row(row, folder, seat, label, prices)
    spending = stockpiles.Spending(end)
    lines = spending.observe(duel.game_log.path_lines(log))
    result.update(dispatch(lines, seat, end))
    result.update(progress(duel.game_log.path_lines(log), seat, end))
    result.update(stockpiles.score(result, folder))
    result.update(spending.summary(seat))
    return result, spending.clocks


def report(root, labels, seeds, path, seconds=None, *, reverse=False):
    if len(set(seeds)) != len(seeds) or len(set(labels)) != 2 or not seeds:
        raise ValueError("expected distinct seeds and policies")
    prices = local_bank.exchange.prices()
    pairs = [tuple(score(root, labels, seed, prices, seconds, reverse=reverse)) for seed in seeds]
    with path.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=pairs[0][0], lineterminator="\n")
        writer.writeheader()
        for pair in pairs:
            writer.writerows(pair)
    for key in MEASURES:
        delta = [b[key] - a[key] if a[key] is not None and b[key] is not None else None for a, b in pairs]
        valid = [d for d in delta if d is not None]
        counts = f"{len(valid)}/{len(pairs)} pairs"
        if not valid:
            print(f"{key:35s} {counts} no comparable values")
            continue
        shown = [round(d, 2) if d is not None else None for d in delta]
        print(f"{key:35s} {counts} mean {mean(valid):+.2f} median {median(valid):+.2f} {shown}")
    if any(row["during_alert"] for pair in pairs for row in pair):
        raise ValueError("found an offensive launch under a home alert")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    p.add_argument("--labels", nargs=2, default=("ref", "central"))
    p.add_argument("--reverse-seats", action="store_true", help="test seat 2 on even seeds and seat 1 on odd seeds")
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
            seat = candidate_seat(seed, args.reverse_seats)
            config = SimpleNamespace(seed=seed, candidate_seat=seat, candidate=overlay, local_player_limits=False,
                                     out=args.root / str(seed) / f"{seat}-{label}", exe=args.exe, data=args.data,
                                     seconds=args.seconds, resources=args.resources, reference=None, civ=None,
                                     opponent_civ=None)
            duel.play(config, common=args.common)

        tasks = [(s, label, mod) for s in args.seeds
                 for label, mod in zip(args.labels, (args.control, args.candidate), strict=True)]
        with ThreadPoolExecutor(max_workers=args.jobs) as executor:
            list(executor.map(play, tasks))
    report(args.root, args.labels, args.seeds, args.output, args.at_seconds, reverse=args.reverse_seats)


if __name__ == "__main__":
    main()
