"""Measure three-minute outcomes after individual mining orders on mapped starting sites."""
import argparse
from bisect import bisect_left
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_approach as approach

game_log = approach.local_duel.game_log
WINDOW = 180_000


def activity(lines, seat, opponents, sites, end):
    """Use only solo receipts for assignments. Observe any later delivery or enemy kill."""
    orders, drops, killed, credited = (defaultdict(list) for _ in range(4))
    last = {}
    for line in lines:
        match = approach.worker_orders.EVENT.match(line)
        if not match or int(match[2]) != seat or int(match[1]) > end:
            continue
        at, source, verb, body = int(match[1]), *match.group(3, 4, 5)
        if (source, verb) == ("next", "next.cmd") and body.startswith("gather "):
            fields = game_log.kv(body)
            if fields["result"] != "ok" or int(fields["n"]) != 1:
                continue
            unit, patch = int(fields["first"]), int(fields["a"])
            last[unit] = patch
            orders[unit].append((at, patch))
        elif (source, verb) == ("-", "deposit"):
            fields = game_log.kv(body)
            unit, kind, value = int(fields["unit"]), int(fields["res"]), int(fields["amount"])
            drops[unit].append((at, kind, value))
            patch = last.get(unit)
            if patch in sites and approach.RESOURCE[sites[patch][0]] == kind and value > 0:
                credited[patch].append(at)
        elif (source, verb) == ("next", "next.death"):
            fields = game_log.kv(body)
            if (fields["unit"] in ("citizen", "female_citizen") and int(fields["x"]) >= 0
                    and fields["killer"].split(":")[0] in opponents):
                killed[int(fields["id"])].append((at, at - max(0, int(fields["hit"]))))
    return orders, drops, killed, credited


def risk(times, start):
    """Use only deaths already recorded before this order. Match the pause trial's timing."""
    i = bisect_left(times, start)
    if not i or start - times[i-1] >= 600_000:
        return "clear"
    for j in range(i-1, 0, -1):
        if start - times[j] >= 600_000:
            break
        if times[j] - times[j-1] <= 90_000:
            return "pair"
    return "recent"


def windows(lines, seat, opponents, sites, town, end):
    """Nonoverlapping windows per worker. A switch does not erase an earlier risky decision."""
    orders, drops, killed, credited = activity(lines, seat, opponents, sites, end)
    times = defaultdict(list)
    for lost in approach.losses(lines, seat, opponents, end):
        patch = lost["site"]
        if patch in sites and sites[patch][0] == lost["kind"]:
            times[patch].append(lost["death_ms"])
    for worker, jobs in orders.items():
        until = 0
        for i, (start, patch) in enumerate(jobs):
            if patch not in sites or start < until:
                continue
            until = start + WINDOW
            kind, x, y = sites[patch][:3]
            distance2 = (town[0] - x)**2 + (town[1] - y)**2
            band = "core" if distance2 <= 16**2 else "near" if distance2 <= 25**2 else "remote"
            before = bisect_left(credited[patch], start)
            paying = before > 0 and start - credited[patch][before-1] <= WINDOW
            past = bisect_left(times[patch], start)
            age = start - times[patch][past-1] if past else None
            same = i > 0 and jobs[i-1][1] == patch and start - jobs[i-1][0] < WINDOW
            row = dict(seat=seat, worker=worker, patch=patch, kind=kind, start=start, band=band,
                       risk=risk(times[patch], start), since_loss_ms=age, same_recent_order=int(same),
                       paying=int(paying), complete=int(until <= end),
                       paid=None, all_paid=None, killed=None, hit_before=None, switched=None, unpaid_loss=None)
            if until <= end:
                loads = [(res, n) for t, res, n in drops[worker] if start <= t < until]
                paid = sum(n for res, n in loads if res == approach.RESOURCE[kind])
                hits = [t for ms, t in killed[worker] if start <= ms < until]
                switched = any(q != patch for t, q in jobs[i+1:] if t < until)
                row.update(paid=paid, all_paid=sum(n for _, n in loads), killed=int(bool(hits)),
                           hit_before=int(any(t < start for t in hits)), switched=int(switched),
                           unpaid_loss=int(bool(hits) and not paid))
            yield row


def alternatives(rows, span):
    """Compare different workers sent to the same mineral at different sites in one game.

    Choose the closest order in time. Average exact ties and allow reuse across
    comparisons. These observations describe other jobs, not counterfactual trips.
    """
    clear = defaultdict(list)
    for r in rows:
        if r["complete"] and r["risk"] == "clear":
            clear[r["seat"], r["kind"]].append(r)
    for r in rows:
        if not r["complete"] or r["risk"] != "pair":
            continue
        candidates = [(abs(s["start"] - r["start"]), s) for s in clear[r["seat"], r["kind"]]
                      if s["worker"] != r["worker"] and s["patch"] != r["patch"]
                      and abs(s["start"] - r["start"]) <= span]
        if candidates:
            lag = min(dt for dt, _ in candidates)
            others = [s for dt, s in candidates if dt == lag]
            yield dict(seat=r["seat"], worker=r["worker"], patch=r["patch"], kind=r["kind"],
                       start=r["start"], band=r["band"], lag=lag, matches=len(others),
                       unpaid_loss=r["unpaid_loss"], paid=r["paid"],
                       other_loss=sum(s["unpaid_loss"] for s in others) / len(others),
                       other_paid=sum(s["paid"] for s in others) / len(others))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path, help="one archived Classic duel")
    parser.add_argument("sites", type=Path, help="starting mines and town coordinates")
    parser.add_argument("seed", type=int)
    parser.add_argument("seat", type=int, choices=(1, 2))
    parser.add_argument("end", type=int, help="last observed simulation millisecond")
    parser.add_argument("--match-ms", type=int, help="report nearest comparable orders within this interval")
    args = parser.parse_args()
    if args.match_ms is not None and args.match_ms < 0:
        parser.error("matching interval must be nonnegative")
    with args.sites.open(newline="") as source:
        rows = [r for r in csv.DictReader(source) if int(r["seed"]) == args.seed]
    if not rows:
        parser.error("no starting deposits for this seed")
    sites = {int(r["patch"]): (r["kind"], int(r["x"]), int(r["y"])) for r in rows}
    town = tuple(int(rows[0][f"p{args.seat}_{axis}"]) for axis in "xy")
    writer = None
    with args.log.open(encoding="latin1") as stream:
        lines = [s for s in stream if " - deposit " in s or " next.cmd gather " in s or " next.death " in s]
    rows = windows(lines, args.seat, {str(3-args.seat)}, sites, town, args.end)
    if args.match_ms is not None:
        rows = alternatives(list(rows), args.match_ms)
    for v in rows:
        if writer is None:
            writer = csv.DictWriter(sys.stdout, fieldnames=list(v))
            writer.writeheader()
        writer.writerow(v)


if __name__ == "__main__":
    main()
