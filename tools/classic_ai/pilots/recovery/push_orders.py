"""Measure Classic attacks on towns, including the decisions seen by the pushwatch pilot."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import granary_pairs
import worker_orders


def opportunity(tally, fields):
    """Apply the two candidate rules to a pushwatch sample. Each check is counted once."""
    tally["checks"] += 1
    if int(fields["raid"]):
        return
    if int(fields["select"]) < 20:
        tally["below_minimum"] += int(fields["ahead"])
        return
    epoch = int(fields["epoch"])
    if (int(fields["ahead"]) or int(fields["threat"]) or not int(fields["top"])
            or epoch < 3 or epoch < int(fields["enemy"]) + 2):
        return
    tally["quiet_lead"] += 1
    power = int(fields["go"])
    army, top = int(fields["army"]), int(fields["top"])
    if power < 2 * (army + top):
        return
    tally["one_tower"] += 1
    tally["two_towers"] += power >= 2 * (army + 2 * top)
    tally["with_samson"] += int(fields["sampson"]) > 0
    tally["with_guns"] += int(fields["guns"]) > 0
    tally["with_siege"] += int(fields["engines"]) > 0
    tally["any_siege"] += int(fields["held"]) + int(fields["free"]) > 0


def measure(lines, seat, end):
    tally = Counter()
    first = None
    for line in lines:
        if "push." not in line and "army.push " not in line and "army.raid sent=" not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or m[4] != "next.print" or int(m[2]) != seat:
            continue
        ms = int(m[1])
        if end is not None and ms > end:
            continue
        msg = m[5].partition(" | ")[0].removeprefix("classic_lua ")
        f = game_log.kv(msg)
        if msg.startswith("army.raid sent="):
            tally["raids"] += 1
        elif msg.startswith("push.check "):
            opportunity(tally, f)
        elif msg.startswith("push.open "):
            tally["opened"] += 1
        elif msg.startswith("push.edge "):
            tally["allowed"] += 1
        elif msg.startswith("army.push sent="):
            if first is None:
                first = ms
            tally["pushes"] += 1
            tally["sent"] += int(f["sent"])
            tally["small"] += int(f["sent"]) < 20
        elif msg.startswith("army.push back "):
            tally["retreats"] += 1
            tally["back_" + f["why"]] += 1
        elif msg.startswith("army.push done "):
            tally["finished"] += 1
            tally["finished_sent"] += int(f["sent"])
            tally["finished_left"] += int(f["back"])
            tally["nowhere"] += f["why"] == "nowhere"
    keys = ("checks below_minimum quiet_lead one_tower two_towers with_samson with_guns with_siege any_siege "
            "opened allowed raids pushes sent small retreats back_losing back_attrition back_bled back_time "
            "finished finished_sent finished_left nowhere")
    return dict(first_ms=first, **{name: tally[name] for name in keys.split()})


def records(args):
    if args.trial:
        def read(folder, seat, end):
            return measure(game_log.path_lines(folder / "game.log"), seat, end)

        yield from crew_losses.rows(args.trial, True, reader=read)
    elif args.scores:
        for pair in granary_pairs.score_pairs(args.scores):
            for row, path in pair:
                seat, end = int(row["seat"]), int(row["last_sample_ms"])
                result = measure(game_log.path_lines(path), seat, end)
                yield dict(seed=row["seed"], seat=seat, policy=row["policy"], through_ms=end, **result)
    else:
        for seat, path in args.log:
            result = measure(game_log.path_lines(Path(path)), int(seat), None)
            yield dict(log=Path(path).name, seat=seat, **result)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    sources = ap.add_mutually_exclusive_group(required=True)
    sources.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    sources.add_argument("--scores", nargs=3, action="append", type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    sources.add_argument("--log", nargs=2, action="append", metavar=("SEAT", "LOG"))
    rows = list(records(ap.parse_args()))
    if not rows:
        ap.error("no matching attack windows")
    output = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    output.writeheader()
    output.writerows(rows)
