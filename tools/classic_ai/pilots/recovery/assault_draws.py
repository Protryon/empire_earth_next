"""Trace an identified group in matched Classic repeats from departure to casualties."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import center_exits
import copper_batteries as batteries
import decision_rolls

march = batteries.march
log = batteries.cf.audit.LOG


def approach(lines, seat, group, start, end):
    """Follow the group across upgrades. A passage is a sighting, not kill credit."""
    if seat not in (1, 2) or group < 1 or end <= start:
        raise ValueError("invalid approach window")
    walls = {}
    repairs = 0
    tower = passage = None
    notes = (line for line in lines if " fort." in line or " next.cmd repair " in line)
    for ms, player, verb, body, d in march.escort.events(notes, end):
        if ms < start:
            continue
        if player == 3-seat and verb == "next.cmd" and body.startswith("repair "):
            if d["a"] in walls and d["result"] == "ok" and passage is None:
                repairs += 1
        if player != seat or verb != "next.print" or d.get("group") != str(group):
            continue
        if body.startswith("fort.volley "):
            if d["type"].startswith(("b_wall_", "b_gate_")) and passage is None:
                walls.setdefault(d["target"], ms)
            if d["type"].startswith("b_guard_tower_") and tower is None:
                tower = ms
        elif body.startswith("fort.passage ") and passage is None:
            if d["target"] not in walls:
                raise ValueError("passage without a volley at that obstacle")
            passage = ms
    return dict(follow_ms=end-start, wall_targets=len(walls), first_wall_ms=min(walls.values(), default=None),
                repair_orders=repairs, passage_ms=passage, first_tower_ms=tower)


def trace(lines, seat, group, order, stop, seconds, prices, *, from_order=False):
    teams = [(t, members) for (t, gid), members in batteries.teams(lines, seat).items()
             if gid == group and t >= order]
    if len(teams) != 1:
        raise ValueError("expected one departure by the selected group")
    start, team = teams[0]
    end = (order if from_order else start) + seconds * 1000
    if seconds <= 0 or end > stop + 1 or start >= end:
        raise ValueError("incomplete battle window")
    released = [ms for ms, body, d in march.decisions(lines, seat) if ms <= start and
                body.startswith("army.release ") and int(d["id"]) == group]
    if len(released) > 1:
        raise ValueError("group released twice")
    stats = march.fight(lines, seat, team, start, end, prices, group=group)
    return team, dict(group=group, release_ms=released[0] if released else "",
                      march_ms=start, seconds=seconds, size=len(team),
                      clock="order" if from_order else "departure", observed_ms=end-start,
                      guns=sum(name in march.GUNS for name in team.values()), **stats)


def decisions(rows):
    """Also accept a verified counterfire comparison, skipping games with no changed command."""
    if rows and "count" not in rows[0]:
        rows = [dict(row, order_ms=str(at), count="0", draws="")
                for _, _, at, a, b in decision_rolls.cases(rows, set()) for row in (a, b)]
    return pairs(rows)


def pairs(rows):
    seen = set()
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        keys = ("seed", "seat", "order_ms", "count", "draws", "sample_ms")
        key = tuple(int(a[k]) for k in keys[:4])
        seed, seat, ms, n = key
        draws = a["draws"].split("/") if a["draws"] else []
        if (key in seen or seat not in (1, 2) or seed < 0 or ms <= 0 or not 0 <= n <= 10 or
                len(draws) != n or any(not 0 <= int(v) <= 65535 for v in draws) or
                a["policy"] == b["policy"] or any(a[k] != b[k] for k in keys) or
                any(not x["policy"].isascii() or not x["policy"].isalnum() for x in (a, b))):
            raise ValueError("invalid decision pair")
        seen.add(key)
        yield key, (a, b)
    if not seen:
        raise ValueError("empty table")


def draw_lines(roots, key, case, *, swaps=False):
    """Use a second recording only if all ticks and other events match."""
    seed, seat, ms, n = key
    tail = f"At{ms}R{n}" if n else ""
    who = case["policy"]
    path = roots[seat-1] / f"rng{who}{tail}00" / str(seed)
    if swaps:
        observer = roots[seat-1] / f"rng{who}Swap{tail}00" / str(seed)
        center_exits.verify(path, observer, seat, ("swap",), group="army")
        path = observer
    lines = list(log.path_lines(path/"game.log"))
    probe = f"EE-AI {ms} p{seat} next next.print classic_lua decision.roll draws="
    actual = [s[len(probe):].split(" ", 1)[0].strip() for s in lines if s.startswith(probe)]
    if actual != ([case["draws"].replace("/", ",")] if n else []):
        raise ValueError("draws do not match the scored decision")
    return lines


def score(roots, rows, group, seconds, *, from_order=False, follow=0, swaps=False):
    prices = march.escort.exchange.prices()
    for key, cases in pairs(rows):
        seed, seat, ms, n = key
        original = None
        for case in cases:
            who = case["policy"]
            lines = draw_lines(roots, key, case, swaps=swaps)
            team, row = trace(lines, seat, group, ms, int(case["sample_ms"]), seconds, prices,
                              from_order=from_order)
            if follow:
                # Both policies have the same deadline, including any delay in departure.
                end = min(ms + follow * 1000, int(case["sample_ms"]))
                row.update(approach(lines, seat, group, row["march_ms"], end))
            if original is None:
                original = team
            yield dict(seed=seed, seat=seat, order_ms=ms, count=n, policy=who,
                       retained=sum(original.get(k) == v for k, v in team.items()),
                       joined="/".join(f"{k}:{v}" for k, v in team.items() if original.get(k) != v),
                       absent="/".join(f"{k}:{v}" for k, v in original.items() if team.get(k) != v),
                       **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("draws", type=Path, help="one decision verified by decision_rolls.py")
    parser.add_argument("roots", nargs=2, type=Path)
    parser.add_argument("--group", type=int, required=True)
    parser.add_argument("--seconds", type=int, default=300)
    parser.add_argument("--from-order", action="store_true", help="charge any delay to the party's battle window")
    parser.add_argument("--swaps", action="store_true",
                        help="verify and use an extra recording with army.swap events for each arm")
    parser.add_argument("--follow", type=int, default=0,
                        help="track wall and tower orders for this many seconds from the decision or until cutoff")
    args = parser.parse_args()
    with args.draws.open() as f:
        rows = list(score(args.roots, list(csv.DictReader(f)), args.group, args.seconds,
                          from_order=args.from_order, follow=args.follow, swaps=args.swaps))
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
