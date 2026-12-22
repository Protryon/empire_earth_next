"""Compare group membership against soldiers held by Classic, sampling both players' versions at one cutoff."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import window_pairs
import worker_orders


def snapshots(lines, seat, end):
    out = []
    for line in lines:
        if " army.roster listed=" not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end or event[4] != "next.print":
            continue
        data = game_log.kv(event[5])
        values = ("listed", "stale", "duplicate", "moved", "held", "missing", "idle", "first")
        row = {k: int(data[k]) for k in values}
        if not 0 <= row["idle"] <= row["missing"] <= row["held"] or not 0 <= row["stale"] <= row["listed"]:
            raise ValueError("inconsistent roster at " + event[1])
        if out and int(event[1]) <= out[-1]["ms"]:
            raise ValueError("roster times out of order")
        out.append(dict(ms=int(event[1]), **row))
    if not out:
        raise ValueError("no roster observations")
    return out


def summary(samples):
    result = dict(samples=len(samples), start=samples[0]["ms"], stop=samples[-1]["ms"])
    for key in ("listed", "stale", "duplicate", "moved", "held", "missing", "idle"):
        values = [row[key] for row in samples]
        result.update({key + "_sum": sum(values), key + "_max": max(values), key + "_last": values[-1]})
    return result


def compare(old, new, trace):
    window_pairs.check(old, new, ["army.lua"])
    window_pairs.check(new, trace, ["army.lua"])
    if (new / "ticks").read_bytes() != (trace / "ticks").read_bytes():
        raise ValueError(f"diagnostics changed ticks for {new}")
    for case, folder in arrivals.matched(old, new, observer=old.parent.name, label=new.parent.name):
        log = (trace if folder == new else old) / "game.log"
        data = snapshots(game_log.path_lines(log), case["seat"], case["end_ms"])
        yield case | summary(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trial", action="append", required=True, nargs=3, type=Path,
                        metavar=("WATCH", "CHANGE", "TRACE"))
    args = parser.parse_args()
    rows = [row for paths in args.trial for row in compare(*paths)]
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
