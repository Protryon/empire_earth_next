"""Review one Classic seat in a playtest log or a local duel trace."""

import argparse
from collections import Counter
from pathlib import Path
import re


LINE = re.compile(
    r"EE-AI (\d+) p(\d+) next next\.print classic_lua purchases "
    r"pending=(\d+)/(\d+)/(\d+)/(\d+) paused=(\d+) (.*?) deferred=\[([^\]]*)\]"
)
KINDS = ("ordinary", "defense", "siege", "raid", "paused")


def counts(fields):
    result = Counter()
    for field in fields.split():
        key, value = field.split("=")
        if key in result or not value.isdigit():
            raise ValueError(f"unexpected purchase counter {field}")
        result[key] = int(value)
    return result


def samples(lines, seat, start=0, end=None):
    for line in lines:
        if "classic_lua purchases " not in line:
            continue
        match = LINE.search(line)
        if not match:
            raise ValueError(f"unrecognized purchase record {line[:160]}")
        ms, player, *numbers = map(int, match.groups()[:7])
        if player != seat or ms < start or (end is not None and ms > end):
            continue
        pending = Counter(dict(zip(KINDS, numbers, strict=True)))
        accepted = counts(match[8])
        deferred = counts(match[9])
        if sum(pending.values()) - pending["paused"] != sum(deferred.values()):
            raise ValueError(f"unexplained pending units at {ms} ms for player {seat}")
        yield ms, pending, accepted, deferred


def summarize(records):
    """Sum receipt counts once per interval. Repeated queue snapshots are exposure."""
    reports, orders, blocked, waiting = Counter(), Counter(), Counter(), Counter()
    for ms, pending, actions, reasons in records:
        if reports and ms <= reports["last_ms"]:
            raise ValueError("timestamps overlap, split the log by game or reload")
        reports.setdefault("first_ms", ms)
        reports["last_ms"] = ms
        reports["samples"] += 1
        reports["with_orders"] += int(sum(reasons.values()) > 0)
        orders.update(actions)
        waiting.update(pending)
        blocked.update(reasons)
    if not reports:
        raise ValueError("no purchase samples in this time window for this seat")
    return reports, orders, waiting, blocked


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("log", type=Path)
    p.add_argument("--seat", type=int, required=True)
    p.add_argument("--from-ms", type=int, default=0)
    p.add_argument("--through-ms", type=int)
    args = p.parse_args()
    with args.log.open(encoding="utf-8", errors="replace") as lines:
        try:
            meta, orders, waiting, blocked = summarize(samples(lines, args.seat, args.from_ms, args.through_ms))
        except ValueError as why:
            p.error(str(why))
    n, total = meta["samples"], sum(blocked.values())
    print(f'{n} reports from {meta["first_ms"]} through {meta["last_ms"]} ms')
    print(f'{meta["with_orders"]} reports with unpaid units')
    print(f'{orders.pop("refused", 0)} command refusals')
    print("Accepted commands by purpose")
    for key, count in orders.most_common():
        print(f"  {key:14} {count:8}")
    print("Average units pending or paused per report")
    for key in KINDS:
        print(f"  {key:14} {waiting[key] / n:8.2f}")
    if total:
        print("Share of pending units across samples, including repeated waits")
        for key, count in blocked.most_common():
            print(f"  {key:14} {count / total:8.1%}")


if __name__ == "__main__":
    main()
