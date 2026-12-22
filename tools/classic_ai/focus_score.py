"""Count militia target changes by defender composition in matched Copper games."""
import argparse
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange
import hospital


FIGHT = re.compile(r"militia fight citizens=(\d+) soldiers=(\d+) raiders=(\d+) ")
FOCUS = re.compile(r"trial\.focus redirected=(\d+)\b")


def coverage(lines, seat, cutoff):
    counts = dict.fromkeys(("fights", "multiple_raiders", "multiple_with_soldiers", "changed_calls", "redirected",
                            "citizen_only_calls", "soldier_only_calls", "mixed_calls"), 0)
    pending = None
    for line in lines:
        event = hospital.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > cutoff:
            continue
        if fight := FIGHT.search(event[3]):
            citizens, soldiers, raiders = map(int, fight.groups())
            counts["fights"] += 1
            counts["multiple_raiders"] += raiders > 1
            counts["multiple_with_soldiers"] += raiders > 1 and soldiers > 0
            pending = (event[1], citizens, soldiers, raiders)
        elif focus := FOCUS.search(event[3]):
            if pending is None or pending[0] != event[1]:
                raise ValueError("target change without a matching militia fight")
            _, citizens, soldiers, raiders = pending
            n = int(focus[1])
            if raiders < 2 or not 0 < n <= citizens + soldiers:
                raise ValueError("invalid number of targets or defenders")
            if "soldiers_only=1" in event[3] and n > soldiers:
                raise ValueError("more soldier redirects than dispatched soldiers")
            kind = "mixed" if citizens and soldiers else "soldier_only" if soldiers else "citizen_only"
            counts[kind + "_calls"] += 1
            counts["changed_calls"] += 1
            counts["redirected"] += n
            pending = None
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verified", type=Path)
    parser.add_argument("trial", type=Path)
    args = parser.parse_args()
    writer = None
    for seed, seat, _, end in exchange.matched([args.verified, args.trial]):
        with (args.trial / f"{seed}-p{seat}" / "trace").open(errors="replace") as trace:
            row = dict(seed=seed, seat=seat, cutoff_ms=end, **coverage(trace, seat, end))
        if writer is None:
            writer = csv.DictWriter(sys.stdout, row.keys(), lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)


if __name__ == "__main__":
    main()
