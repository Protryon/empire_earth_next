"""Follow workers after the first militia withdrawal following two quiet minutes."""
import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
from itertools import pairwise
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_escape_losses as losses

orders = losses.victims.worker_orders
food = losses.food
panel = losses.victims.panel
WINDOW = 120_000
FIRST = orders.REPEAT_MS
FOLLOW = 300_000
KEY = ("seed", "seat", "offset", "sample_ms", "policy")
CUTS = ("size", "soldiers", "recent_hit", "rich", "early")
COUNTS = ("workers", "hit", "killed", "paid", "credit", "paid_late", "credit_late", "hit_late")


JOBS = {"gather", "repair", "build", "wall"}
ACTIVITY = ("active_before", "job", "work_60s", "gather", "work_site", "attack", "again",
            "unpaid_gather", "withdrawn_again", "gather_again", "no_new_job", "no_order")


def activity(commands, drops, at, loss):
    """Compare receipts to job assignments and to additional withdrawals for this worker."""
    stop = at+WINDOW
    actions = [o for o in commands if at < o["ms"] <= stop]
    jobs = [o for o in actions if o.get("action") in JOBS]
    payments = [t for t, n in drops if at < t <= stop and n > 0]
    gather = [o for o in jobs if o["action"] == "gather"]
    moves = [o for o in actions if o.get("withdrawal")]
    unpaid = not payments and (loss is None or loss > stop)
    return dict(active_before=any(at-WINDOW < ms <= at and n > 0 for ms, n in drops),
                job=bool(jobs), work_60s=bool(jobs and jobs[0]["ms"] <= at+60_000),
                gather=bool(gather), work_site=any(o["action"] != "gather" for o in jobs),
                attack=any(o.get("action") == "attack" for o in actions), again=bool(moves),
                unpaid_gather=unpaid and bool(gather), withdrawn_again=unpaid and bool(moves),
                gather_again=unpaid and bool(gather and moves and moves[-1]["ms"] >= gather[0]["ms"]),
                no_new_job=unpaid and not jobs, no_order=unpaid and not actions)


def recovery(commands, drops, at, loss):
    """Count jobs, interruptions and receipts during five full minutes from the same move."""
    stop = at+FOLLOW
    actions = [o for o in commands if at < o["ms"] <= stop]
    deliveries = [t for t, n in drops if at < t <= stop and n > 0]
    assigned = next((o["ms"] for o in actions if o["action"] == "gather"), None)
    first = min(deliveries, default=stop+1)
    following = [o for o in actions if assigned is not None and assigned < o["ms"] < first]
    kind = next((o.get("withdrawal", o["action"]) for o in following), None)
    resumed = assigned is not None and assigned < first and assigned <= at + WINDOW
    paid = first <= stop
    killed = loss is not None and at <= loss <= stop
    return dict(workers=1, prior=any(at-WINDOW < t <= at and n > 0 for t, n in drops),
                by2=first <= at+WINDOW, by3=first <= at+180_000, by4=first <= at+240_000, by5=paid,
                deaths=killed, unpaid_loss=killed and loss <= first, reassigned=assigned is not None,
                gathered=resumed, held=resumed and not following, paid_held=resumed and paid and not following,
                paid_within=resumed and paid and first <= assigned+WINDOW,
                stopped=resumed and kind=="stop", stopped_paid=resumed and kind=="stop" and paid,
                move=resumed and kind in ("militia","enemy_tower","danger_zone"),
                move_paid=resumed and kind in ("militia","enemy_tower","danger_zone") and paid,
                diverted=resumed and bool(following) and kind not in ("militia","enemy_tower","danger_zone","stop"),
                stopped_twice=resumed and sum(o["action"]=="stop" for o in following) >= 2,
                lost_held=resumed and not following and not paid and killed,
                started_late=assigned is not None and assigned > at+WINDOW,
                inactive=not paid and not killed and assigned is None)


def track(history, drops, loss, begin, end, starts):
    """Each worker has non-overlapping windows. Start after any kind of withdrawal has been quiet."""
    moves = [o for o in history["orders"] if o.get("withdrawal")]
    if any(a["ms"] > b["ms"] for a, b in pairwise(moves)):
        raise ValueError("unordered withdrawal history")
    for i, order in enumerate(moves):
        at = order["ms"]
        if order["withdrawal"] != "militia" or not begin <= at <= end:
            continue
        starts["selections"] += 1
        if i and at-moves[i-1]["ms"] <= WINDOW:
            starts["recent"] += 1
            continue
        first, stop = at+FIRST, at+WINDOW
        if stop > end:
            starts["truncated"] += 1
            continue
        starts["included"] += 1
        if loss is not None and loss < at:
            raise ValueError("command after death")
        killed = loss is not None and loss <= stop
        if killed and loss <= first:
            early = "killed"
        elif i+1 < len(moves) and moves[i+1]["ms"] <= first:
            early = "same" if losses.tile(order) == losses.tile(moves[i+1]) else "redirect"
        else:
            early = "none"
        hits = history["hits"]
        received = [(ms, n) for ms, n in drops if at < ms <= stop]
        if killed and any(ms > loss for ms, _ in received):
            raise ValueError("delivery after death")
        credit = sum(n for ms, n in received)
        later = sum(n for ms, n in received if ms > first)
        recent = int(any(at-FIRST <= ms <= at for ms in hits))
        values = Counter(workers=1, hit=any(at < ms <= stop for ms in hits), killed=killed, paid=credit > 0,
                         credit=credit, paid_late=later > 0, credit_late=later,
                         hit_late=any(first < ms <= stop for ms in hits))
        values.update(activity(history["orders"], drops, at, loss))
        yield order, recent, early, values


