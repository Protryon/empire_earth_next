"""Compare two Classic generations directly with the same map and players in both seat orders."""
import argparse
import csv
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_followup
import starting_resources

panel = starting_resources.panel


def pair_settings(folders, seed):
    """Check that the controllers alone changed sides. Keep the civilizations on the map."""
    setups = []
    for seat, folder in enumerate(folders, 1):
        config = json.loads((folder / "config.json").read_text())
        if config.pop("candidate_seat", 1) != seat or config["seeds"] != [seed] or config.get("local_player_limits"):
            raise ValueError(f"wrong seat, rules or seed in {folder}")
        with (folder / "opening").open() as stream:
            opening = starting_resources.opening(stream)
        meta = json.loads((folder / "economy.json").read_text())
        civ = {k: meta[k] for k in ("local_civ", "enemy_civ", "upgrades", "enemy_upgrades")}
        scripts = folder / "scripts"
        sources = json.loads((scripts / "sources.json").read_text())["hashes"]
        models = []
        for i in (seat, 3 - seat):
            engine = panel.duel.ENGINES[i - 1] + "/"
            models.append({name[len(engine):]: sha for name, sha in sources.items() if name.startswith(engine)})
        if not all(models) or models[0] == models[1]:
            raise ValueError(f"expected two different scripts in {folder}")
        setups.append((config, opening, civ, models, (scripts / "ais.json").read_bytes()))
    if len(setups) != 2 or setups[0] != setups[1]:
        raise ValueError(f"expected a seat swap with identical starts and policies on {seed}")
    return config.get("resources", "low")


def duel(root, seed, label, prices, seconds=None, longer=None):
    folders = [root / str(seed) / f"{seat}-{label}" for seat in (1, 2)]
    resources = pair_settings(folders, seed)
    for seat, folder in enumerate(folders, 1):
        outcome, end = dispatch_followup.outcome(folder, seat)
        checks = 0
        if longer and outcome == "cap":
            extension = folder.with_name(f"{seat}-{longer}")
            limits = [json.loads((game / "config.json").read_text())["seconds"] for game in (folder, extension)]
            checks = dispatch_followup.same_replay(folder, extension, seed, *limits, end)
            folder = extension
        limit = json.loads((folder / "config.json").read_text())["seconds"]
        if seconds is not None and seconds > limit:
            raise ValueError(f"observation exceeds time limit in {folder}")
        cutoff = seconds or limit
        until = min(cutoff, json.loads((folder / "economy.json").read_text())["last_seconds"])
        row = panel.local_bank.row(folder, seed, label, until // 30, prices)
        score, _ = panel.full_game(row, folder, seat, label, prices)
        # Keep a later victory out of the head-to-head record at an earlier cutoff.
        by_cutoff = score["result"] if cutoff == limit or score["end_ms"] <= cutoff * 1000 else "cap"
        yield dict(score, resources=resources, at_seconds=cutoff, result_at_cutoff=by_cutoff,
                   original_result=outcome, original_end_ms=end, matched_checks=checks)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--label", required=True)
    parser.add_argument("--longer", help="verified extension label for all timeouts")
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--at-seconds", type=int, help="score up to this point, retaining the final outcome")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or not re.fullmatch(r"[\w-]+", args.label):
        parser.error("expected distinct seeds and a directory label")
    if args.longer and (args.longer == args.label or not re.fullmatch(r"[\w-]+", args.longer)):
        parser.error("expected a separate extension label")
    if args.at_seconds is not None and (args.at_seconds < 30 or args.at_seconds % 30):
        parser.error("use a positive multiple of 30 seconds")
    prices = panel.local_bank.exchange.prices()
    rows = [r for seed in args.seeds for r in duel(args.runs, seed, args.label, prices, args.at_seconds, args.longer)]
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
