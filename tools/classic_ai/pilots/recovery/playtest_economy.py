"""Compare credited production, staffing, casualties and raid orders on the same game clock."""
import argparse
from bisect import bisect_right
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf
import playtest_pressure

log, orders = playtest_pressure.game_log, playtest_pressure.priority.worker_orders
MINUTE = 60_000
STEP = 30_000


def intervals(samples, edges):
    """Use actual sample times, including the simulation tick crossing a boundary."""
    stamps = [t for t, _ in samples]
    if not stamps or any(a >= b for a, b in zip(stamps, stamps[1:])):
        raise ValueError("empty or unordered economy samples")
    if len(edges) < 2 or any(a >= b for a, b in zip(edges, edges[1:])):
        raise ValueError("expected increasing interval boundaries")
    clock = []
    for minute in edges:
        t = minute * MINUTE
        i = bisect_right(stamps, t + 100) - 1
        if i < 0 or abs(stamps[i]-t) > 100:
            raise ValueError(f"missing sample at minute {minute}")
        clock.append(stamps[i])
    return zip(clock, clock[1:])


def economy(samples, start, end):
    span = [(t,d) for t,d in samples if start <= t <= end]
    if (len(span) < 2 or span[0][0] != start or span[-1][0] != end or
            any(abs(b-a-STEP) > 100 for (a,_),(b,_) in zip(span, span[1:]))):
        raise ValueError("incomplete sample interval")
    if any(len(log.five(d["got"])) != 5 or len(log.five(d["gather"])) != 5 for t,d in span):
        raise ValueError("expected five resource columns")
    survey = log.workforce_summary(span, start, end)["resources"]
    # Ordinary logs count positive stock credits, including refunds.
    # In a benchmark, the separate deposit counter tracks delivered loads.
    credits = {k:v["gathered"] for k,v in survey.items()}
    roles = {f"mean_{k}":v["mean_gatherers"] for k,v in survey.items()}
    loss = [log.five(d["lost"]) for t,d in span[1:]]
    deaths, soldiers, structures = map(sum, zip(*loss, strict=True))
    last = span[-1][1]
    boats = int(last["boats"])
    workers = int(last["citizens"]) - boats
    if workers < 0:
        raise ValueError("more boats than workers")
    total = sum(credits.values())
    return dict(start_ms=start, end_ms=end, intervals=len(span)-1, total=total,
                per_min=round(total*MINUTE/(end-start), 2), **credits, **roles, workers=workers,
                boats=boats, army=int(last["army"]), towers=int(last["towers"]),
                citizens_lost=deaths, army_lost=soldiers, buildings_lost=structures)


def moves(lines, seat):
    """Link announced retreats to command receipts. A home alarm is not a move."""
    detail = orders.order_summary(lines, seat, include_evacuations=True, include_interruptions=True)
    summary = detail["interruptions"]
    accepted = [r for r in detail["evacuations"] if r["result"] == "ok"]
    count = sum(r["pulled"] for r in accepted)
    if (any(r["unidentified"] for r in summary.values()) or
            count != summary.get("militia", {}).get("identified", 0)):
        raise ValueError("incomplete worker selections")
    moving = detail.get("withdrawals", {}).get("moving_at_death", {})
    mil = summary.get("militia", {})
    zone = summary.get("danger_zone", {})
    out = dict(citizens_dead=detail["combat_deaths"], retreats=len(accepted), selected=count,
               distinct=mil.get("workers",0), repeated=mil.get("repeat",0),
               same=sum(r["same_destination"] for r in accepted),
               changed=sum(r["redirected"] for r in accepted),
               back=sum(len(r["turnbacks"]) for r in accepted),
               zone=zone.get("identified",0), zone_quick=zone.get("quick_recall",0),
               tower=summary.get("enemy_tower",{}).get("identified",0),
               dying_on_retreat=moving.get("militia",0), dying_on_recall=moving.get("danger_zone",0))
    return out


def matched(banks, rows):
    """Whole common clock, then short windows beginning at the last sample before divergence."""
    it = iter(rows)
    effects, full, seen = [], [], set()
    for a, b in zip(it, it, strict=True):
        key = tuple(int(a[k]) for k in ("seed","seat","offset"))
        seat = key[1]
        if (key in seen or seat not in (1,2) or a["policy"] == b["policy"] or a["order_ms"] or
                any(a[k] != b[k] for k in ("seed","seat","offset","sample_ms"))):
            raise ValueError("mismatched pair")
        seen.add(key)
        stop = int(a["sample_ms"])
        clock = None
        for i, r in enumerate((a,b)):
            info = dict(seed=key[0], seat=seat, offset=key[2], policy=r["policy"])
            path = cf.panel.folder_for(banks[0], r, banks[1]) / "game.log"
            samples = [(t,d) for t,d in log.read(path)[2][seat] if t <= stop]
            times = [t for t,d in samples]
            if not times or times[-1] != stop or (clock is not None and times != clock):
                raise ValueError("unequal clocks")
            clock = times
            lines = (line for line in log.path_lines(path)
                     if (event := orders.EVENT.match(line)) and int(event[1]) <= stop)
            stats = moves(lines, seat)
            if i and (stats["selected"] or stats["zone"]):
                raise ValueError("treatment moved workers away from a raid")
            totals = economy(samples,times[0],stop)
            if totals["total"] != int(r["gathered"]):
                raise ValueError("credited production disagrees with common clock")
            full.append(info | totals | dict(deposited=r["deposited"]) | stats)
            if not b["order_ms"] or int(b["order_ms"]) >= stop:
                continue
            start = max(bisect_right(times, int(b["order_ms"])) - 1, 0)
            for length in (5,15):
                end = min(len(times)-1, start + 2*length)
                if end > start:
                    effects.append(info | dict(order_ms=b["order_ms"], minutes=length) |
                                   economy(samples, times[start], times[end]))
    if not full:
        raise ValueError("expected a matched panel")
    return full, effects


def window_header(row):
    # A policy that never activates has no divergence windows. Keep a
    # readable CSV without manufacturing zero losses or income changes.
    fields = list(row)
    return ["seed", "seat", "offset", "policy", "order_ms", "minutes",
            *fields[fields.index("start_ms"):fields.index("deposited")]]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="command", required=True)
    single = sub.add_parser("playtest")
    single.add_argument("log", type=Path)
    single.add_argument("out", type=Path)
    single.add_argument("--ai", type=int, required=True)
    single.add_argument("--edges", type=int, nargs="+", required=True)
    panel = sub.add_parser("matched")
    panel.add_argument("banks", type=Path, nargs=2)
    panel.add_argument("games", type=Path)
    panel.add_argument("out", type=Path)
    a = p.parse_args()
    if a.command == "playtest":
        _, players, records, _, _, _, _ = log.read(a.log)
        if players[a.ai]["kind"] != "computer":
            p.error("--ai must name a computer seat")
        rows = [dict(seat=seat) | economy(samples, start, end)
                for seat, samples in sorted(records.items()) for start, end in intervals(samples, a.edges)]
        second = [dict(seat=a.ai) | moves(log.path_lines(a.log), a.ai)]
        suffix = ".orders.csv"
    else:
        with a.games.open(newline="") as f:
            rows, second = matched(a.banks, csv.DictReader(f))
        suffix = ".windows.csv"
    cf.panel.write(a.out, rows)
    cf.panel.write(a.out.with_suffix(suffix), second,
                   default=window_header(rows[0]) if a.command == "matched" else None)
    print(len(rows), "economy rows,", len(second), "diagnostic rows")


if __name__ == "__main__":
    main()
