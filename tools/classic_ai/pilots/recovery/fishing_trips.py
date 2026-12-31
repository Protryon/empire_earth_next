"""Find repeated fishing orders and rapid changes of fishing spot."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import copper
import fisheries
import game_log
import local_bank


def boats(lines, end):
    """Use receipts, deaths and boat-specific traces to identify earlier orders."""
    events = defaultdict(list)
    known = set()
    fishing = local_bank.fishing_classes()
    for line in lines:
        if not any(mark in line for mark in ("- deposit ", "next.cmd ", "next.death unit=boat ",
                                              "next.print classic_lua sea.withdraw ",
                                              "next.print classic_lua fishing.keep ",
                                              "next.print classic_lua fishing.retry ")):
            continue
        event = fisheries.TRACE.match(line)
        if not event or (ms := int(event[1])) > end:
            continue
        seat, text = int(event[2]), event[3]
        if text.startswith(("next next.cmd ", "- next.cmd ")):
            if " n=1 " not in text or " result=ok " not in text + " ":
                continue
            data = game_log.kv(text)
            if "first" not in data:
                continue
            kind = text.split()[2]
            events[seat, int(data["first"])].append((ms, kind, int(data["a"]) if kind == "gather" else None))
        elif text.startswith("- deposit "):
            data = game_log.kv(text)
            if data["res"] != "2" or data["cls"] not in fishing:
                continue
            key = seat, int(data["unit"])
            known.add(key)
            events[key].append((ms, "deposit", int(data["amount"])))
        elif text.startswith("next next.death unit=boat "):
            data = game_log.kv(text)
            key = seat, int(data["id"])
            known.add(key)
            events[key].append((ms, "death", "removed" if game_log.off_map_citizen(line) else data["killer"]))
        elif text.startswith(("next next.print classic_lua ", "- next.print classic_lua ")) and (
                text.split()[3] in ("sea.withdraw", "fishing.keep", "fishing.retry")):
            known.add((seat, int(game_log.kv(text)["boat"])))
    for key in sorted(known):
        yield *key, events[key]


def changes(orders):
    """Compare consecutive accepted gathers. Count overlapping A-B-A triples.

    This measures orders given. An intervening delivery can make a switch
    reasonable. Movement and deposits need separate evidence.
    """
    switches = returns = longest = length = 0
    prior = previous = last = None
    for ms, target in orders:
        if last is not None and 0 <= ms - last <= 15_000 and target != previous:
            switches += 1
            if target == prior:
                returns += 1
                length += 1
                longest = max(longest, length)
            else:
                length = 2
            prior = previous
        else:
            length = 1
            prior = None
        last, previous = ms, target
    return dict(switches=switches, returns=returns, alternating=longest)


def trips(events):
    """Count uninterrupted runs of accepted orders with at most 15 s between them."""
    start = last = target = first = removed = None
    cause = ""
    count = repeats = requests = food = deliveries = 0
    orders = []
    longest = dict(orders=0, resource=None, begin_ms=None, last_ms=None, span_ms=0)
    for ms, kind, value in events:
        if removed is not None:
            raise ValueError(f"event after boat removal at {removed}")
        if first is None:
            first = ms
        if kind == "gather":
            requests += 1
            orders.append((ms, value))
            if value == target and last is not None and 0 <= ms - last <= 15_000:
                repeats += 1
                count += 1
            else:
                start, target, count = ms, value, 1
            last = ms
            if count > longest["orders"]:
                longest = dict(orders=count, resource=target, begin_ms=start, last_ms=ms, span_ms=ms-start)
        else:
            last = None
            if kind == "deposit":
                food += value
                deliveries += 1
            if kind == "death":
                removed, cause = ms, value
    return dict(first_event_ms=first, removed_ms=removed, cause=cause, food=food, deliveries=deliveries,
                gather_orders=requests, repeats=repeats, **longest, **changes(orders))


def read(folder, stop=None):
    report = copper.read_result(folder)
    seed, end = report["setup"]["seed"], report["game_ms"]
    if stop is not None:
        if not 0 < stop <= end:
            raise ValueError(f"invalid cutoff {stop} on {seed}")
        end = stop
    log = folder / "game.log"
    rows = [dict(seed=seed, seat=seat, boat=boat, **trips(history))
            for seat, boat, history in boats(game_log.path_lines(log), end)]
    for seat in (1, 2):
        expected = fisheries.summary(game_log.path_lines(log), seat, end)
        if sum(row["food"] for row in rows if row["seat"] == seat) != expected["fishing_food"]:
            raise ValueError(f"fishing deposits do not match on {seed} p{seat}")
    yield from rows


def totals(rows):
    return dict(boats=len(rows), food=sum(r["food"] for r in rows),
                gather_orders=sum(r["gather_orders"] for r in rows), repeats=sum(r["repeats"] for r in rows),
                switches=sum(r["switches"] for r in rows), returns=sum(r["returns"] for r in rows),
                alternating=max((r["alternating"] for r in rows), default=0),
                ten=sum(r["orders"] >= 10 for r in rows), thirty=sum(r["orders"] >= 30 for r in rows),
                hundred=sum(r["orders"] >= 100 for r in rows), peak=max((r["orders"] for r in rows), default=0))


def comparison(scores, before, after):
    """Count orders through the last common sample of each pair, for the tested side only."""
    seen = set()
    for r in scores:
        seed, seat, end = int(r["seed"]), int(r["seat"]), int(r["last_sample_ms"])
        policy = r["policy"]
        if seat not in (1, 2) or policy not in ("control", after.name):
            raise ValueError(f"unexpected side or policy on {seed}")
        key = seed, seat, end, policy
        if key in seen:
            raise ValueError(f"duplicate score on {seed}")
        seen.add(key)
        folder = (before if policy == "control" else after) / str(seed)
        history = list(read(folder, end))
        data = totals([a for a in history if a["seat"] == seat])
        if any(a["seed"] != seed for a in history) or data["food"] != int(r["fishing_food"]):
            raise ValueError(f"score and deposits disagree on {seed} p{seat}")
        yield dict(seed=seed, seat=seat, through_ms=end, policy=policy, **data)
    for seed, seat, end, _ in seen:
        if any((seed, seat, end, label) not in seen for label in ("control", after.name)):
            raise ValueError(f"unmatched game on {seed} p{seat}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", nargs="+", type=Path)
    parser.add_argument("--scores", type=Path, help="pair summary from granary_pairs.py, followed by two policy folders")
    args = parser.parse_args()
    if args.scores:
        if len(args.folder) != 2:
            parser.error("expected control and trial folders with --scores")
        with args.scores.open(newline="") as stream:
            rows = list(comparison(csv.DictReader(stream), *args.folder))
    else:
        rows = [r for folder in args.folder for r in read(folder)]
    if not rows or (not args.scores and len({(r["seed"], r["seat"], r["boat"]) for r in rows}) != len(rows)):
        parser.error("no boats or repeated boat IDs on a map")
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
