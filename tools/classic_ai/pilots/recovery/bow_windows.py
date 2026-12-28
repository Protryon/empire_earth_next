"""Trace new archer payments, casualties and the largest local volley after changing a purchase."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_payments as orders

rep, stops = orders.rep, orders.stops
BOWS = {"arch03_simple_bowman", "arch05_composite_bow", "arch06_long_bow"}


def contact(deaths, hits, seat, start, stop, marched=()):
    """Count only IDs whose class is known by the end of this observation."""
    known, dead, kills = set(marched), set(), set()
    spears = set()
    for own, ms, data in deaths:
        if ms >= stop:
            break
        if own and ms >= start and data["unit"] in ("inf04_phalanx", "inf06_pikeman"):
            spears.add(data["id"])
        if own and data["unit"] in BOWS:
            known.add(data["id"])
            if ms >= start:
                dead.add(data["id"])
        killer = data.get("killer", "").split(":")
        if not own and len(killer) > 1 and killer[0] == str(seat) and killer[1] in BOWS:
            if int(data.get("last", -1)) > 0:
                known.add(data["last"])
            if ms >= start and rep.roster().get(data["unit"], {}).get("mCategory") == "5":
                kills.add(data["id"])
    fired = [(ms, h["source"], int(h["x"]), int(h["y"])) for ms, h in hits
             if start <= ms < stop and h["source"] in known]
    sources = {uid for _, uid, _, _ in fired}
    return dict(bows_lost=len(dead), soldiers_killed_by_bows=len(kills),
                bows_hitting=len(sources), peak_hitting=orders.together(fired),
                bows_lost_no_window_hit=len(dead - sources), spears_lost=len(spears))


def receipts(orders, start, stop):
    paid = Counter()
    for ms, name, n, _, _ in orders:
        if start <= ms < stop:
            paid[name] += n
    return dict(bows_paid=sum(paid[u] for u in BOWS),
                phalanx_paid=paid["inf04_phalanx"], pikemen_paid=paid["inf06_pikeman"],
                workers_paid=paid["citizen"] + paid["female_citizen"])


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    logs = [list(stops.game_log.path_lines(root / row["seed"] / f"{seat}-{row['policy']}" / "game.log"))
            for row in (a, b)]
    paid = [[r for r in rep.training(lines, seat, end) if r[0] < end] for lines in logs]
    at, classes = rep.decision(*paid)
    for row, lines, training, unit in zip((a, b), logs, paid, classes, strict=True):
        out = dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                   end_ms=end, first_train_ms=at, first_unit=unit)
        if at is not None:
            deaths = sorted(((side == seat, ms, stops.game_log.kv(body)) for side in (1, 2)
                             for ms, body in stops.trace(lines, side, end) if body.startswith("cp unit.death ")),
                            key=lambda x: x[1])
            hits = [(ms, d) for ms, side, verb, _, d in orders.guns.march.escort.events(lines, end)
                    if verb == "hit" and side == seat and int(d["owner"]) == 3 - seat]
            teams = orders.guns.batteries.teams(lines, seat)
            for window, until in (("600", at + 600000), ("1200", at + 1200000), ("end", end)):
                if until > end:
                    continue
                marched = {uid for (ms, _), group in teams.items() if ms < until
                           for uid, name in group.items() if name in BOWS}
                data = receipts(training, at, until) | contact(deaths, hits, seat, at, until, marched)
                out.update({k + "_" + window: v for k, v in data.items()})
        yield out


if __name__ == "__main__":
    stops.report(__doc__, measure)
