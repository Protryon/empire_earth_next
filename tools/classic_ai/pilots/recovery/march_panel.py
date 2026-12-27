"""Compare all scheduled land departures, including armies that march without siege."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_columns as battery


def before_sample(lines, seat, end):
    """Stop at the seat's simultaneous sample, even when later orders share its tick."""
    for line in lines:
        if line.startswith(f"EE-GAME {end} p{seat} sample "):
            return
        if line.startswith("EE-AI ") and int(line.split(" ", 2)[1]) <= end:
            yield line
    raise ValueError(f"missing cutoff sample for p{seat} at {end}")


def observe(root, panel, window_ms):
    prices = battery.march.escort.exchange.prices()
    for record in panel:
        seed, seat = record["seed"], int(record["seat"])
        policy, end = record["policy"], int(record["sample_ms"])
        path = root / seed / f"{seat}-{policy}" / "game.log"
        lines = list(before_sample(battery.log.path_lines(path), seat, end))
        for column in battery.columns(lines, seat, end, prices, armed_only=False, window_ms=window_ms, structures=True):
            yield dict(seed=seed, policy=policy, sample_ms=end, full=int(column["observed_ms"] == window_ms),
                       **column)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seconds", type=int, default=180)
    args = parser.parse_args()
    if args.seconds <= 0:
        parser.error("expected positive duration")
    with args.panel.open(newline="") as stream:
        rows = list(observe(args.runs, csv.DictReader(stream), args.seconds * 1000))
    if not rows:
        parser.error("no recorded departures")
    with args.output.open("x", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
