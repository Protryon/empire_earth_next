"""Measure both sides of each verified Classic checkpoint trial from the changing seat."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import dispatch_panel
import local_trial
import territory_rows


def pair(folder, labels, prices):
    config, seed, first, last = arrivals.source(folder)
    seat = config["candidate_seat"]
    if config.get("control_seat", seat) != seat:
        raise ValueError(f"both policies must control the same seat in {folder}")
    at = config["checkpoint"]["at_ms"]
    base = territory_rows.control_folder(config)
    original = Path(config["source"])
    if territory_rows.modules(original, 3 - seat) != territory_rows.modules(folder, 3 - seat):
        raise ValueError(f"opponent changed in {folder}")
    scores = local_trial.score(base, folder, seed, prices)
    for directory, score, label in zip((base, folder), scores, labels, strict=True):
        if (score["first_sample_ms"], score["last_sample_ms"]) != (first, last):
            raise ValueError(f"trial window changed in {folder}")
        row = dispatch_panel.exchange_row(score, directory, seat, label, prices, start_ms=at)
        yield dict(save_ms=at, first_sample_ms=first, **row)


def collect(trials, labels, prices):
    if len(set(labels)) != 2 or not all(labels):
        raise ValueError("expected two distinct policies")
    seen = set()
    for folder in trials:
        old, new = pair(folder, labels, prices)
        key = old["seed"], old["seat"], old["save_ms"]
        if key in seen:
            raise ValueError(f"repeated checkpoint {key}")
        seen.add(key)
        yield old
        yield new


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("trials", nargs="+", type=Path)
    parser.add_argument("--labels", nargs=2, default=("control", "candidate"))
    args = parser.parse_args()
    rows = list(collect(args.trials, args.labels, local_trial.bank.exchange.prices()))
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
