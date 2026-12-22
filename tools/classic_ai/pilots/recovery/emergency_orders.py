"""Match Classic emergency defenders to training receipts and count blocked training steps."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import priority
import worker_orders


def count(lines, seat, end, names):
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
        elif verb == "next.print" and body.startswith("classic_lua reserve.guard "):
            fields = game_log.kv(body)
            if (receipt != (ms, fields["class"]) or ms in paid or not 1 <= int(fields["n"]) <= 4
                    or int(fields["army"]) >= 4 or int(fields["threat"]) <= 0):
                raise ValueError(f"invalid emergency training at {ms}")
            paid[ms] = fields["class"]
            receipt = None
    if not samples:
        raise ValueError("missing army observations")
    return dict(views=samples, no_land_army=undefended, blocked_steps=len(held), blocked_empty=len(empty),
                first_block=min(held, default=None), first_block_empty=min(empty, default=None),
                guards=len(paid), first_guard=min(paid, default=None), last_guard=max(paid, default=None),
                trained="/".join(paid.values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trial", action="append", nargs=2, required=True, metavar=("LABEL", "FOLDER"))
    names = priority.units()

    def read(folder, seat, end):
        return count(game_log.path_lines(folder / "game.log"), seat, end, names)

    rows = list(crew_losses.rows(parser.parse_args().trial, True, reader=read))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
