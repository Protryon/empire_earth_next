"""Count offers to build Classic farm plots and match accepted repairs to them."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import worker_orders


def measure(lines, seat, end):
    pending, issued, workers = set(), Counter(), set()
    totals = Counter()
    for line in lines:
        if "plot.check " not in line and "next.cmd repair " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end:
            continue
        ms, verb, body = int(event[1]), event[4], event[5].partition(" | ")[0]
        fields = game_log.kv(body)
        if verb == "next.print" and body.startswith("classic_lua plot.check "):
            short, active = bool(int(fields["short"])), int(fields["n"]) > 0
            wait = int(fields["wait"])
            totals.update(offers=1, short=int(short), building=int(active), both=int(short and active),
                          started=int(int(fields["hp"]) > 1), deferred=wait)
            if not wait:
                pending.add((ms, fields["worker"], fields["site"]))
        elif verb == "next.cmd" and body.startswith("repair "):
            key = ms, fields.get("first"), fields["a"]
            if key not in pending:
                continue
            pending.remove(key)
            if fields["n"] == "1" and fields["result"] == "ok":
                issued[key[2]] += 1
                workers.add(key[1])
            else:
                totals["refused"] += 1
    keys = "offers short building both started deferred refused".split()
    return {k: totals[k] for k in keys} | dict(
        unmatched=len(pending), accepted=issued.total(), workers=len(workers),
        sites=len(issued), most=max(issued.values(), default=0))


def read(folder, seat, end):
    return measure(game_log.path_lines(folder / "game.log"), seat, end)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trial", action="append", required=True, nargs=2, metavar=("LABEL", "FOLDER"))
    args = parser.parse_args()
    records = [r for r in crew_losses.rows(args.trial, True, reader=read) if r["policy"] != "control"]
    writer = csv.DictWriter(sys.stdout, records[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
