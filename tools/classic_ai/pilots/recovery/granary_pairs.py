"""Compare a controlled Classic change and trace each requested Granary."""
import argparse
import csv
from itertools import zip_longest
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import extension_rows as checks
import local_bank as bank
import supply
import territory_rows as territory
import game_log
import sim_oracle


def orders(lines, seat, stop):
    """Keep the last request even if it never started before the common cutoff."""
    pending = None
    for line in lines:
        if " build.queue b_granary " not in line and " build.start b_granary " not in line:
            continue
        prefix, ms, player, manager, event, script, verb, *_ = line.split()
        if (prefix, player, manager, event, script) != ("EE-AI", f"p{seat}", "next", "next.print", "classic_lua"):
            continue
        ms = int(ms)
        if ms > stop:
            break
        if verb == "build.queue":
            if pending is not None:
                raise ValueError(f"overlapping Granary orders at {ms}")
            pending = ms
        elif verb == "build.start":
            if pending is None:
                raise ValueError(f"missing Granary order at {ms}")
            yield pending, ms
            pending = None
    if pending is not None:
        yield pending, None


def sites(log, seat, stop):
    starts = {r["ms"]: r for r in supply.stores(game_log.path_lines(log), seat, stop=stop)}
    columns = ("store", "x", "y", "planted", "first_ms", "carriers", "deliveries", "food", "food_5m")
    for queued, started in orders(game_log.path_lines(log), seat, stop):
        site = starts.pop(started, {})
        # The queue can drop a request when no builder is available.
        yield dict(queued_ms=queued, dequeued_ms=started, observed_wait_ms=(started or stop) - queued,
                   cutoff_ms=stop, **{k: site.get(k) for k in columns})
    if starts:
        raise ValueError(f"unexpected Granary foundations in {log}")


def first_change(a, b):
    def decisions(root):
        return (line for line in checks.events(root) if " next.save " not in line)
    traces = [sim_oracle.tick_lines(root / "ticks") for root in (a, b)]
    change = sim_oracle.first_tick_difference(*traces)
    if change is None:
        if any(x != y for x, y in zip_longest(decisions(a), decisions(b))):
            raise ValueError(f"identical ticks with different decisions in {b}")
        return None
    index, _, reason = change
    if reason != "differs":
        raise ValueError(f"one run stops without diverging in {b}")
    return int(traces[1][index][1]["ms"])


def check_modules(old, new, expected):
    changed = {k for k in old.keys() | new.keys() if old.get(k) != new.get(k)}
    if changed != set(expected):
        raise ValueError(f"expected changes to {sorted(expected)}, got {sorted(changed)}")


def compare(a, b, prices, label="turngranary", modules=("build.lua",)):
    cfg = json.loads((b / "config.json").read_text())
    seat = cfg.get("candidate_seat", 1)
    seed, = cfg["seeds"]
    pair = bank.paired_folders(a, b, seed, prices, candidate_seat=seat)
    old, new = (territory.modules(folder, seat) for folder in (a, b))
    check_modules(old, new, modules)
    for folder in (a, b):
        checks.checked_ticks(folder, bank.duel.copper.read_result(folder), cfg["seconds"])
    change = first_change(a, b)
    before, after = pair
    if any(before[k] != after[k] for k in ("first_sample_ms", "last_sample_ms")):
        raise ValueError(f"mismatched samples on {seed}")
    for policy, score, folder in zip(("control", label), pair, (a, b), strict=True):
        log = folder / "game.log"
        position = territory.describe(score, log, seat, policy, withdrawals=True, metal=True,
                                      fishing=True, supply=True, deposits=True)
        position["first_changed_tick_ms"] = change
        requests = [dict(seed=seed, seat=seat, policy=policy, **r)
                    for r in sites(log, seat, int(score["last_sample_ms"]))]
        yield position, requests


def write(path, rows):
    with path.open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", required=True, type=Path, action="append", nargs=2, metavar=("OLD", "NEW"))
    parser.add_argument("--positions", required=True, type=Path)
    parser.add_argument("--sites", required=True, type=Path)
    parser.add_argument("--label", default="turngranary", help="candidate name in both CSVs")
    parser.add_argument("--module", action="append", help="exact set of changed filenames, default build.lua")
    args = parser.parse_args()
    if not args.label or args.label == "control":
        parser.error("choose a distinct name for the changed policy")
    prices = bank.exchange.prices()
    modules = args.module or ["build.lua"]
    results = [record for a, b in args.pair for record in compare(a, b, prices, args.label, modules)]
    positions = [row for row, _ in results]
    requests = [site for _, rows in results for site in rows]
    if len({(row["seed"], row["seat"], row["policy"]) for row in positions}) != len(positions):
        parser.error("duplicate comparison")
    if not requests or args.positions == args.sites:
        parser.error("expected Granary orders and two distinct output files")
    write(args.positions, positions)
    write(args.sites, requests)
