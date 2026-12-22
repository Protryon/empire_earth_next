"""Follow trained Classic citizens from creation to first delivery, death or a common cutoff."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import worker_orders


def distance(a, b):
    x, y = map(int, a.split(","))
    u, v = map(int, b.split(","))
    return (x - u) ** 2 + (y - v) ** 2


def delivered_by(lines, seat, through_ms):
    """Carry the worker history into a replay without crediting the old income again."""
    delivered = set()
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if event and int(event[2]) == seat and event[4] == "deposit" and int(event[1]) <= through_ms:
            fields = game_log.kv(event[5])
            if int(fields["amount"]) > 0:
                delivered.add(int(fields["unit"]))
    return delivered


def before_delivery(lines, score, *, prior=()):
    """Count on-map losses without an earlier load, including any before the save."""
    seat, until = int(score["seat"]), int(score["last_sample_ms"])
    loaded, lost = set(prior), set()
    credited = off_map = combat = no_load = no_load_combat = 0
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > until:
            continue
        verb, body = event[4], event[5]
        if verb == "deposit":
            d = game_log.kv(body)
            unit = int(d["unit"])
            if unit in lost:
                raise ValueError(f"deposit after death of citizen {unit}")
            if int(d["amount"]) > 0:
                loaded.add(unit)
            credited += int(d["amount"])
        elif verb == "next.death" and body.startswith("unit=citizen "):
            unit = int(game_log.kv(body)["id"])
            if unit in lost:
                raise ValueError(f"duplicate death of citizen {unit}")
            lost.add(unit)
            if game_log.off_map_citizen(body):
                off_map += 1
                continue
            killed = f" killer={3 - seat}:" in body
            combat += killed
            if unit not in loaded:
                no_load += 1
                no_load_combat += killed
    totals = dict(lost_land=len(lost), land_off_map=off_map, land_combat_deaths=combat, deposited=credited)
    for key, value in totals.items():
        if int(score[key]) != value:
            raise ValueError(f"{key} differs from the paired score at {until}")
    return dict(**totals, without_delivery=no_load, combat_without_delivery=no_load_combat)


def paths(lines, seat, start, end):
    """Read all receipts, including group orders before the script observes creation."""
    born, free, paid, deaths = {}, set(), {}, {}

    def scan():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event or int(event[1]) > end:
                continue
            yield line
            if int(event[2]) != seat:
                continue
            ms, verb = int(event[1]), event[4]
            body = event[5].partition(" | ")[0]
            if verb == "next.print" and body.startswith(("classic_lua arrival.entry ", "classic_lua arrival.gone ")):
                fields = game_log.kv(body)
                key = int(fields["id"])
                if fields["source"] == "free":
                    free.add(key)
                    continue
                if fields["source"] != "created" or key in born or not start <= int(fields["t"]) <= ms:
                    raise ValueError(f"invalid creation event for {key} at {ms}")
                born[key] = fields
            elif verb == "deposit":
                d = game_log.kv(body)
                if int(d["amount"]) > 0:
                    paid.setdefault(int(d["unit"]), ms)
            elif verb == "next.death" and body.startswith("unit=citizen "):
                d = game_log.kv(body)
                deaths[int(d["id"])] = ms, game_log.off_map_citizen(body + " "), f'{d["x"]},{d["y"]}'

    # order_summary consumes scan before looking up the IDs collected in born.
    audit = worker_orders.order_summary(scan(), seat, history_for=born, include_interruptions=True)
    if any(r["unidentified"] for r in audit["interruptions"].values()):
        raise ValueError("worker recall without a roster")
    if not born:
        raise ValueError("no citizen creation records")
    for worker, b in born.items():
        t = int(b["t"])
        when, off_map, at = deaths.get(worker, (end + 1, False, None))
        first = paid.get(worker, end + 1)
        if min(first, when) < t or (when < first <= end):
            raise ValueError(f"invalid delivery or death time for {worker}")
        if first <= end:
            outcome = "delivered"
        elif when <= end:
            outcome = "off_map" if off_map else "lost"
        else:
            outcome = "pending"
        stop = min(first, when)
        h = audit["histories"][worker]
        orders = [o for o in h["orders"] if t <= o["ms"] < stop]
        hit = next((ms for ms in h["hits"] if t <= ms <= min(when, end) and ms < first), None)
        gather = next((o["ms"] for o in orders if o["action"] == "gather"), None)
        retreats = [o for o in orders if o.get("withdrawal")]
        exposed = "near" in b and int(b["near"]) <= 64
        origin = b.get("at")
        before = [o for o in orders if hit is None or o["ms"] < hit]
        yield dict(worker=worker, born_ms=t, at=origin, free=worker in free, outcome=outcome, orders=orders,
                   town=b.get("home"), stop_ms=stop, hit_ms=hit,
                   first_repair=bool(orders and orders[0]["action"] == "repair"),
                   first_gather=bool(orders and orders[0]["action"] == "gather"),
                   last_repair=bool(before and before[-1]["action"] == "repair"),
                   last_retreat=bool(before and before[-1].get("withdrawal")),
                   exposed=exposed, close=int(b.get("close", 0)) > 0, unguarded=exposed and b["soldiers"] == "0",
                   recent=b.get("recent") == "1", home=bool(origin and distance(origin, b["home"]) <= 144),
                   first_ms=first-t if first <= end else None, full_minute=t+60_000 <= end,
                   minute_death=not off_map and when <= min(t+60_000, end),
                   near_death=outcome == "lost" and bool(origin and distance(origin, at) <= 25),
                   hit_5s=hit is not None and hit-t <= 5000, hit_20s=hit is not None and hit-t <= 20_000,
                   hit_before_order=hit is not None and (not orders or hit < orders[0]["ms"]),
                   no_order=not orders, no_gather=gather is None, withdrawals=len(retreats),
                   withdrew_first=bool(orders and orders[0].get("withdrawal")),
                   quick_recall=gather is not None and any(gather <= o["ms"] <= gather+10_000 for o in retreats))


def summarize(group):
    """Minute rates require the full follow-up even for known casualties."""
    delays = [r["first_ms"] for r in group if r["first_ms"] is not None]
    counts = {k: sum(r[k] for r in group)
              for k in ("free", "exposed", "close", "unguarded", "recent", "home", "full_minute", "near_death",
                        "hit_5s", "hit_20s", "hit_before_order", "no_order", "no_gather", "withdrew_first", "quick_recall",
                        "first_repair", "first_gather", "last_repair", "last_retreat")}
    return dict(created=len(group), missing_location=sum(not r["at"] for r in group),
                delivered=len(delays), lost=sum(r["outcome"] == "lost" for r in group),
                off_map=sum(r["outcome"] == "off_map" for r in group),
                pending=sum(r["outcome"] == "pending" for r in group),
                median_first_ms=statistics.median(delays) if delays else None,
                minute_deaths=sum(r["full_minute"] and r["minute_death"] for r in group),
                withdrawn=sum(r["withdrawals"] > 0 for r in group),
                three_withdrawals=sum(r["withdrawals"] >= 3 for r in group), **counts)


def rows(watch, change=None, *, label=None, by="outcome"):
    for case, folder in arrivals.matched(watch, change, observer="handwatch", label=label):
        groups = defaultdict(list)
        for r in paths(game_log.path_lines(folder / "game.log"), case["seat"], case["start_ms"], case["end_ms"]):
            groups["all"].append(r)
            groups[r[by] or "unknown"].append(r)
        for name, group in groups.items():
            yield case | dict(group=name) | summarize(group)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--watch", action="append", type=Path, default=[])
    parser.add_argument("--pair", action="append", nargs=3, metavar=("LABEL", "WATCH", "CHANGE"), default=[])
    parser.add_argument("--by", choices=("outcome", "at"), default="outcome")
    args = parser.parse_args()
    data = []
    seen = set()
    cases = [(None, p, None) for p in args.watch]
    cases.extend((label, Path(w), Path(c)) for label, w, c in args.pair)
    for label, watch, change in cases:
        for row in rows(watch, change, label=label, by=args.by):
            key = row["seed"], row["seat"], label or "", row["policy"], row["group"]
            if key in seen:
                parser.error("duplicate comparison")
            seen.add(key)
            data.append(dict(trial=label or "", **row))
    if not data:
        parser.error("supply an observation or a pair")
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
