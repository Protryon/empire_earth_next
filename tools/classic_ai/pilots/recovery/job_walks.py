"""Match a long walk to a farm or a mine with a nearer worker in the same idle list."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import sim_oracle
import territory_rows
import window_pairs
import worker_orders


def distances(d):
    x, y = map(int, d["at"].split(","))
    old, new = (tuple(map(int, d[k].split(","))) for k in ("from", "near"))
    a, b = ((x-i)**2 + (y-j)**2 for i, j in (old, new))
    if a <= 144 or 2*b >= a or d["old"] == d["best"] or d["take"] not in ("0", "1"):
        raise ValueError("inconsistent walking distances or workers")
    return a, b


def choices(lines, seat, end):
    pending = None
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if pending:
            t, d, position = pending
            action = "repair" if d["kind"] == "plot" else "gather"
            if not (ms == t and verb == "next.cmd" and body.startswith(action + " ")):
                raise ValueError(f"missing job order at {t}")
            order = game_log.kv(body)
            selected = d["best"] if d["take"] == "1" else d["old"]
            if order["first"] != selected or order["n"] != "1" or order["a"] != d["job"]:
                raise ValueError(f"wrong worker or target at {t}")
            yield dict(ms=t, kind=d["kind"], job=d["job"], old=d["old"], new=d["best"],
                       before=position[0], after=position[1], changed=d["take"] == "1", ok=order["result"] == "ok")
            pending = None
        elif verb == "next.print" and body.startswith("classic_lua labor.walk "):
            d = game_log.kv(body)
            pending = ms, d, distances(d)
    if pending:
        raise ValueError("missing last job order")


def follow(lines, seat, end, first, which):
    """Follow the two workers in both games. Resource type alone cannot identify a particular farm."""
    selected, other = first[which], first["new" if which == "old" else "old"]
    ms, kind, job = first["ms"], first["kind"], first["job"]
    action = "repair" if kind == "plot" else "gather"
    resource = "food" if kind in ("plot", "farm") else kind
    delivered = 0
    workers = {selected, other}
    target = same = deaths = matching = 0
    first_load = None
    for t, verb, body in metal_crews.events(lines, seat, end):
        if t < ms:
            continue
        if verb == "next.cmd" and t == ms and body.startswith(action + " "):
            d = game_log.kv(body)
            if d["a"] == job and d["result"] == "ok" and d["n"] == "1":
                target += d["first"] == selected
                same += d["first"] == other
        elif verb == "deposit":
            d = game_log.kv(body)
            if d["unit"] not in workers:
                continue
            amount = int(d["amount"])
            delivered += amount
            actual = "food" if d["res"] == "2" else worker_orders.LOADS.get(d["res"])
            if d["unit"] == selected and resource == actual and amount > 0:
                matching += amount
                if first_load is None:
                    first_load = t-ms
        elif verb == "next.death" and body.startswith("unit=citizen ") and not game_log.off_map_citizen(body):
            d = game_log.kv(body)
            deaths += d["id"] in workers and d["killer"].startswith(f"{3-seat}:")
    if target < 1:
        raise ValueError(f"no matching {which} order at {ms}")
    return dict(both=int(same > 0), first_load=first_load, matching=matching, pair_deposits=delivered, lost=deaths)


def compare(folder):
    cfg, seed, start, end = arrivals.source(folder)
    seat = cfg["candidate_seat"]
    source = territory_rows.control_folder(cfg)
    a, b = [sim_oracle.tick_lines(d / "ticks") for d in (source, folder)]
    if not b or len(a) < len(b) or int(b[-1][1]["ms"]) < end-1000 or sim_oracle.tick_gap(folder / "ticks", b):
        raise ValueError(f"incomplete trial on {seed}")
    diff = next((int(y[1]["ms"]) for x, y in zip(a, b) if x != y and int(y[1]["ms"]) <= end), None)
    records = list(choices(game_log.path_lines(folder / "game.log"), seat, end))
    first = next((r for r in records if r["changed"]), None)
    # Two workers can head for neighbouring plots on one farm. Their
    # assignments change before their sampled positions or cargo do.
    if (diff is None) != (first is None) or (first and diff < first["ms"]):
        raise ValueError(f"unexpected first change on {seed}")
    counts = Counter(r["kind"] for r in records if r["changed"])
    summary = dict(seed=seed, seat=seat, policy=folder.parent.name, start_ms=start, end_ms=end, seen=len(records),
                   rejected=sum(not r["ok"] for r in records if r["changed"]),
                   farms=counts["farm"], plots=counts["plot"], mines=counts["gold"]+counts["iron"]+counts["stone"],
                   change_ms=diff, delay_ms=diff-first["ms"] if first else None)
    if first:
        cutoff = min(end, first["ms"] + 180_000)
        summary["follow_ms"] = cutoff-first["ms"]
    else:
        summary["follow_ms"] = None
    for key in ("ms", "kind", "job", "old", "new", "before", "after"):
        summary[key] = first[key] if first else None
    for side, f in (("old", source), ("new", folder)):
        metrics = dict.fromkeys(("both", "first_load", "matching", "pair_deposits", "lost"))
        if first:
            metrics.update(follow(game_log.path_lines(f / "game.log"), seat, cutoff, first, side))
        summary.update({side+"_"+k: v for k, v in metrics.items()})
    return summary


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("trials", nargs="+", type=Path)
    args = p.parse_args()
    rows = [compare(d) for d in args.trials]
    if len(rows) != len({(r["seed"], r["seat"], r["policy"]) for r in rows}):
        p.error("duplicate trials")
    window_pairs.write(sys.stdout, rows)
