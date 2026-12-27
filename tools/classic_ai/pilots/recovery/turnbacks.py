"""Count rapid reversals of land objectives and follow the original troops after contact."""
import argparse
from collections import defaultdict, deque
import csv
from math import dist
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_alarms
import joined_fights
import town_traffic

transfers = joined_fights.transfers
march = transfers.march
ORDER = re.compile(r"army.task id=(\d+) mission=2 territory at=(\d+),(\d+) units=(\d+)")


def changes(lines, seat, end):
    """Count A/B/A triples. A long excursion or another mission breaks the sequence."""
    tails = defaultdict(lambda: deque(maxlen=3))
    territory = turns = continued = 0
    first = None
    for ms, body, d in march.decisions(lines, seat, prefixes=("army.task ", "army.continue ", "dispatch.release ")):
        if ms > end:
            break
        gid = int(d["id"])
        if body.startswith("army.continue "):
            if first is None:
                first = (ms, gid, d)
            continued += 1
            continue
        match = ORDER.fullmatch(body)
        if not match:
            tails.pop(gid, None)
            continue
        _, x, y, n = map(int, match.groups())
        territory += 1
        q = tails[gid]
        q.append((ms, (x, y), n))
        if len(q) == 3:
            a, b, c = q
            if (0 <= ms-a[0] <= 600_000 and 0 <= ms-b[0] <= 20_000 and b[2] >= 6
                    and a[1] == c[1] and dist(b[1], c[1]) >= 12):
                turns += 1
    return dict(territory=territory, turns=turns, continued=continued), first


def party(logs, seat, when, group):
    """Use the whole original cohort, including anyone lost before the decision."""
    parties = []
    for lines in logs:
        teams = transfers.copper_batteries.teams(lines, seat)
        launches = [(t, members) for (t, gid), members in teams.items() if t <= when and gid == group]
        if not launches:
            raise ValueError("expected a recorded army deployment")
        parties.append(max(launches, key=lambda pair: pair[0]))
    if parties[0] != parties[1]:
        raise ValueError("the matched armies did not deploy together")
    return parties[0]


def progress(lines, seat, group, start, stop, order):
    """Use sampled group centres only until recall or return."""
    here, at = (tuple(map(int, order[k].split(","))) for k in ("here", "at"))
    initial = closest = dist(here, at)
    reason = ""
    count = 0
    for ms, _, d in march.decisions(lines, seat, prefixes=("dispatch.release ", "army.returned ")):
        if start <= ms <= stop and int(d["id"]) == group:
            stop, reason = ms, d.get("why", "returned")
            break
    tag = f" p{seat} next next.print group id={group} "
    for line in lines:
        if tag not in line:
            continue
        ms = int(line.split()[1])
        if start < ms < stop:
            d = march.cf.play.KV(line.partition(" |")[0])
            closest = min(closest, dist(at, (int(d["x"]), int(d["y"]))))
            count += 1
    return dict(observations=count, distance=round(initial, 2), closest=round(closest, 2), release=reason)


def recall(lines, seat, end):
    """Require a matching return order before following the detachment."""
    pending = None
    count = 0
    first = None
    for ms, body, d in march.decisions(lines, seat, prefixes=("dispatch.outmatched ", "dispatch.cover ", "dispatch.release ")):
        if ms > end:
            break
        gid = int(d["id"])
        if pending:
            when, group, info = pending
            if (not body.startswith("dispatch.release ") or (ms, gid) != (when, group)
                    or d["why"] != "home" or d["task"] != "attack" or info["n"] != d["n"]):
                raise ValueError("unexpected return order for outmatched army")
            if first is None:
                first = ms, gid, dict(info, at=d["at"])
            count += 1
            pending = None
        elif body.startswith(("dispatch.outmatched ", "dispatch.cover ")):
            pending = ms, gid, d
    if pending:
        raise ValueError("missing return order for outmatched army")
    return dict(outmatched=count), first


def returned(lines, seat, group, start, end):
    """Give the first actual return time, or leave it blank on a wipeout."""
    for ms, _, d in march.decisions(lines, seat, prefixes=("army.returned ",)):
        if start <= ms <= end and int(d["id"]) == group:
            return dict(return_ms=ms, returned=int(d["n"]), arrived=int(d["home"]))
    return dict(return_ms=None, returned=None, arrived=None)


def measure(root, a, b, prices, *, recalls=False):
    end, seat = int(a["sample_ms"]), int(a["seat"])
    paths = [root / a["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [(p / "game.log").read_text().splitlines() for p in paths]
    action = recall if recalls else changes
    tallies, first = zip(*(action(lines, seat, end) for lines in logs), strict=True)
    if first[0]:
        raise ValueError("control already has the tested rule")
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    joined_fights.verify_ticks(*ticks, first[1][0] if first[1] else None)
    details = dict(at_ms=None, group=None, active=None, departure_ms=None, original=None)
    if first[1]:
        at, group, order = first[1]
        departed, members = party(logs, seat, at, group)
        details.update(at_ms=at, group=group, active=order["n"], departure_ms=departed, original=len(members))
        if recalls:
            details.update({k: order.get(k) for k in ("own", "guard", "foe", "ranged", "here", "to")})
    for scores, lines, changeset in zip((a, b), logs, tallies, strict=True):
        row = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=scores["policy"],
                   end_ms=end, **changeset, **details)
        if first[1]:
            if recalls:
                row.update(returned(lines, seat, group, at, end))
            for seconds in (300, 600):
                stop = at + seconds * 1000
                if stop > end:
                    continue
                results = march.fight(lines, seat, members, at, stop, prices, follow=True, departed=departed,
                                      walls=transfers.wall_targets(lines, seat, at, stop), structures=True)
                results.update(progress(lines, seat, group, at, stop, order))
                if recalls:
                    town = copper_alarms.window(lines, seat, at, stop, prices)
                    results.update({f"town_{k}": town[k] for k in (
                        "civilians", "enemy_civilians", "exchange", "delivered_no_wood", "net_no_wood",
                    )})
                row.update({f"{key}_{seconds}": value for key, value in results.items()})
        yield row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("panel", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--recalls", action="store_true", help="follow outmatched groups recalled during a home alarm")
    args = p.parse_args()
    with args.panel.open() as stream:
        pairs = town_traffic.paired(list(csv.DictReader(stream)))
        prices = march.escort.exchange.prices()
        rows = [row for a, b in zip(pairs, pairs, strict=True) for row in measure(args.root, a, b, prices, recalls=args.recalls)]
    with args.output.open("x", newline="") as stream:
        fields = dict.fromkeys(k for row in rows for k in row)
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
