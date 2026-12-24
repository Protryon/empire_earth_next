"""Separate early and subsequent citizen losses after a changed Classic order."""
import argparse
from collections import Counter
from functools import lru_cache
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import worker_orders

LOG = panel.audit.LOG


def deaths(lines, seat, end):
    """Match the position score, including same-tick events and omitting consumed garrisons."""
    last = 0
    for line in lines:
        if ".death unit=citizen " not in line or not line.startswith("EE-AI "):
            continue
        _, ms, who, body = line.split(" ", 3)
        ms = int(ms)
        if (ms > end or who != f"p{seat}" or f" killer={3-seat}:" not in body or LOG.off_map_citizen(body)):
            continue
        if ms < last:
            raise ValueError("out-of-order casualty")
        last = ms
        d = LOG.kv(body.partition(" | ")[0])
        yield (ms, d["id"], LOG.death_location(body)["band"], int(d["own"]), int(d["tower"]),
               d["doing"], d["now"], d["killer"].split(":")[1])


def count(items):
    """Find the earliest maximum in any half-open two-minute window."""
    start = length = best = 0
    for stop, d in enumerate(items):
        while d[0] - items[start][0] >= 120_000:
            start += 1
        if stop - start + 1 > length:
            best, length = start, stop - start + 1
    peak = items[best:best+length]
    names = Counter(d[-1] for d in peak)
    near, middle, outer, _ = LOG.DISTANCE_BANDS
    return dict(dead=len(items), town=sum(d[2] == near for d in items), edge=sum(d[2] == middle for d in items),
                far=sum(d[2] == outer for d in items), uncovered=sum(d[3] == 0 for d in items),
                tower_6=sum(0 <= d[4] <= 6 for d in items), moving=sum(d[6] == "move" for d in items),
                mining=sum(d[5] in ("iron", "gold") for d in items),
                peak_ms=peak[0][0] if length else None, peak_dead=length,
                peak_uncovered=sum(d[3] == 0 for d in peak),
                peak_killer=names.most_common(1)[0][0] if names else None,
                peak_kills=max(names.values(), default=0))


def compare(before, after, start, end=None):
    """Do not attribute losses that predate the command to the new action."""
    history = [d for d in before if d[0] < start]
    if history != [d for d in after if d[0] < start]:
        raise ValueError("losses changed before the first different command")
    for data in (before, after):
        cut = min(start+600_000, end) if end is not None else start+600_000
        first = [d for d in data if start <= d[0] < cut]
        later = [d for d in data if cut <= d[0]]
        yield (dict(prior=len(history), first_two=sum(d[0] < start + 120_000 for d in first))
               | {"early_"+k: v for k, v in count(first).items()}
               | {"later_"+k: v for k, v in count(later).items()})


def retreat_counts(report, start, end):
    """Accept admitted commands only. A redirect is a change in requested tile."""
    counts = Counter()
    for e in report["evacuations"]:
        if e["ms"] < end and e.get("result") == "ok" and not e.get("identified"):
            raise ValueError("missing evacuation roster")
    # order_summary omits this field for a deathless game. order_trace
    # already reconciles the full victim list against the combat log.
    for item in report.get("casualties", ()):
        at = item["ms"]
        if not start <= at < end:
            continue
        c = item.get("before_contact") or {}
        last = item["before_death"] or {}
        counts["lost"] += 1
        counts["militia_contact"] += c.get("withdrawal") == "militia"
        if item["now"] != "move":
            continue
        counts["running"] += 1
        counts["withdrawal"] += bool(last.get("withdrawal"))
        if last.get("withdrawal") != "militia":
            continue
        counts["militia"] += 1
        orders = report["histories"][item["worker"]]["orders"]
        recent = [o for o in orders if o["ms"] < at][-3:]
        if not recent or recent[-1] != last:
            raise ValueError("different final order")
        if (len(recent) < 2 or not recent[-2].get("withdrawal") or
                last["ms"] - recent[-2]["ms"] > worker_orders.REPEAT_MS):
            continue
        def xy(r):
            return r["a"], r["b"]
        if xy(recent[-2]) == xy(last):
            counts["repeat"] += 1
        else:
            counts["redirect"] += 1
            dx, dy = (last[k] - recent[-2][k] for k in ("a", "b"))
            counts["long_change"] += dx*dx + dy*dy > 12**2
            if (len(recent) == 3 and recent[0].get("withdrawal") and xy(recent[0]) == xy(last)
                    and recent[1]["ms"]-recent[0]["ms"] <= worker_orders.REPEAT_MS):
                counts["turnback"] += 1
    return {k: counts[k] for k in ("lost", "militia_contact", "running", "withdrawal", "militia",
                                   "repeat", "redirect", "long_change", "turnback")}