def analyze(lines, seat, begin, end):
    price = food.purchases.citizen_price(lines, seat, end)
    samples, _ = food.ledger(lines, seat, end)
    food.supply(samples, price)
    times = [s["ms"] for s in samples]
    members, deposits = set(), defaultdict(list)

    def scan():
        for line in lines:
            event = orders.EVENT.match(line)
            if event and int(event[2]) == seat:
                verb, body = event.group(4, 5)
                if verb == "next.members" and body.startswith("move "):
                    members.update(map(int, food.LOG.kv(body)["units"].split(",")))
                elif verb == "next.cmd" and body.startswith("move "):
                    item = food.LOG.kv(body)
                    if item.get("result") == "ok":
                        members.add(int(item["first"]))
                elif verb == "deposit":
                    item = food.LOG.kv(body)
                    if int(item["amount"]) > 0:
                        deposits[int(item["unit"])].append((int(event[1]), int(item["amount"])))
            yield line

    data = orders.order_summary(scan(), seat, history_for=members, include_evacuations=True)
    evacs = data["evacuations"]
    expected = Counter()
    for index, group in enumerate(evacs):
        if group["result"] == "ok" and begin <= group["ms"] <= end:
            if not group.get("identified"):
                raise ValueError("missing withdrawal roster")
            expected[index] = group["pulled"]
    dead = {}
    for ms, uid, *_ in losses.victims.deaths(lines, seat, end):
        if int(uid) in dead:
            raise ValueError("duplicate worker death")
        dead[int(uid)] = ms
    groups = defaultdict(Counter)
    longer = defaultdict(Counter)
    counts = Counter(groups=len(expected), selections=0, recent=0, truncated=0, included=0)
    seen = Counter()
    for uid, history in data["histories"].items():
        seen.update(r["evacuation"] for r in history["orders"]
                    if r.get("withdrawal") == "militia" and begin <= r["ms"] <= end)
        for o, recent, early, values in track(history, deposits[uid], dead.get(uid), begin, end, counts):
            group = evacs[o["evacuation"]]
            j = bisect_left(times, o["ms"])-1
            if j < 0 or o["ms"]-times[j] > 31_000:
                raise ValueError("missing prior sample")
            size = "1-7" if o["n"] < 8 else "8-19" if o["n"] < 20 else "20+"
            rich = int(samples[j]["rich"])
            groups[size, int(group["soldiers"] > 0), recent, rich, early].update(values)
            if o["ms"]+FOLLOW <= end:
                longer[rich].update(recovery(history["orders"], deposits[uid], o["ms"], dead.get(uid)))
    if (seen != expected or counts["selections"] != sum(expected.values())
            or counts["selections"] != counts["recent"]+counts["truncated"]+counts["included"]):
        raise ValueError("unreconciled worker selection")
    return counts, groups, longer


def compare(bank, table, other=None, policies=()):
    starts, results, follow, seen = [], [], [], set()
    for row in panel.stats.read([table]):
        if policies and row["policy"] not in policies:
            continue
        key = {k: row[k] for k in KEY}
        identity = tuple(row[k] for k in KEY if k != "sample_ms")
        if identity in seen:
            raise ValueError("duplicate game")
        seen.add(identity)
        counts = Counter(groups=0, selections=0, recent=0, truncated=0, included=0)
        if row["roll_ms"] and int(row["roll_ms"]) <= int(row["sample_ms"]):
            folder = panel.folder_for(bank, row, other)
            counts, groups, longer = analyze(list(food.LOG.path_lines(folder/"game.log")), int(row["seat"]),
                                     int(row["roll_ms"]), int(row["sample_ms"]))
            for cuts, group in sorted(groups.items()):
                results.append(key | dict(zip(CUTS, cuts, strict=True))
                               | {k: int(group[k]) for k in (*COUNTS, *ACTIVITY)})
            for rich, group in sorted(longer.items()):
                follow.append(dict(key, rich=rich, **{k: int(v) for k, v in group.items()}))
        starts.append(dict(key, **counts))
    if policies and set(policies) != {r["policy"] for r in starts}:
        raise ValueError("requested policy missing from games")
    return starts, results, follow


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--second", type=Path)
    parser.add_argument("--policy", action="append")
    args = parser.parse_args()
    totals, groups, follow = compare(args.bank, args.out/"games.csv", args.second, args.policy)
    panel.write(args.out/"selections.csv", totals)
    panel.write(args.out/"withdrawals.csv", groups, (*KEY, *CUTS, *COUNTS, *ACTIVITY))
    panel.write(args.out/"returns.csv", follow, (*KEY, "rich", *recovery([], [], 0, None)))
