"""Measure recorded combat around Classic's ten-second worker guard orders."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hospital import EVENT
from hospital_trial import load

POST = re.compile(r"hospital\.post group=\d+ troops=\d+ worker=(\d+) enemy=(\d+)(?: guards=(\d+),(\d+))?")
HIT = re.compile(r"combat hit source=(\d+) victim=(\d+) owner=(\d+) .* hp=(\d+)")
MS = 10000


def measure(lines, seat, start, end):
    assignments = defaultdict(list)
    received, dealt = defaultdict(list), defaultdict(list)
    tracked = []
    counts = Counter()
    for line in lines:
        event = EVENT.match(line)
        if not event:
            continue
        at, player, msg = int(event[1]), int(event[2]), event[3]
        if not start <= at < end:
            continue
        if hit := HIT.match(msg):
            source, victim, owner, hp = map(int, hit.groups())
            if hp > 0 and owner == seat and player != seat:
                received[victim].append(at)
            if hp > 0 and player == seat and owner != seat:
                dealt[source, victim].append(at)
        elif player == seat and (post := POST.search(msg)):
            worker, enemy, first, second = map(int, post.groups("0"))
            assignments[worker].append(at)
            counts["orders"] += 1
            if first and at + MS <= end:
                tracked.append((at, enemy, first, second))
    counts["tracked_orders"] = len(tracked)
    for at, enemy, first, second in tracked:
        if any(at <= t < at + MS for guard in (first, second) if guard for t in dealt[guard, enemy]):
            counts["target_hit"] += 1
    for worker, times in assignments.items():
        # Renewals by this or another group can cover the same worker.
        windows = []
        for at in sorted(times):
            if windows and at <= windows[-1][1]:
                windows[-1][1] = at + MS
            else:
                windows.append([at, at + MS])
        for i, (begin, finish) in enumerate(windows):
            counts["windows"] += 1
            # Compare equal ten-second intervals free of neighboring orders.
            if (begin - MS < start or finish + MS > end
                    or (i and windows[i - 1][1] > begin - MS)
                    or (i + 1 < len(windows) and windows[i + 1][0] < finish + MS)):
                continue
            counts["observed"] += 1
            for key, edge in (("before", begin - MS), ("first", begin), ("after", finish)):
                if any(edge <= t < edge + MS for t in received[worker]):
                    counts[key] += 1
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trial", type=Path)
    args = parser.parse_args()
    totals = Counter()
    for (seed, seat), row in sorted(load(args.trial).items()):
        name = f"{seed}-p{seat}"
        with (args.trial / name / "trace").open(errors="replace") as lines:
            counts = measure(lines, seat, row["start_ms"], row["end_ms"])
        totals.update(counts)
        print(name, json.dumps(counts, sort_keys=True))
    print("total", json.dumps(totals, sort_keys=True))


if __name__ == "__main__":
    main()
