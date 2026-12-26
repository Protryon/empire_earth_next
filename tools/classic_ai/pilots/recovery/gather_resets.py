"""Find a single worker stopped and sent to its last gathering job in the same economy update."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
import game_log

# Use single-worker receipts. A selection fingerprint cannot tell us
# which other workers were in a group order.
ORDER = re.compile(r"EE-AI (\d+) p(\d+) (?:next|-|cp) next.cmd (\w+) n=1 a=(-?\d+) b=-?\d+ ids=\w+ first=(\d+) result=ok ")
DEPOSIT = re.compile(r"EE-AI (\d+) p(\d+) - deposit unit=(\d+) cls=\d+ res=(\d+) ")
SAMPLE = re.compile(r"EE-AI (\d+) p(\d+) next next.print classic_lua t=\d+ e=(\d+) ")


def observe(lines, start=None, end=None):
    """Count after the first Copper-or-later sample, or inside a specified closed window."""
    epochs, jobs, stops, cash, detail = {}, {}, {}, {}, {}
    runs, counts = Counter(), {}
    for line in lines:
        if "next.cmd " in line:
            event = ORDER.match(line)
            if not event:
                continue
            ms, seat, act, target, worker = event.groups()
            ms, seat = int(ms), int(seat)
            if end is not None and ms > end:
                continue
            key = seat, worker
            active = ms >= start if start is not None else seat in epochs
            c = counts.setdefault(seat, Counter())
            if act == "stop":
                if active:
                    c["stops"] += 1
                    c["previous_gather"] += int(key in jobs)
                stops[key] = ms
                continue
            if act != "gather":
                jobs.pop(key, None)
                stops.pop(key, None)
                runs[key] = 0
                continue
            old = jobs.get(key)
            same = stops.pop(key, None) == ms
            if active:
                c["gathers"] += 1
                c["stop_gather"] += int(same)
                if old and old[0] == target and same and 0 < ms-old[1] <= 12000:
                    c["repeats"] += 1
                    c["no_deposit"] += int(cash.get(key, (0, 0))[0] <= old[1])
                    runs[key] += 1
                    if runs[key] >= 4:
                        c["fourth_or_later"] += 1
                    if runs[key] > c["longest"]:
                        c["longest"] = runs[key]
                        detail[seat] = worker, target, ms, cash.get(key, (0, ""))[1]
                else:
                    runs[key] = 0
            jobs[key] = target, ms
        elif " deposit " in line:
            m = DEPOSIT.match(line)
            if m:
                cash[int(m[2]), m[3]] = int(m[1]), int(m[4])
        elif " classic_lua t=" in line:
            m = SAMPLE.match(line)
            if m and int(m[3]) >= 2:
                epochs.setdefault(int(m[2]), int(m[1]))
    recorded = {seat for seat, _ in cash}
    for seat, c in sorted(counts.items()):
        if start is None and seat not in epochs:
            continue
        worker, target, ms, kind = detail.get(seat, ("", "", "", ""))
        yield dict(seat=seat, start_ms=start if start is not None else epochs[seat], stops=c["stops"],
                   previous_gather=c["previous_gather"], gathers=c["gathers"], stop_gather=c["stop_gather"],
                   repeats=c["repeats"], no_deposit=c["no_deposit"] if seat in recorded else "",
                   fourth_or_later=c["fourth_or_later"], longest=c["longest"], worker=worker, target=target,
                   last_ms=ms, previous_resource=kind)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("logs", nargs="+", type=Path)
    p.add_argument("--start-ms", type=int)
    p.add_argument("--end-ms", type=int)
    args = p.parse_args()
    writer = None
    for path in args.logs:
        key = path.parent.name if path.name == "game.log" else path.stem
        for counts in observe(game_log.path_lines(path), args.start_ms, args.end_ms):
            row = dict(game=key, **counts)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, row.keys(), lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)
    if writer is None:
        p.error("no eligible Classic command history")


if __name__ == "__main__":
    main()
