"""Measure how long a Classic player spends ready, fighting, or waiting."""

import argparse
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
import re


LINE = re.compile(
    r"EE-AI (\d+) p(\d+) next next\.print classic_lua strategy\.operation "
    r"kind=(\w+) state=(\w+) have=(-?\d+) need=(\d+)\b"
)


@dataclass(frozen=True)
class Event:
    ms: int
    kind: str
    state: str
    have: int
    need: int


@dataclass
class Totals:
    spells: int = 0
    ms: int = 0
    longest: int = 0
    sent: int = 0


def events(lines, seat):
    """The same trace can contain several seats. Each kind has its own clock."""
    last = {}
    for line in lines:
        if "classic_lua strategy.operation " not in line:
            continue
        match = LINE.search(line)
        if not match:
            raise ValueError(f"unrecognized operation record {line[:160]}")
        if int(match[2]) != seat:
            continue
        event = Event(int(match[1]), match[3], match[4], int(match[5]), int(match[6]))
        if event.ms <= last.get(event.kind, -1):
            raise ValueError("timestamps overlap, split the log by game or reload")
        last[event.kind] = event.ms
        yield event


def summarize(records, start=0, end=None):
    """Clip runs to [start, end). A periodic heartbeat is not a new attempt.

    Without a known observation cutoff, stop at the last transition or
    heartbeat of either operation. Never attribute time before the first
    record. A send event counts its units only on the actual departure.
    """
    if start < 0 or end is not None and end <= start:
        raise ValueError("invalid time window")
    result, current = defaultdict(Totals), {}
    last_ms = -1

    def close(event, stop):
        duration = stop - max(start, event.ms)
        if duration > 0:
            total = result[event.kind, event.state]
            total.spells += 1
            total.ms += duration
            total.longest = max(total.longest, duration)

    for event in records:
        if end is not None and event.ms >= end:
            continue
        last_ms = max(last_ms, event.ms)
        if event.state == "sent" and event.ms >= start:
            result[event.kind, event.state].sent += event.have
        previous = current.get(event.kind)
        if previous:
            if previous.state == event.state and event.state != "sent":
                continue
            close(previous, event.ms)
        current[event.kind] = event
    for event in current.values():
        close(event, end if end is not None else last_ms)
    if not result:
        raise ValueError("no operation intervals in this time window for this seat")
    return dict(result)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("log", type=Path)
    p.add_argument("--seat", type=int, required=True)
    p.add_argument("--from-ms", type=int, default=0)
    p.add_argument("--until-ms", type=int, help="exclusive end of a known observation window")
    args = p.parse_args()
    with args.log.open(encoding="utf-8", errors="replace") as lines:
        try:
            totals = summarize(events(lines, args.seat), args.from_ms, args.until_ms)
        except ValueError as why:
            p.error(str(why))
    print("Operation  State          Spells   Minutes   Longest (min)  Units sent")
    for (kind, state), t in sorted(totals.items(), key=lambda item: (item[0][0], -item[1].ms)):
        print(f"{kind:10} {state:14} {t.spells:6d} {t.ms / 60000:9.2f} {t.longest / 60000:15.2f} {t.sent:11d}")


if __name__ == "__main__":
    main()
