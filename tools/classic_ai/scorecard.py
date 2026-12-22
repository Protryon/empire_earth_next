"""Keep the exchange estimate alongside survival, economy and combat for both seats."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange
import hospital

CITIZEN_LOSSES = ("near_town", "mid_town", "far_town", "by_player", "by_gaia", "unknown")
EVENTS = ("lost_citizens", "tower_citizen", "lost_buildings", "land_deaths", "damage",
          "idle_samples", "citizen_samples", "sent", "healed", "hit_again", "dead", "dead_in_5s",
          "timeout", "pending", "intercepts", "guards", "worker_deletions_surplus", "worker_deletions_fleet")
COSTS = ("income", "worker", "support", "military", "loss", "net")


def snapshots(samples, start, end, seat):
    # A resumed game can emit many catch-up samples within seconds. Keep one
    # per whole minute after the checkpoint and omit later survivor-only play.
    minutes = {}
    for sample in samples:
        at = sample["game_ms"]
        if start < at <= end:
            minutes.setdefault(at // 60000, sample)
    if not minutes:
        raise ValueError("no samples within the matched interval")
    timeline = [next(p for p in sample["players"] if p["index"] == seat)
                for _, sample in sorted(minutes.items())]
    last = timeline[-1]
    result = {k: last[k] for k in ("epoch", "citizens", "army", "strength", "buildings", "towers")}
    result["economy"] = last["value"] + sum(last["resources"].values())
    result["snapshot_ms"] = minutes[max(minutes)]["game_ms"]
    for key in ("army", "strength", "citizens"):
        fielded = False
        streak = longest = 0
        for player in timeline:
            fielded |= player[key] > 0
            streak = streak + 1 if fielded and player[key] == 0 else 0
            longest = max(longest, streak)
        result["zero_" + key + "_streak"] = longest
    return result


def position(folder, name, game, seat, end, prices, *, samples=None):
    path = folder / name
    if samples is None:
        samples = json.loads((path / "report.json").read_text())["samples"]
    with (path / "trace").open(errors="replace") as lines:
        sides = exchange.inspect(lines, end, prices)
    score = exchange.balance(sides[seat], sides[5 - seat])
    result = dict(seed=game["seed"], seat=seat, policy=folder.name, cutoff_ms=end,
                  end_ms=game["end_ms"], **score)
    for prefix, p in (("", seat), ("enemy_", 5 - seat)):
        final = game["players"][str(p)]
        with (path / "trace").open(errors="replace") as lines:
            events = hospital.inspect(lines, p, end)
        row = dict(result=final["result"], bronze_ms=final["bronze_ms"],
                   **snapshots(samples, game["start_ms"], end, p))
        row.update({"end_" + key: final[key] for key in ("citizens", "army", "strength", "economy")})
        row.update({k: events[k] for k in EVENTS})
        row.update({"lost_citizens_" + k: events[k] for k in CITIZEN_LOSSES})
        row.update({k: sides[p][k] for k in COSTS})
        result.update({prefix + k: v for k, v in row.items()})
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verified", type=Path)
    parser.add_argument("trials", nargs="+", type=Path)
    parser.add_argument("--tree", type=Path, default=exchange.TREE)
    args = parser.parse_args()
    costs = exchange.prices(args.tree)
    folders = [args.verified, *args.trials]
    if len({folder.name for folder in folders}) != len(folders):
        parser.error("use distinct directory names for the policies")
    writer = None
    for seed, seat, games, end in exchange.matched(folders):
        for i, (folder, game) in enumerate(zip(folders, games)):
            name = f"{seed}-p{seat}" if i else str(seed)
            row = position(folder, name, game, seat, end, costs)
            if i == 0:
                baseline = row
            row["change_vs_control"] = row["net_advantage"] - baseline["net_advantage"]
            if writer is None:
                writer = csv.DictWriter(sys.stdout, row.keys(), lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)


if __name__ == "__main__":
    main()
