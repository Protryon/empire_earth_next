"""Audit paid work and losses of the first cutters called home by a land raid."""
from collections import Counter, deque
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import inland_cutters as inland

cover, stops = inland.cover, inland.stops


def recalls(lines, seat, end, *, wide_steps=False):
    """Match each reported crew to its own accepted move. Count people once per trip."""
    receipt = None
    last = {}
    previous = -4000
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.cmd":
            receipt = None
            if body.startswith("move "):
                r = cover.kv(body)
                if r["result"] == "ok":
                    receipt = ms, r["ids"], int(r["first"]), int(r["n"]), r["a"] + "," + r["b"]
        elif verb == "next.print" and body.startswith("classic_lua cutters.pull "):
            r = cover.kv(body)
            ids = tuple(map(int, r["ids"].split(",")))
            # Early trials logged the destination under "home" even on a short step.
            target = r["to"] if "to" in r else r["home"]
            if "to" in r:
                mode = r.get("mode")
                if mode not in ("home", "step", "run"):
                    raise ValueError(f"missing type of return at {ms}")
                if mode != "home":
                    x, y = map(int, r["at"].split(","))
                    tx, ty = map(int, target.split(","))
                    side, radius = sorted((abs(tx - x), abs(ty - y)))
                    short = 0 < side**2 + radius**2 <= 4
                    long = radius in (4, 6) and side < radius and side % 2 == 0
                    # Wider pilots kept the original label until the new move had a name.
                    if mode == "run" and not long:
                        raise ValueError(f"invalid run at {ms}")
                    if mode == "step" and not (short or (wide_steps and long)):
                        raise ValueError(f"invalid step at {ms}")
            key = ms, cover.retreat_audit.fingerprint(ids), ids[0], len(ids), target
            # Only the explicit return home can include up to six more
            # exposed cutters. The older logs and short moves keep six.
            limit = 12 if "to" in r and r.get("mode") == "home" else 6
            if (receipt != key or not 1 <= len(ids) <= limit or len(ids) != len(set(ids))
                    or len(ids) != int(r["n"]) or int(r["foes"]) < 6 or int(r["nearby"]) < max(4, len(ids))):
                raise ValueError(f"invalid crew or move receipt at {ms}")
            if ms - previous < 4000 or any(ms - last.get(uid, -60000) < 60000 for uid in ids):
                raise ValueError(f"repeated alarm at {ms}")
            receipt = None
            previous = ms
            last.update(dict.fromkeys(ids, ms))
            yield ms, ids


def burden(waves):
    """Peak recalls in any rolling minute, including crews called from different sites."""
    trips = Counter()
    recent = deque()
    peak = 0
    for ms, ids in waves:
        trips.update(ids)
        while recent and recent[0] <= ms - 60000:
            recent.popleft()
        recent.extend([ms] * len(ids))
        peak = max(peak, len(recent))
    return dict(alarms=len(waves), calls=sum(trips.values()), people=len(trips),
                max_calls=max(trips.values(), default=0), peak_minute=peak)


def measure(root, a, b, _prices):
    seed, seat, end = a["seed"], int(a["seat"]), int(a["sample_ms"])
    paths = [root / seed / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(path / "game.log")) for path in paths]
    old, new = [list(recalls(lines, seat, end)) for lines in logs]
    if old:
        raise ValueError("control already uses land recalls")
    start, ids = new[0] if new else (None, ())
    ticks = [(path / "ticks").read_bytes().splitlines() for path in paths]
    cover.joined_fights.verify_ticks(*ticks, start)
    for r, lines, waves in zip((a, b), logs, (old, new), strict=True):
        out = dict(seed=seed, seat=seat, control=a["policy"], trial=b["policy"], policy=r["policy"],
                   end_ms=end, first_ms=start, crew=",".join(map(str, ids)), size=len(ids), **burden(waves))
        if start is not None:
            for seconds in (60, 180, 300, 600):
                stop = start + seconds * 1000
                if stop <= end:
                    data = cover.outcomes(lines, seat, start, stop - 1, ids)
                    data.update(inland.deliveries(lines, seat, start, stop - 1, ids))
                    data.update(inland.casualties(lines, seat, start, stop))
                    out.update({f"{k}_{seconds}": v for k, v in data.items()})
        yield out


if __name__ == "__main__":
    stops.report(__doc__, measure)
