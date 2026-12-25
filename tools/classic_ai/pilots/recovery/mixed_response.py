"""Follow the original citizen defenders in a split militia attack with one soldier."""
import argparse
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_chase as chase

WINDOWS = (30, 60, 300)


def mixed(events, start, soldier):
    """Require one complete set of receipts across every militia target."""
    count, targets, participants, mixed_ids = None, set(), set(), set()
    for time, verb, fields, units in events:
        if time < start:
            continue
        if time > start:
            break
        if verb == "fight":
            if count is not None or int(fields["soldiers"]) != 1 or int(fields["citizens"]) < 1:
                raise ValueError("expected one soldier with workers")
            count = 1 + int(fields["citizens"])
        elif count and len(participants) < count:
            if (verb != "attack" or not units or participants.intersection(units)
                    or len(set(units)) != len(units) or int(fields["a"]) in targets):
                raise ValueError("unverified mixed attack")
            targets.add(int(fields["a"]))
            participants.update(units)
            if soldier in units:
                mixed_ids = set(units) - {soldier}
    if len(participants) != count or not mixed_ids:
        raise ValueError("incomplete roster or missing soldier")
    return participants - {soldier}, mixed_ids


def only_soldier(events, start, soldier):
    calls = [(verb, data, group) for time, verb, data, group in events if time == start]
    if (len(calls) != 2 or calls[0][0] != "fight" or int(calls[0][1]["citizens"]) != 0
            or int(calls[0][1]["soldiers"]) != 1 or calls[1][0] != "attack" or calls[1][2] != [soldier]):
        raise ValueError("expected the original soldier on his own")
    return int(calls[1][1]["a"])


def check_time(a, b, seat, start):
    prefix = f"EE-AI {start} p{seat} - next.print classic_lua militia fight "
    for x, y in zip_longest(a, b):
        if x != y:
            if x and y and x.startswith(prefix) and y.startswith(prefix):
                return
            raise ValueError("history changed before the mixed response")
    raise ValueError("response unchanged")


def study(roots, rows, soldier, unit_type):
    if len(rows) != 2:
        raise ValueError("select a single paired response")
    a, b = rows
    seat, start = int(a["seat"]), int(b["order_ms"])
    end = start + 1000 * max(WINDOWS)
    if (a["order_ms"] or seat not in (1, 2) or end > int(a["sample_ms"]) or a["policy"] == b["policy"]
            or any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
        raise ValueError("not a matched response with full follow-up")
    files = [chase.copper_panel.folder_for(roots[0], r, roots[1])/"game.log" for r in rows]
    with files[0].open() as left, files[1].open() as right:
        check_time(left, right, seat, start)
    lines = chase.orders.game_log.path_lines
    records = [list(chase.commands(lines(f), seat, end)) for f in files]
    # Confirm the only soldier by the typed death record later in the original game.
    typed = [chase.orders.game_log.kv(body) for t, verb, body in
             chase.metal_crews.events(lines(files[0]), seat, sys.maxsize)
             if verb == "unit.death" and t >= start and f" id={soldier} " in body+" "]
    if len(typed) != 1 or typed[0]["unit"] != unit_type:
        raise ValueError("unverified soldier")
    crew, together = mixed(records[0], start, soldier)
    target = only_soldier(records[1], start, soldier)
    if not any(t == start and verb == "attack" and soldier in units and int(data["a"]) == target
               for t, verb, data, units in records[0]):
        raise ValueError("soldier changed target")
    for row, events in zip(rows, records, strict=True):
        for label, group in (("all", crew), ("same_target", together), ("elsewhere", crew-together)):
            for score in chase.outcomes(events, group, start, WINDOWS):
                yield dict(seed=a["seed"], seat=seat, comparison=b["policy"], policy=row["policy"],
                           order_ms=start, soldier=soldier, target=target, group=label,
                           workers="/".join(map(str, sorted(group)))) | score


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path)
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("soldier", type=int)
    parser.add_argument("unit_type")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.games.open() as f:
        rows = list(csv.DictReader(f))
    scores = list(study(args.roots, rows, args.soldier, args.unit_type))
    chase.copper_panel.write(args.output, scores)
    print(len(scores), "worker observations")


if __name__ == "__main__":
    main()
