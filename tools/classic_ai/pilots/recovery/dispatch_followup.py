"""Extend all time limits in a Classic comparison. Move both score cutoffs together."""
import argparse
import csv
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import dispatch_panel as panel


def outcome(folder, seat):
    report = panel.duel.copper.read_result(folder)
    result = panel.local_bank.outcome(report)
    if seat == 2:
        result = {"win": "loss", "loss": "win"}.get(result, result)
    return result, report["game_ms"]


def same_replay(before, after, seed, limit, seconds, end_ms):
    """Require a complete, identical prefix, including its final tick at the old time limit."""
    old, new = [json.loads((folder / "config.json").read_text()) for folder in (before, after)]
    if (old["seeds"] != [seed] or old["seconds"] != limit or seconds <= limit
            or new != old | {"seconds": seconds}):
        raise ValueError(f"changed setup on {seed}")
    if not 0 <= end_ms - limit * 1000 < 1000:
        raise ValueError(f"wrong original time limit on {seed}")
    prefix = (before / "ticks").read_bytes()
    with (after / "ticks").open("rb") as stream:
        if (not prefix or not prefix.endswith(b"\n") or stream.read(len(prefix)) != prefix
                or f" ms={end_ms} ".encode() not in prefix.splitlines()[-1]):
            raise ValueError(f"changed or truncated prefix on {seed}")
    count = panel.duel.copper.compare(after, before, allow_drift=True, trial_end_ms=end_ms)
    if count != prefix.count(b"\n"):
        raise ValueError(f"incomplete checks on {seed}")
    return count


def pairs(rows, labels):
    if len(set(labels)) != 2 or len(labels) != 2:
        raise ValueError("expected two distinct policies")
    games = {}
    for row in rows:
        seed, seat, arm = int(row["seed"]), int(row["seat"]), row["policy"]
        group = games.setdefault(seed, {})
        if arm not in labels or arm in group or seat != 1 + seed % 2:
            raise ValueError(f"unexpected policy, duplicate game or wrong seat on {seed}")
        if row["result"] not in ("win", "loss", "cap", "draw") or not 0 <= int(row["sample_ms"]) <= int(row["end_ms"]):
            raise ValueError(f"invalid comparison on {seed}")
        group[arm] = row
    for seed, group in games.items():
        if len(group) != 2 or len({r["sample_ms"] for r in group.values()}) != 1:
            raise ValueError(f"incomplete pair on {seed}")
        yield seed, tuple(group[label] for label in labels)


def follow(root, seed, pair, longer, limit, seconds, prices):
    seat = 1 + seed % 2
    records = []
    for row, label in zip(pair, longer, strict=True):
        game = root / str(seed) / f"{seat}-{row['policy']}"
        start = json.loads((game / "config.json").read_text())
        end_ms = int(row["end_ms"])
        if (start["seeds"] != [seed] or start["seconds"] != limit
                or outcome(game, seat) != (row["result"], end_ms)):
            raise ValueError(f"incorrect source result in {game}")
        result, end, checks = row["result"], end_ms, 0
        if result == "cap":
            extension = game.with_name(f"{seat}-{label}")
            checks = same_replay(game, extension, seed, limit, seconds, end_ms)
            result, end = outcome(extension, seat)
            if end <= end_ms or end >= seconds * 1000 + 1000 or (result == "cap" and end < seconds * 1000):
                raise ValueError(f"wrong follow-up time limit in {extension}")
        records.append(dict(row, result=result, end_ms=end, resources=start.get("resources", "low"),
                            original_result=row["result"], original_end_ms=end_ms, matched_checks=checks))
    if records[0]["resources"] != records[1]["resources"]:
        raise ValueError(f"unequal starting resources on {seed}")
    # A decided game freezes the common sample, even if its opponent's replay lasts another hour.
    if all(row["matched_checks"] for row in records):
        for record, score in zip(records, panel.score(root, longer, seed, prices), strict=True):
            if (score["result"] != record["result"] or score["end_ms"] != record["end_ms"]
                    or int(record["sample_ms"]) > score["sample_ms"]):
                raise ValueError(f"inconsistent follow-up on {seed}")
            # Older panels predate stock and payment columns. Keep
            # their schema even when only some pairs are rescored.
            record.update({k: v for k, v in score.items() if k in record and k != "policy"})
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--labels", nargs=2, required=True)
    parser.add_argument("--longer", nargs=2, required=True)
    parser.add_argument("--limit", type=int, default=10800)
    parser.add_argument("--seconds", type=int, default=14400)
    parser.add_argument("--seeds", type=int, nargs="+")
    args = parser.parse_args()
    names = args.labels + args.longer
    if len(set(names)) != 4 or any(not re.fullmatch(r"[\w-]+", name) for name in names):
        parser.error("expected four distinct directory labels")
    with args.input.open(newline="") as stream:
        games = dict(pairs(csv.DictReader(stream), args.labels))
    seeds = args.seeds or sorted(games)
    if not seeds or len(set(seeds)) != len(seeds) or not set(seeds) <= games.keys():
        parser.error("expected distinct seeds from the supplied comparison")
    prices = panel.local_bank.exchange.prices()
    rows = [r for n in seeds for r in follow(args.root, n, games[n], args.longer, args.limit, args.seconds, prices)]
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
