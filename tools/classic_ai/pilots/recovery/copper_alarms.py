"""Compare the first ten minutes after an actual change in emergency recruiting."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_recruits as troops
import exchange
import joined_fights
import local_bank
import town_traffic

PREFIX = "next next.print classic_lua relief."


def purchases(lines, seat, classes, end):
    """Require one receipt from the same producer, tech and step for every marker."""
    receipt = None
    for line in lines:
        match = local_bank.TRACE.match(line)
        if not match or int(match[2]) != seat:
            continue
        ms, message = int(match[1]), match[3]
        if ms > end:
            break
        if message.startswith("next next.cmd "):
            receipt = None
            order = troops.orders.TRAIN.match(message)
            balance = troops.orders.STOCK.search(message)
            if order and balance and (order[1], order[3], order[4]) == ("1", "1", "ok"):
                producer = int(local_bank.duel.game_log.kv(message)["first"])
                receipt = ms, int(order[2]), producer, balance.groups()
        if not message.startswith((PREFIX+"train ", PREFIX+"alternate ")):
            continue
        fields = local_bank.duel.game_log.kv(message)
        balance = troops.orders.STOCK.search(message)
        if (not receipt or receipt[0] != ms or not balance or balance.groups() != receipt[3]
                or classes[receipt[1]] != fields["class"] or int(fields.get("tech", receipt[1])) != receipt[1]):
            raise ValueError("emergency order does not match the accepted purchase")
        yield ms, fields["class"], receipt[2]
        receipt = None


def changed(left, right):
    for a, b in zip_longest(left, right):
        if a != b:
            return min(r[0] for r in (a, b) if r)
    return None

def window(lines, seat, start, stop, prices):
    """Report both sides' costs. Drop all wood in the short window."""
    own, foe = Counter(), Counter()
    for line in lines:
        event = local_bank.TRACE.match(line)
        if not event or not start <= int(event[1]) < stop:
            continue
        player, body = int(event[2]), event[3]
        side = own if player == seat else foe
        if hit := exchange.DEATH.match(body):
            exchange.charge(side, hit[1], prices)
            if (hit[1] == "citizen" and not local_bank.duel.game_log.off_map_citizen(body)
                    and f" killer={3-player}:" in body):
                side["civilians"] += 1
        elif body.startswith("- deposit "):
            move = troops.orders.DEPOSIT.match(body)
            if not move:
                raise ValueError("unrecognized delivery")
            kind, amount = map(int, move.groups())
            side[kind] += amount
            if kind != 3:
                side["nonwood"] += amount
        elif player == seat and body.startswith("next next.view "):
            d = local_bank.duel.game_log.kv(body)
            count, strength = map(int, d["army"].split("/"))
            own["samples"] += 1
            own["empty"] += count == 0
            own["overrun"] += int(d["threat"]) > strength
    military = foe["military"] - own["military"]
    return dict(samples=own["samples"], empty=own["empty"], overrun=own["overrun"],
                civilians=own["civilians"], enemy_civilians=foe["civilians"],
                lost=own["military"], killed=foe["military"], exchange=military,
                gold=own[5], iron=own[6], wood=own[3], delivered_no_wood=own["nonwood"],
                enemy_no_wood=foe["nonwood"], net_no_wood=own["nonwood"] - foe["nonwood"] + military)


def measure(root, a, b, prices, classes):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / a["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [(p / "game.log").read_text().splitlines() for p in paths]
    orders = [list(purchases(log, seat, classes, end)) for log in logs]
    at = changed(*orders)
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    joined_fights.verify_ticks(*ticks, at)
    for row, lines, paid in zip((a, b), logs, orders, strict=True):
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, total_paid=len(paid), at_ms=at)
        if at is not None:
            for seconds in (300, 600):
                stop = at + seconds * 1000
                if stop > end:
                    continue
                d = window(lines, seat, at, stop, prices)
                d["paid"] = sum(at <= ms < stop for ms, _, _ in paid)
                result.update({f"{k}_{seconds}": value for k, value in d.items()})
        yield result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("panels", type=Path, nargs="+")
    args = p.parse_args()
    classes = troops.catalog(exchange.TREE)
    prices = exchange.prices()
    rows, seen = [], set()
    for path in args.panels:
        with path.open() as stream:
            it = town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(it, it, strict=True):
                key = a["seed"], a["seat"], a["policy"], b["policy"]
                if key in seen:
                    raise ValueError("duplicate comparison")
                seen.add(key)
                rows.extend(measure(args.root, a, b, prices, classes))
    with args.output.open("x", newline="") as stream:
        fields = dict.fromkeys(k for row in rows for k in row)
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
