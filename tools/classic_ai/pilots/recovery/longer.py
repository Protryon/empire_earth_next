"""Measure the two second-seat follow-ups at the last common sample."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import extension_rows
import game_log
import local_bank
import territory_rows
import worker_orders


def under_attack(log, seed):
    """Count orders including repeats, then deaths separately in the same interval."""
    start, stop = (145, 150) if seed == 494 else (110, 116)
    samples = game_log.read(log)[2][2]
    window = samples[2 * start + 1:2 * stop + 1]
    first, last = samples[2 * start][0], window[-1][0]
    if any(not 0 <= ms - minute * 60_000 < 1000 for ms, minute in ((first, start), (last, stop))):
        raise ValueError(f"missing sample in {log}")
    danger = militia = 0
    for line in game_log.path_lines(log):
        event = worker_orders.EVENT.match(line)
        if not event or event[2] != "2" or event[4] != "next.print" or not first < int(event[1]) <= last:
            continue
        if event[5].startswith("classic_lua flee "):
            danger += int(game_log.kv(event[5])["n"])
        elif event[5].startswith("classic_lua militia run "):
            militia += int(game_log.kv(event[5])["citizens"])
    orders = worker_orders.order_summary(game_log.path_lines(log), 2, per_death=True, include_evacuations=True)
    deaths = [r for r in orders.get("casualties", []) if first < r["ms"] <= last]
    return dict(window_from_ms=first, window_to_ms=last, window_danger=danger, window_militia=militia,
                window_deaths=len(deaths), window_gathered=sum(sum(game_log.five(s["got"])) for _, s in window),
                window_working=sum(game_log.five(window[-1][1]["gather"])))


def measure(root, original, holdout, replay):
    prices = local_bank.exchange.prices()
    for seed, tag in ((494, "cashminute"), (496, "shortexit")):
        control = root / "base-0" / str(seed)
        trial = root / f"{tag}-2" / str(seed)
        sides = (control, trial)
        pair = local_bank.paired_folders(*sides, seed, prices, candidate_seat=2)
        if pair[0]["last_sample_ms"] != pair[1]["last_sample_ms"]:
            raise ValueError(f"mismatched cutoff on {seed}")
        for case, row, folder, label in zip(("base", f"swap-{tag}"), pair, sides, ("control", tag), strict=True):
            result = local_bank.duel.copper.read_result(folder)
            ticks = extension_rows.checked_ticks(folder, result, 9000)
            if seed == 496:
                _, matched, events = extension_rows.check_prefix(holdout / case / "496", folder)
            elif folder == control:
                # The original used the preceding save format. Compare the
                # uninterrupted run through the shorter time limit.
                earlier = local_bank.duel.copper.read_result(original)
                matched = extension_rows.checked_ticks(original, earlier, 6600)
                prefix = (original / "ticks").read_bytes()
                if not prefix.endswith(b"\n") or not (folder / "ticks").read_bytes().startswith(prefix):
                    raise ValueError("changed first 110 minutes on 494")
                events = None
            else:
                end = local_bank.duel.copper.read_result(replay)["game_ms"]
                matched = local_bank.duel.copper.compare(folder, replay, allow_drift=True, trial_end_ms=end)
                if not isinstance(matched, int) or not matched:
                    raise ValueError(f"changed checkpoint replay on 494: {matched}")
                events = None
            values = territory_rows.describe(row, folder / "game.log", 2, label, withdrawals=True,
                                             metal=True, supply=True, fishing=True)
            yield dict(values, enemy_epoch=row["epoch"], ticks=ticks,
                       earlier_ticks=matched, earlier_events=events, **under_attack(folder / "game.log", seed))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="extended games")
    parser.add_argument("original", type=Path, help="110-minute unchanged game on 494")
    parser.add_argument("holdout", type=Path, help="base and swap-shortexit banks on 496")
    parser.add_argument("replay", type=Path, help="cashminute replay starting at 72 minutes on 494")
    rows = list(measure(**vars(parser.parse_args())))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