def order_trace(path, seat, casualties, start, end, peak):
    orders = worker_orders.order_summary(LOG.path_lines(path), seat, per_death=True, include_evacuations=True,
                                         history_for={int(d[1]) for d in casualties})
    traced = [(c["ms"], str(c["worker"])) for c in orders.get("casualties", ()) if c["ms"] <= end]
    if traced != [d[:2] for d in casualties]:
        raise ValueError(f"different victims in order trace on {path}")
    windows = (("early", start, min(start+600_000, end)), ("later", min(start+600_000, end), end+1),
               ("peak", peak or end+1, min((peak or end+1)+120_000, end+1)))
    return {f"{label}_{k}": v for label, lo, hi in windows
            for k, v in retreat_counts(orders, lo, hi).items()}


def report(roots, rows, reference, *, trace=False):
    @lru_cache(maxsize=16)
    def read(path, seat, end):
        return list(deaths(LOG.path_lines(path), seat, end))

    pairs = {}
    for r in rows:
        key = tuple(int(r[k]) for k in ("seed", "seat", "offset"))
        group = pairs.setdefault(key, {})
        if r["policy"] in group:
            raise ValueError("duplicate trial")
        group[r["policy"]] = r
    for (seed, seat, offset), group in sorted(pairs.items()):
        if (len(group) < 2 or reference not in group or seat not in roots
                or len({r["sample_ms"] for r in group.values()}) != 1):
            raise ValueError("missing control, seat or common clock")
        control = group.pop(reference)
        end = int(control["sample_ms"])
        for trial in group.values():
            if not trial.get("order_ms") or int(trial["order_ms"]) >= end:
                continue
            start = int(trial["order_ms"])
            boundary = min(end, start+600_000)
            data = []
            paths = []
            for game in (control, trial):
                log = roots[seat]/f"rng{game['policy']}{offset:02d}"/str(seed)/"game.log"
                seen = read(log, seat, end)
                if len(seen) != int(game["land_combat_deaths"]):
                    raise ValueError(f"combat deaths disagree on {log}")
                data.append(seen)
                paths.append(log)
            result = list(compare(*data, start, end))
            for index, (game, info) in enumerate(zip((control, trial), result, strict=True)):
                label = "after_dead" if index else "before_dead"
                if trial.get(label) and int(trial[label]) != info["early_dead"]:
                    raise ValueError("different ten-minute casualty count")
                if trace:
                    extra = order_trace(paths[index], seat, data[index], start, end, info["later_peak_ms"])
                    if (info["later_peak_dead"] != extra["peak_lost"] or info["later_moving"] != extra["later_running"]
                            or info["early_dead"] != extra["early_lost"]):
                        raise ValueError("orders do not match deaths")
                    info.update(extra)
                yield dict(seed=seed, seat=seat, offset=offset, comparison=trial["policy"], policy=game["policy"],
                           start_ms=start, end_ms=end, span_ms=boundary-start, **info)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("games", type=Path, nargs="+")
    p.add_argument("--base", default="home")
    p.add_argument("--orders", action="store_true", help="match accepted orders to each casualty")
    p.add_argument("--roots", type=Path, required=True, nargs="+")
    args = p.parse_args()
    if len(args.roots) not in (1, 2):
        p.error("expected a shared folder or one per seat")
    roots = {1: args.roots[0], 2: args.roots[-1]}
    panel.write(args.output, list(report(roots, panel.stats.read(args.games), args.base, trace=args.orders)),
                ["seed", "seat", "offset", "comparison", "policy", "start_ms", "end_ms", "span_ms"])
