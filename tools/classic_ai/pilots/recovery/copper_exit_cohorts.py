"""Match workers moved to a second destination to the same workers in ordinary play."""
import argparse
from itertools import takewhile, zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as casualties

panel = casualties.panel
orders = casualties.worker_orders
log = casualties.LOG


def moves(lines, seat, end):
    signals = []
    for line in lines:
        if " next.print classic_lua militia.exits " not in line or f" p{seat} " not in line:
            continue
        t, values = int(line.split()[1]), log.kv(line)
        if t < end:
            signals.append((t, values))
    return signals


def match(evacuations, at, old, new, total, sent):
    """The trial can move a subset or redirect the entire original group."""
    if not 0 < sent <= total or total < 20 or old == new:
        raise ValueError("invalid size or goal")
    groups = {}
    for e in evacuations:
        if e["ms"] != at:
            continue
        point = e.get("x"), e.get("y")
        if (e["result"] != "ok" or not e.get("identified") or point in groups
                or len(set(e["workers"])) != e["pulled"] or len(e["workers"]) != e["pulled"]):
            raise ValueError("missing or ambiguous roster")
        groups[point] = set(e["workers"])
    goals = {new} if total == sent else {old, new}
    if (goals != groups.keys() or len(groups[new]) != sent
            or len(set.union(*groups.values())) != total):
        raise ValueError("different groups from the announced split")
    return groups[new], groups.get(old, set())


def follow(lines, seat, start, end, group, rest):
    victims = list(casualties.deaths(lines, seat, end))
    people = group | rest
    deposits = []
    for line in lines:
        if " deposit " not in line:
            continue
        event = orders.EVENT.match(line)
        if event and event[4] == "deposit" and int(event[2]) == seat and int(event[1]) >= start:
            unit = log.kv(line)
            deposits.append((int(event[1]), int(unit["unit"]), int(unit["amount"])))
    result = {}
    for minutes in (2, 10):
        stop = min(end, start+minutes*60_000)
        losses = [int(d[1]) for d in victims if start <= d[0] < stop]
        result.update({f"window_{minutes}": stop-start,
                       f"sent_dead_{minutes}": sum(i in group for i in losses),
                       f"others_dead_{minutes}": sum(i in rest for i in losses),
                       f"all_dead_{minutes}": len(losses),
                       f"sent_paid_{minutes}": sum(n for t, i, n in deposits if t < stop and i in group),
                       f"group_paid_{minutes}": sum(n for t, i, n in deposits if t < stop and i in people)})
    return result


def checked(lines, seat):
    return orders.order_summary(lines, seat, include_evacuations=True)["evacuations"]


def check_prefix(root, a, b, stop):
    def events(row):
        source = panel.audit.extension_rows.events(panel.folder_for(root, row))
        return takewhile(lambda e: int(e.split()[1]) < stop, source)
    count = 0
    for left, right in zip_longest(events(a), events(b)):
        if left != right:
            raise ValueError(f"different event before the first changed withdrawal at {stop}")
        count += 1
    if not count:
        raise ValueError("missing event prefix")
    return count


def common_end(a, b, pair_end):
    if a["sample_ms"] != b["sample_ms"] or any(a[k] != b[k] for k in ("draws", "roll_ms")):
        raise ValueError("different clock or draws")
    end = int(b["sample_ms"])
    if not pair_end:
        return end
    stop = min(int(a["end_ms"]), int(b["end_ms"]))
    if stop < end:
        raise ValueError("sample after game ended")
    return stop


def first(root, a, b, *, pair_end=False):
    seat, end = int(b["seat"]), common_end(a, b, pair_end)
    def load(r):
        return list(log.path_lines(panel.folder_for(root, r)/"game.log"))
    trial = load(b)
    changes = moves(trial, seat, end)
    start = int(b["order_ms"] or 0)
    if not changes:
        if 0 < start < end:
            raise ValueError("unexpected intervention")
        return
    t, event = changes[0]
    if (t != start or not b["original"].startswith("move ") or not b["changed"].startswith("move ")
            or any(b[k] and int(b[k]) < t for k in ("tick_ms", "opponent_ms"))):
        raise ValueError("change before withdrawal")
    new, old = (tuple(map(int, event[k].split(","))) for k in ("to", "from"))
    total, sent = int(event["total"]), int(event["sent"])
    base = load(a)
    group, rest = match(checked(trial, seat), t, old, new, total, sent)
    original, _ = match(checked(base, seat), t, new, old, total, total)
    if original != group | rest:
        raise ValueError("workers changed")
    prefix = check_prefix(root, a, b, t)
    identity = {k: b[k] for k in ("seed", "seat", "offset", "sample_ms")}
    if pair_end:
        identity["pair_end_ms"] = end
    for r, lines in ((a, base), (b, trial)):
        yield dict(identity, trial=b["policy"], policy=r["policy"], ms=t, prefix_events=prefix, orders=len(changes),
                   from_x=old[0], from_y=old[1], to_x=new[0], to_y=new[1], total=total, sent=sent,
                   **follow(lines, seat, t, end, group, rest))


def report(root, games, baseline="mining", *, pair_end=False):
    def key(r):
        return r["seed"], r["seat"], r["offset"]
    base = {key(r): r for r in games if r["policy"] == baseline}
    for r in games:
        if r["policy"] != baseline:
            yield from first(root, base[key(r)], r, pair_end=pair_end)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--base", default="mining")
    parser.add_argument("--pair-end", action="store_true",
                        help="Also follow each roster to the earlier finish in its own pair")
    args = parser.parse_args()
    games = list(panel.stats.read([args.out/"games.csv"]))
    panel.write(args.out/"groups.csv", list(report(args.root, games, args.base)),
                ["seed", "seat", "offset", "sample_ms", "trial", "policy", "ms", "sent"])
    if args.pair_end:
        panel.write(args.out/"follow.csv", list(report(args.root, games, args.base, pair_end=True)),
                    ["seed", "seat", "offset", "sample_ms", "pair_end_ms", "trial", "policy", "ms", "sent"])
