"""Reconcile recorded purchases by purpose with each side of a paired snapshot."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matched_spending as ledger
import town_traffic
import copper_recruits
import exchange
import local_bank


def composition(lines, seat, end, classes, prices):
    """Orders and deaths by class. Upgrades can change the class between them."""
    orders, deaths = Counter(), Counter()
    charged = Counter()
    for line in lines:
        if " next next.cmd train " not in line and ".death unit=" not in line:
            continue
        event = local_bank.TRACE.match(line)
        if not event or int(event[2]) != seat:
            continue
        if int(event[1]) > end:
            break
        if loss := exchange.DEATH.match(event[3]):
            if loss[1] != "pathpoint":
                deaths[loss[1]] += 1
                exchange.charge(charged, loss[1], prices)
        elif order := copper_recruits.orders.TRAIN.match(event[3]):
            if order[4] == "ok":
                name = classes[int(order[2])]
                orders[name] += copper_recruits.orders.training_receipt.accepted(order[1], order[3])
        elif event[3].startswith("next next.cmd train "):
            raise ValueError("malformed training command")
    return orders, deaths, charged["military"]


def classes_for(root, row, classes, prices):
    seat, seed, label = row["seat"], row["seed"], row["policy"]
    path = root / seed / f"{seat}-{label}" / "game.log"
    orders, lost, military = composition(ledger.game_log.path_lines(path), int(seat),
                                         int(row["sample_ms"]), classes, prices)
    if military != int(row["military_cost"]):
        raise ValueError(f"charged losses disagree on {seed} {label}")
    details = {k: row[k] for k in ("seed", "seat", "control", "trial", "policy", "sample_ms")}
    for unit in sorted(set(orders) | set(lost)):
        yield dict(**details, unit=unit, ordered=orders[unit], died=lost[unit])


def compare(root, a, b):
    rows = []
    clocks = []
    for score in a, b:
        seed, seat = score["seed"], score["seat"]
        label = score["policy"]
        path = root / seed / f"{seat}-{label}" / "game.log"
        clock, paid = ledger.spending(ledger.game_log.path_lines(path), int(seat),
                                      int(score["sample_ms"]), breakdown=True)
        if int(score["paid_through_ms"]) != clock[-1]:
            raise ValueError(f"wrong payment cutoff on {seed} {label}")
        for key in ledger.RESOURCES:
            if paid[key] != int(score["paid_" + key]):
                raise ValueError(f"payment mismatch on {seed} {label} {key}")
        clocks.append(clock)
        results = {k: score[k] for k in (
            "seed", "seat", "policy", "sample_ms", "result", "workers", "army",
            "lost_army", "military_cost", "land_combat_deaths", "military_exchange", "relative_exchange_less_stored_wood",
            "net_less_stored_wood", "net_without_wood",
        )}
        rows.append(dict(control=a["policy"], trial=b["policy"], **results, **paid))
    if clocks[0] != clocks[1]:
        raise ValueError("mismatched purchase sample times")
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("panels", type=Path, nargs="+")
    p.add_argument("--units", type=Path, help="also report accepted training and deaths by unit class")
    args = p.parse_args()
    rows = []
    seen = set()
    for path in args.panels:
        with path.open() as stream:
            it = town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(it, it, strict=True):
                key = a["seed"], a["seat"], a["policy"], b["policy"], a["sample_ms"]
                if key in seen:
                    raise ValueError("duplicate comparison")
                seen.add(key)
                rows.extend(compare(args.root, a, b))
    if not rows:
        raise ValueError("no pairs supplied")
    if args.units:
        classes = copper_recruits.catalog(exchange.TREE)
        prices = exchange.prices()
        by_class = [unit for row in rows for unit in classes_for(args.root, row, classes, prices)]
        if not by_class:
            raise ValueError("no orders or deaths in panel")
        with args.units.open("x", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(by_class[0]), lineterminator="\n")
            writer.writeheader()
            writer.writerows(by_class)
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
