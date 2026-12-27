"""Compare two Classic policies from the same map and seat with both starting resource settings."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parents[1]))
import dispatch_panel as panel
import matched_spending

FIELDS = (
    "deposited", "workers", "working", "army", "lost_army", "military_cost", "land_combat_deaths",
    "lost_buildings", "epoch", "raids_sent",
)
TROOPS = ("inf", "arch", "cav", "siege")
DISTANCES = ("home", "middle", "far", "unknown")


def opening(lines):
    """Ignore stock-dependent checksums. Require the same map, unit state and simulation RNG."""
    state = next(lines, '')
    rng = re.search(r"\brng=(\w+)", state)
    parts = tuple(line for line in lines if line.startswith(("physics ", "UPDATE ", "U ", "REGION ", "TOWN ")))
    if not rng or sum(line.startswith("TOWN ") for line in parts) != 2 or any(
            not any(line.startswith(k) for line in parts) for k in ("U ", "physics ", "REGION ", "UPDATE ")):
        raise ValueError("incomplete opening")
    return rng[1], parts


def settings(folders, seed, seconds):
    """The two time limits may differ, provided both include the observation."""
    configs, stocks, starts = [], [], []
    for folder in folders:
        config = json.loads((folder / "config.json").read_text())
        if config["seeds"] != [seed] or config.pop("seconds") < seconds:
            raise ValueError(f"wrong seed or duration in {folder}")
        stocks.append(config.pop("resources", "low"))
        configs.append(config)
        with (folder / "opening").open() as stream:
            starts.append(opening(stream))
    if stocks not in (["high", "high", "low", "low"], ["low", "low", "high", "high"]):
        raise ValueError(f"expected two policies at each resource setting on {seed}")
    if configs[:2] != configs[2:] or len(set(starts)) != 1:
        raise ValueError(f"changed setup across resource settings on {seed}")
    return stocks


def casualties(lines, seat, end):
    """Count land soldiers killed by the opponent, grouped by distance from their own town."""
    losses = {i: Counter() for i in (1, 2)}
    for line in lines:
        if " cp unit.death unit=" not in line or not line.startswith("EE-AI "):
            continue
        _, ms, player, _, _, body = line.split(maxsplit=5)
        if int(ms) > end or player not in ("p1", "p2"):
            continue
        owner = int(player[1])
        details = panel.duel.game_log.kv(body)
        if not details["killer"].startswith(f"{3 - owner}:") or not details["unit"].startswith(TROOPS):
            continue
        distance = int(details["d"])
        band = "unknown" if distance < 0 else "home" if distance <= 16 else "middle" if distance <= 30 else "far"
        losses[owner][band] += 1
    return {prefix + "soldiers_" + band: losses[i][band]
            for i, prefix in ((seat, ""), (3 - seat, "enemy_")) for band in DISTANCES}


def compare(root, seed, labels, minute, prices):
    seat = 1 + seed % 2
    folders = [root / str(seed) / f"{seat}-{label}" for label in labels]
    seconds = 60 * minute
    stocks = settings(folders, seed, seconds)
    clocks, rows = [], []
    for i in (0, 2):
        scores = panel.score(root, labels[i:i+2], seed, prices, seconds)
        for j, score in enumerate(scores, start=i):
            end = score["sample_ms"]
            if not 0 <= end - 1000 * seconds < 1000:
                raise ValueError(f"game ended before the requested sample on {seed}")
            log = folders[j] / "game.log"
            times, paid = matched_spending.spending(panel.duel.game_log.path_lines(log), seat, end)
            clocks.append((end, times))
            row = dict(seed=seed, seat=seat, policy=score["policy"], resources=stocks[j],
                       minutes=minute, sample_ms=end, receipt_ms=times[-1])
            row.update({"spent_" + key: paid[key] for key in matched_spending.KINDS})
            for prefix in ("", "enemy_"):
                row.update({prefix + key: score[prefix + key] for key in FIELDS})
            row.update(casualties(panel.duel.game_log.path_lines(log), seat, end))
            for key in ("military_exchange", "relative_military_exchange", "deposit_net_advantage"):
                row[key] = score[key]
            rows.append(row)
    if len(rows) != 4 or any(x != clocks[0] for x in clocks):
        raise ValueError(f"mismatched sample or spending clocks on {seed}")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--labels", nargs=4, required=True, metavar=("OLD", "NEW", "OLD_REVERSED", "NEW_REVERSED"))
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--minutes", type=int, nargs="+", default=[45, 60])
    args = parser.parse_args()
    if (any(len(set(v)) != len(v) for v in (args.labels, args.seeds, args.minutes))
            or min(args.minutes) < 1):
        parser.error("use distinct policies, distinct seeds and distinct positive sample times")
    prices = panel.local_bank.exchange.prices()
    rows = [row for n in args.seeds for minute in args.minutes
            for row in compare(args.runs, n, args.labels, minute, prices)]
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
