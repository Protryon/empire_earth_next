"""Refresh and combine saved Classic screen or final-verification results without playing games."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import screen
from overnight import report


def location(folder):
    base = folder.parent
    if folder.name == "verified" or not (base / "verified/results.json").is_file():
        raise ValueError(f"expected a candidate beside verified controls in {base}")
    if (base / "config.json").is_file():
        seconds = json.loads((base / "config.json").read_text())["seconds"]
        return base, f"final-{seconds}s"
    if base.parent.name == "screen" and (base.parent.parent / "config.json").is_file():
        return base.parent.parent, base.name
    raise ValueError(f"missing bank configuration for {folder}")


def collect(folders, refresh=False):
    summaries, positions, seen = [], [], set()
    for folder in folders:
        bank, window = location(folder)
        name = folder.name
        if (window, name) in seen:
            raise ValueError(f"duplicate trial {name} in {window}")
        seen.add((window, name))
        if refresh:
            screen.paired_report(folder.parent, name, bank=bank)
        with (folder / "summary.csv").open() as stream:
            summary, = csv.DictReader(stream)
        with (folder / "positions.csv").open() as stream:
            rows = list(csv.DictReader(stream))
        if summary["policy"] != name or len(rows) != 2 * int(summary["positions"]):
            raise ValueError(f"inconsistent reports for {folder}")
        if summaries and summary.keys() != summaries[0].keys() - {"window"}:
            raise ValueError("different summary columns, check trace settings and refresh the reports")
        summaries.append(dict(window=window, **summary))
        positions.extend(dict(window=window, trial=name, **row) for row in rows)
    return summaries, positions


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path, help="write PREFIX.csv and PREFIX.positions.csv")
    parser.add_argument("candidates", nargs="+", type=Path, help="candidate result folders in display order")
    parser.add_argument("--refresh", action="store_true", help="recompute each report from its traces first")
    args = parser.parse_args()
    try:
        summaries, positions = collect([p.resolve() for p in args.candidates], args.refresh)
    except ValueError as exc:
        parser.error(str(exc))
    report.write(args.prefix.with_suffix(".csv"), summaries)
    report.write(args.prefix.with_suffix(".positions.csv"), positions)


if __name__ == "__main__":
    main()
