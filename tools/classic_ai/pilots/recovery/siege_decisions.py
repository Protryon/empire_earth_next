"""Compare direct responses against the same besieging weapon, with a common clock."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_draws as paired
import siege_replay

respond = siege_replay.siege_members.counter_orders
audit = paired.march.cf.audit


def dispatches(orders):
    """A one-unit order can reinforce a fighter who is already on the same target."""
    data = respond.counts(orders)
    return {k: data[k] for k in ("responses", "single", "unique_single", "selected_one",
                                  "unique_selected_one", "joining")}


def clock(logs, seat, ms, trial, *, start=None):
    """Use the reference weapon at the common start, even if this trial diverged later."""
    at, old, new = audit.first_order(*(audit.orders(lines, seat) for lines in logs))
    if (at, old, new) != (ms, trial.get("original", old), trial.get("changed", new)):
        raise ValueError("changed order disagrees with the recorded comparison")
    if start is None:
        start = ms
    ref = [r for r in respond.orders(logs[0], seat) if r["ms"] == start]
    if start > ms or len(ref) != 1:
        raise ValueError("expected one accepted reference response at the start")
    if start == ms:
        if not old.startswith("attack ") or "result=ok" not in old.split():
            raise ValueError("no accepted reference attack")
        first = paired.march.cf.play.KV(old)
        if (ref[0]["target"], ref[0]["first"], ref[0]["accepted"]) != (
                int(first["a"]), int(first["first"]), int(first["n"])):
            raise ValueError("the changed command did not target the selected siege unit")
    marker = f"EE-AI {start} p{seat} next next.print {respond.TAG}"
    data, = [paired.march.cf.play.KV(line) for line in logs[0] if line.startswith(marker)]
    return ref[0]["target"], data["type"]


def compare(roots, tables, seconds=(60, 300, 900), *, align=False):
    """Align unperturbed alternatives to the first change by any policy on that map."""
    if not seconds or min(seconds) <= 0:
        raise ValueError("need positive observation periods")
    cases = {}
    for rows in tables:
        for key, pair in paired.decisions(rows):
            seed, seat, at, n = key
            if n and align:
                raise ValueError("cannot move the decision clock after inserting draws")
            group = (seed, seat) if align else key
            options = cases.setdefault(group, {})
            if pair[1]["policy"] in options:
                raise ValueError("repeated intervention")
            options[pair[1]["policy"]] = (key, pair)
    prices = paired.march.escort.exchange.prices()
    for options in cases.values():
        first = min(v[0][2] for v in options.values())
        cutoff = min(int(pair[0]["sample_ms"])+1 for _, pair in options.values())
        if first >= cutoff:
            raise ValueError("no common observation after the order")
        anchor = None
        for key, pair in sorted(options.values(), key=lambda v: v[0][2]):
            seed, seat, at, count = key
            logs = [paired.draw_lines(roots, key, item) for item in pair]
            target = clock(logs, seat, at, pair[1], start=first)
            if anchor is None:
                anchor = pair[0]["policy"], pair[0]["draws"], target
            if (pair[0]["policy"], pair[0]["draws"], target) != anchor:
                raise ValueError("inconsistent reference or target")
            uid, unit = target
            for duration in seconds:
                end = min(cutoff, first + duration*1000)
                for lines, case in zip(logs, pair, strict=True):
                    stats = siege_replay.outcome(lines, seat, first, end, uid, prices)
                    orders = [act for act in respond.orders(lines, seat) if first <= act["ms"] < end]
                    yield dict(seed=seed, seat=seat, trial=pair[1]["policy"], policy=case["policy"],
                               count=count, draws=case["draws"], order_ms=at, start_ms=first,
                               seconds=duration, observed_ms=end-first, target=uid, unit=unit,
                               **dispatches(orders),
                               exchange=stats["enemy_military"] - stats["military"], **stats)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", nargs=2, type=Path)
    parser.add_argument("tables", nargs="+", type=Path)
    parser.add_argument("--align", action="store_true", help="compare alternatives starting at the first change")
    args = parser.parse_args()
    data = []
    for p in args.tables:
        with p.open() as f:
            data.append(list(csv.DictReader(f)))
    rows = list(compare(args.roots, data, align=args.align))
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
