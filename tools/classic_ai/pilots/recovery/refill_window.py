"""Match the first withheld standing order to the same pending age in the original game."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_standing as standing
import copper_alarms
import exchange
import income_windows
import joined_fights
import priority
import stone_profile
import town_traffic


# Field floor and maximum forecast in seconds for each decision.
RULES = {"wait": (24, 300), "rider": (6, 600), "support": (6, 600)}


def delays(lines, seat, end, marker="wait"):
    floor, horizon = RULES[marker]
    for line in lines:
        if f" p{seat} next next.print classic_lua refill.{marker} " not in line:
            continue
        event = standing.pressure.EVENT.match(line)
        if not event:
            raise ValueError("malformed refill marker")
        t = int(event[1])
        if t > end:
            continue
        fields = standing.pressure.game_log.kv(event[5].partition(" |")[0])
        if (not 0 <= int(fields["eta"]) <= horizon or int(fields["field"]) < max(floor, int(fields["army"]))
                or marker == "rider" and not fields["name"].startswith("cav")
                or marker == "support" and not fields["name"].startswith(("cav", "gun"))):
            raise ValueError("interrupted an ineligible replacement")
        yield dict(at=t, name=fields["name"], age=int(fields["age"]), eta=int(fields["eta"]))


def window(orders, holds, original, trial):
    """Anchor on the actual changed purchase. Quoting three classes can produce three markers."""
    first = standing.first_different(original, trial)
    if first is None:
        return
    # A quote can precede the idle-producer check. The original game
    # may have bought the second or third class considered on this tick.
    bought = {r["name"] for r in original if r["ms"] == first}
    changed = [r for r in holds if r["at"] == first and r["name"] in bought]
    if len(changed) != 1:
        raise ValueError("first changed purchase needs a unique matching hold")
    h = changed[0]
    target = h["age"] + 1
    matched = []
    for row in orders:
        pending = [(order, paid) for (epoch, order), paid in row.items()
                   if epoch == target and order <= first and (paid is None or paid >= first)]
        if not pending:
            raise ValueError("no age pending at the hold")
        matched.append(max(pending))
    if matched[0][0] != matched[1][0]:
        raise ValueError("order date changed before intervention")
    return h, matched


def read(folder, seat, end, names, marker):
    def lines():
        return standing.pressure.game_log.path_lines(folder / "game.log")
    hires = [r for r in standing.purchases(lines(), seat, names) if r["ms"] <= end]
    epochs = {(r["epoch"], r["order_ms"]): r["paid_ms"] for r in income_windows.observations(lines(), seat)
              if r["order_ms"] <= end}
    return hires, epochs, list(delays(lines(), seat, end, marker))


def effects(folder, seat, at, stop, bookings, prices):
    # The first ten minutes of actual purchases and losses are distinct
    # from the nominal deadline and from the end of the game.
    columns = "civilians enemy_civilians exchange delivered_no_wood enemy_no_wood empty overrun net_no_wood"
    result = dict.fromkeys(columns.split() + ["replacement_gold", "replacement_iron"])
    if at is not None and stop - at == 600_000:
        lines = standing.pressure.game_log.path_lines(folder / "game.log")
        values = copper_alarms.window(lines, seat, at, stop, prices["all"])
        result.update({k: values[k] for k in columns.split()})
        for metal in ("gold", "iron"):
            result["replacement_" + metal] = sum(prices[metal][name] for name in bookings)
    return result


def analyze(root, pair, names, marker="wait", prices=None):
    a, b = pair
    seat, end = int(a["seat"]), int(a["sample_ms"])
    directories = [root / row["seed"] / f"{seat}-{row['policy']}" for row in pair]
    hires, epochs, holds = zip(*(read(d, seat, end, names, marker) for d in directories))
    if holds[0]:
        raise ValueError("use a control without the new hold")
    changed = window(epochs, holds[1], *hires)
    first, matched = changed or ({}, [(None, None)] * 2)
    if prices is not None or not changed:
        ticks = [(d / "ticks").read_bytes().splitlines() for d in directories]
        joined_fights.verify_ticks(*ticks, first.get("at"))
    for row, paid, skipped, (ordered, payment), folder in zip(pair, hires, holds, matched, directories, strict=True):
        at = first.get("at")
        stop = min(end, (at or end) + 600000)
        bookings = [r["name"] for r in paid if at and at <= r["ms"] < stop]
        immediate = [r["name"] for r in paid if r["ms"] == at]
        extra = effects(folder, seat, at, stop, bookings, prices) if prices is not None else {}
        yield dict(control=a["policy"], trial=b["policy"], seed=row["seed"], seat=seat, policy=row["policy"],
                   sample_ms=end, first_ms=at, from_epoch=first.get("age"), eta_seconds=first.get("eta"),
                   ordered_ms=ordered, paid_ms=payment if payment is not None and payment <= end else None,
                   instead=" ".join(immediate), reviews=len({r["at"] for r in skipped}), quotes=len(skipped),
                   through_ms=stop if at else None, replacements=len(bookings), phalanxes=bookings.count("inf04_phalanx"),
                   **{k: row[k] for k in stone_profile.SCORE_KEYS}, **extra)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("panels", nargs="+", type=Path)
    parser.add_argument("--marker", choices=RULES, default="wait")
    parser.add_argument("--effects", action="store_true",
                        help="verify ticks and measure ten minutes of defense and replacement list prices")
    args = parser.parse_args()
    prices = None
    if args.effects:
        prices = dict(all=exchange.prices(), gold=exchange.prices(components=[5]), iron=exchange.prices(components=[6]))
    names, rows, seen = priority.units(), [], set()
    for panel in args.panels:
        with panel.open() as stream:
            it = town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(it, it, strict=True):
                key = a["seed"], a["seat"], a["policy"], b["policy"]
                if a["opening_stock_wood"] != b["opening_stock_wood"] or key in seen:
                    raise ValueError(f"duplicate game or starting stock mismatch on {key}")
                seen.add(key)
                rows.extend(analyze(args.root, (a, b), names, args.marker, prices))
    with args.output.open("x", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
