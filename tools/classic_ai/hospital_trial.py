"""Compare selected positions across hospital trials over identical time windows."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hospital


def load(folder):
    path = folder / "results.json"
    if not path.exists():
        path = folder / "sample.json"
    games = json.loads(path.read_text())
    rows = {(g["seed"], g["candidate"]): g for g in games}
    if len(rows) != len(games):
        raise ValueError(f"duplicate position in {path}")
    return rows


def horizon(rows):
    control = rows[0]
    if not control["verified_ticks"] or any(
            g["sha256"] != control["sha256"] or g["start_ms"] != control["start_ms"] for g in rows[1:]):
        raise ValueError(f"unverified checkpoint for seed {control['seed']}")
    return min(g["end_ms"] for g in rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verified", type=Path)
    parser.add_argument("trials", nargs="+", type=Path)
    parser.add_argument("--positions", nargs="+", required=True, help="seed and candidate seat, e.g. 40-p3")
    args = parser.parse_args()
    folders = [args.verified, *args.trials]
    tables = [load(folder) for folder in folders]
    positions = [tuple(map(int, pos.split("-p"))) for pos in args.positions]
    if len(set(positions)) != len(positions) or any(p not in (2, 3) for _, p in positions):
        parser.error("expected distinct positions for seats 2 or 3")
    totals = [Counter() for _ in folders]
    for seed, seat in positions:
        rows = [tables[0][seed, None], *(table[seed, seat] for table in tables[1:])]
        end = horizon(rows)
        for i, (folder, row) in enumerate(zip(folders, rows)):
            name = str(seed) if i == 0 else f"{seed}-p{seat}"
            with (folder / name / "trace").open(errors="replace") as lines:
                counts = hospital.inspect(lines, seat, end)
            # The result always refers to the actual game end.
            counts[row["players"][str(seat)]["result"]] += 1
            counts["window_ms"] = end - row["start_ms"]
            totals[i].update(counts)
            print(f"{seed}-p{seat}", folder.name, json.dumps(counts, sort_keys=True))
    for folder, counts in zip(folders, totals):
        print("total", folder.name, json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main()
