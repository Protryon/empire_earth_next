"""Repeat a Copper reserve purchase from Prehistoric and check the paid orders on both sides."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bronze_reserve as reserve

rolls = reserve.costs.rolls
KEYS = ("sample_ms", "end_ms", "result", "workers", "army", "land_combat_deaths",
        "enemy_land_combat_deaths", "military_exchange", "deposited", "deposit_net_advantage",
        "deposited_gold", "deposited_iron", "copper_ms", "bronze_ms", "dark_ms")


def validate(lines, seat, start, expected):
    """Match the first defender, allowing an unrelated next command in the other log to change."""
    paid = [reserve.purchases(log, seat) for log in lines]
    if paid[0] or not paid[1] or (paid[1][0][0], paid[1][0][2]) != (start, expected):
        raise ValueError("expected the same extra hire")
    reserve.check_order(*lines, seat, start, paid[1])
    return paid


def score(root, seed, seat, start, a, b, counts):
    pairs = rolls.load_pairs(root, seed, seat, start, a, b, counts, decision=reserve.DECISION)
    for n, pair in pairs.items():
        names, runs, draws = zip(*pair, strict=True)
        rows = rolls.cf.opening_rows(runs)
        logs = [list(reserve.costs.log.path_lines(r.path / "game.log")) for r in runs]
        paid = validate(logs, seat, start, b["changed"])
        end = rows[0]["sample_ms"]
        periods = [s for s in (300, 900, 1800) if start + s * 1000 <= end]
        early, late = [], []
        for ref, name, row, lines, hires in zip((a, b), names, rows, logs, paid, strict=True):
            if not n and any(str(row[k] if row[k] is not None else "") != ref[k] for k in KEYS):
                raise ValueError("original game changed")
            common = dict(seed=seed, seat=seat, count=n, draws="/".join(map(str, draws[0])),
                          policy=name, start_ms=start)
            early.append([common | sample for sample in reserve.score(lines, seat, start, periods, hires)])
            advance = reserve.bronze(lines, seat)
            late.append(common | dict(paid=sum(ms <= end for ms, _, _ in hires),
                                      bronze_paid=advance if advance and advance <= end else None)
                        | {k: row[k] for k in KEYS})
        for x, y in zip(*early, strict=True):
            if any(x[k] != y[k] for k in ("seconds", "sample_at", "from_ms", "through_ms")):
                raise ValueError("mismatched observation windows")
        yield [row for group in zip(*early, strict=True) for row in group], late


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path, help="copper_counterfire.py table from --from-start")
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    parser.add_argument("--only", type=int, nargs=2, metavar=("SEED", "SEAT"), action="append", default=[])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--score", type=Path, help="output prefix for windows and full games")
    args = parser.parse_args()
    counts = sorted(args.counts)
    if counts[0] != 0 or counts[-1] > 10 or len(set(counts)) != len(counts):
        parser.error("supply unique draw counts from zero to ten including zero")
    with args.games.open() as source:
        jobs = list(rolls.cases(list(csv.DictReader(source)), set(map(tuple, args.only))))
    if not jobs:
        parser.error("no changed orders")
    windows, games = [], []
    for seed, seat, start, a, b in jobs:
        root = args.roots[seat - 1]
        print(seed, seat, start, flush=True)
        if args.prepare:
            rolls.prepare(args.prepare, rolls.plan(root, seed, seat, start, a, b, counts, decision=reserve.DECISION))
        else:
            for early, late in score(root, seed, seat, start, a, b, counts):
                windows.extend(early)
                games.extend(late)
    if args.score:
        rolls.cf.panel.write(Path(str(args.score) + "-games.csv"), games)
        if windows:
            rolls.cf.panel.write(Path(str(args.score) + "-windows.csv"), windows)


if __name__ == "__main__":
    main()
