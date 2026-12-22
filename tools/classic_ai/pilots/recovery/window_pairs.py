"""Compare two Classic trial scripts from one verified save at the earlier common sample."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import granary_pairs
import local_trial
import push_orders
import raid_parties
import recall_cycles
import territory_rows


def check(before, after, modules):
    if before.resolve() == after.resolve():
        raise ValueError("expected different trial folders")
    old, seed, start, _ = arrivals.source(before)
    new, seed2, start2, _ = arrivals.source(after)
    keys = ("source", "checkpoint", "candidate_seat")
    if seed2 != seed or start2 != start or any(old[k] != new[k] for k in keys):
        raise ValueError(f"mismatched checkpoints or seats in {after}")
    seat = old["candidate_seat"]
    for pl in (seat, 3 - seat):
        granary_pairs.check_modules(territory_rows.modules(before, pl), territory_rows.modules(after, pl),
                                    modules if pl == seat else [])
    return seed, seat


def paired(before, after, modules, prices):
    seed, seat = check(before, after, modules)
    scores = local_trial.score(before, after, seed, prices)
    for folder, score in zip((before, after), scores, strict=True):
        label, log = folder.parent.name, folder / "game.log"
        row = territory_rows.describe(score, log, seat, label, deposits=True, fishing=True, withdrawals=True)
        yield dict(pair=after.parent.name, **row), log


def write(stream, rows):
    writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


def parties(record, log):
    for role in ("raid", "push"):
        for group in raid_parties.measure(game_log.path_lines(log), int(record["seat"]),
                                          int(record["last_sample_ms"]), pushes=role == "push"):
            yield dict(**record, role=role, **group)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, required=True, help="directory of earlier trials by seed")
    parser.add_argument("--module", action="append", required=True, help="module that should differ for the trial seat")
    parser.add_argument("--cycles", type=Path, help="also write automatic recalls at the same cutoff")
    parser.add_argument("--pushes", type=Path, help="also write town attacks at the same cutoff")
    parser.add_argument("--parties", type=Path, help="trace raid and town attack members at the same cutoff")
    parser.add_argument("folders", type=Path, nargs="+")
    args = parser.parse_args()
    prices = local_trial.bank.exchange.prices()
    reports = [(path, measure, []) for path, measure in
               ((args.cycles, recall_cycles.measure), (args.pushes, push_orders.measure)) if path]
    scores, groups = [], []
    for trial in args.folders:
        for row, log in paired(args.base / trial.name, trial, args.module, prices):
            scores.append(row)
            record = {k: row[k] for k in ("pair", "seed", "seat", "policy", "last_sample_ms")}
            if args.parties:
                groups.extend(parties(record, log))
            for _, measure, records in reports:
                totals = measure(game_log.path_lines(log), int(row["seat"]), int(row["last_sample_ms"]))
                records.append(dict(**record, **totals))
    if args.parties:
        if not groups:
            parser.error("no launch records in either policy")
        with args.parties.open("w", newline="") as output:
            write(output, groups)
    for path, _, records in reports:
        with path.open("w", newline="") as output:
            write(output, records)
    write(sys.stdout, scores)
