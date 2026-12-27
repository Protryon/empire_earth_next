"""Match the first withheld standing order to the same pending age in the original game."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_standing as standing
import income_windows
import priority
import stone_profile
import town_traffic


def delays(lines, seat, end):
    for line in lines:
        if f" p{seat} next next.print classic_lua refill.wait " not in line:
            continue
        event = standing.pressure.EVENT.match(line)
        if not event:
            raise ValueError("malformed refill marker")
        t = int(event[1])
        if t > end:
            continue
        fields = standing.pressure.game_log.kv(event[5].partition(" |")[0])
        if not 0 <= int(fields["eta"]) <= 300 or int(fields["field"]) < max(24, int(fields["army"])):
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


def read(folder, seat, end, names):
    def lines():
        return standing.pressure.game_log.path_lines(folder / "game.log")
    hires = [r for r in standing.purchases(lines(), seat, names) if r["ms"] <= end]
    epochs = {(r["epoch"], r["order_ms"]): r["paid_ms"] for r in income_windows.observations(lines(), seat)
              if r["order_ms"] <= end}
    return hires, epochs, list(delays(lines(), seat, end))


def analyze(root, pair, names):
    a, b = pair
    seat, end = int(a["seat"]), int(a["sample_ms"])
    directories = [root / row["seed"] / f"{seat}-{row['policy']}" for row in pair]
    hires, epochs, holds = zip(*(read(d, seat, end, names) for d in directories))
    if holds[0]:
        raise ValueError("use a control without the new hold")
    changed = window(epochs, holds[1], *hires)
    if not changed and (directories[0] / "ticks").read_bytes() != (directories[1] / "ticks").read_bytes():
        raise ValueError("unexplained difference with no intervention")
    first, matched = changed or ({}, [(None, None)] * 2)
    for row, paid, skipped, (ordered, payment) in zip(pair, hires, holds, matched, strict=True):
        at = first.get("at")
        stop = min(end, (at or end) + 600000)
        bookings = [r["name"] for r in paid if at and at <= r["ms"] < stop]
        immediate = [r["name"] for r in paid if r["ms"] == at]
        yield dict(control=a["policy"], trial=b["policy"], seed=row["seed"], seat=seat, policy=row["policy"],
                   sample_ms=end, first_ms=at, from_epoch=first.get("age"), eta_seconds=first.get("eta"),
                   ordered_ms=ordered, paid_ms=payment if payment is not None and payment <= end else None,
                   instead=" ".join(immediate), reviews=len({r["at"] for r in skipped}), quotes=len(skipped),
                   through_ms=stop if at else None, replacements=len(bookings), phalanxes=bookings.count("inf04_phalanx"),
                   **{k: row[k] for k in stone_profile.SCORE_KEYS})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("panels", nargs="+", type=Path)
    args = parser.parse_args()
    names, rows, seen = priority.units(), [], set()
    for panel in args.panels:
        with panel.open() as stream:
            it = town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(it, it, strict=True):
                key = a["seed"], a["seat"], a["policy"], b["policy"]
                if a["opening_stock_wood"] != b["opening_stock_wood"] or key in seen:
                    raise ValueError(f"duplicate game or starting stock mismatch on {key}")
                seen.add(key)
                rows.extend(analyze(args.root, (a, b), names))
    with args.output.open("x", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
