"""Match Classic emergency defenders to training receipts and count blocked training steps."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths
import crew_losses
import game_log
import granary_pairs
import priority
import worker_orders


def count(lines, seat, end, names, *, start_empty=False):
    held, empty, paid = set(), set(), {}
    samples = undefended = 0
    receipt = None
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end:
            continue
        ms, verb, body = int(event[1]), event[4], event[5]
        if verb == "next.view":
            samples += 1
            if game_log.kv(body)["army"].startswith("0/"):
                undefended += 1
        elif verb == "next.cmd":
            receipt = None
            if body.startswith("train "):
                fields = game_log.kv(body)
                if fields["result"] == "ok" and fields["n"] == fields["b"] == "1":
                    receipt = (ms, names.get(fields["a"]))
        elif verb == "next.print" and body.startswith("classic_lua reserve.defense "):
            fields = game_log.kv(body)
            if int(fields["free"]) <= 0 or int(fields["req"]) <= 0:
                raise ValueError(f"missing producer or request at {ms}")
            held.add(ms)
            if fields["army"] == "0":
                empty.add(ms)
        elif verb == "next.print" and body.startswith(("classic_lua reserve.guard ", "classic_lua reserve.line ")):
            fields = game_log.kv(body)
            # The Copper line keeps up to eight troops in the field or
            # training. Only the older pilot caps total orders per age.
            line = body.startswith("classic_lua reserve.line ")
            n = int(fields["n"])
            if (receipt != (ms, fields["class"]) or ms in paid or n < 1 or (not line and n > 4)
                    or int(fields["army"]) >= (8 if line else 4) or int(fields["threat"]) <= 0):
                raise ValueError(f"invalid emergency training at {ms}")
            if start_empty and fields["n"] == "1" and fields["army"] != "0":
                raise ValueError(f"first defender before losing the last soldier at {ms}")
            paid[ms] = fields["class"]
            receipt = None
    if not samples:
        raise ValueError("missing army observations")
    return dict(views=samples, no_land_army=undefended, blocked_steps=len(held), blocked_empty=len(empty),
                first_block=min(held, default=None), first_block_empty=min(empty, default=None),
                guards=len(paid), first_guard=min(paid, default=None), last_guard=max(paid, default=None),
                trained="/".join(paid.values()))


def full_games(inputs, names, *, start_empty=False):
    for pair in granary_pairs.score_pairs(inputs):
        after, _ = pair[1]
        seed, seat = after["seed"], int(after["seat"])
        for row, log in pair:
            orders = count(game_log.path_lines(log), seat, int(row["last_sample_ms"]), names, start_empty=start_empty)
            deaths = arrival_paths.before_delivery(game_log.path_lines(log), row)
            granary_pairs.check_change(orders["first_guard"], row["first_changed_tick_ms"] if row is after else "", seed)
            yield dict(seed=seed, seat=seat, pair=after["policy"], policy=row["policy"],
                       through_ms=int(row["last_sample_ms"]), **orders, **deaths)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--trial", action="append", nargs=2, metavar=("LABEL", "FOLDER"))
    source.add_argument("--games", action="append", type=Path, nargs=3, metavar=("SCORES", "CONTROL", "CANDIDATE"),
                        help="full games grouped under each directory by seed, with granary_pairs.py scores")
    parser.add_argument("--start-empty", action="store_true",
                        help="require zero land soldiers on each age's first emergency order")
    args = parser.parse_args()
    names = priority.units()

    def read(folder, seat, end):
        return count(game_log.path_lines(folder / "game.log"), seat, end, names, start_empty=args.start_empty)

    rows = list(crew_losses.rows(args.trial, True, reader=read) if args.trial
                else full_games(args.games, names, start_empty=args.start_empty))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
