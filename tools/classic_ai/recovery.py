"""Measure the economy after a Classic player's worst minute of citizen losses."""
import argparse
from bisect import bisect_left
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

FIVE_MINUTES = 300_000
TRAIN = re.compile(r"EE-AI (\d+) p(\d+) next next\.cmd train (.*)")


def accepted_train(line, player):
    """Return the time, technology and actual queue increase for an accepted order."""
    if "next.cmd train " in line:
        m = TRAIN.match(line)
        if m and int(m[2]) == player:
            cmd = game_log.kv(m[3].partition(" | ")[0])
            if cmd.get("result") == "ok":
                # The requested batch size b can exceed n when resources run out.
                return int(m[1]), int(cmd["a"]), int(cmd["n"])
    return None


def citizen_orders(lines, player, tech):
    """Count accepted training requests. A queued citizen can still be cancelled."""
    for line in lines:
        order = accepted_train(line, player)
        if order and order[1] == tech:
            yield order[0], order[2]


def land(sample):
    return int(sample["citizens"]) - int(sample["boats"])


def summary(samples, deaths, player, orders, through_ms=None):
    """Use the last common sample as the endpoint, including in clipped comparisons."""
    rows = [(t, s) for t, s in samples if through_ms is None or t <= through_ms]
    if not rows:
        raise ValueError("no samples for this seat before the cutoff")
    times = [t for t, _ in rows]
    if any(t <= prev for prev, t in zip(times, times[1:])):
        raise ValueError("expected increasing sample times")
    end = times[-1]
    # Sample stamps can drift by a physics tick. Use the nearest boundary
    # and only count income from whole, observed sample intervals.
    start = min(range(len(rows)), key=lambda i: abs(times[i] - (end - FIVE_MINUTES)))
    tail = rows[start + 1:]
    result = dict(through_ms=end, tail_ms=end - times[start],
                  tail_gathered=sum(sum(game_log.five(s["got"])) for _, s in tail) if tail else None,
                  land_left=land(rows[-1][1]), army_left=int(rows[-1][1]["army"]))
    peak = game_log.citizen_loss_summary(deaths, player, end)["peaks"]["60s"]
    result["peak"] = peak
    if not peak["total"]:
        return result
    first, last = peak["first_ms"], peak["last_ms"]
    before = bisect_left(times, first) - 1
    if before < 0:
        return result
    reference = land(rows[before][1])
    after = rows[bisect_left(times, last):]
    # The player may already have trained replacements during the attack.
    # A null time means the threshold was never observed again by the cutoff.
    restored = next((t for t, s in after if land(s) >= reference), None)
    window_end = last + FIVE_MINUTES
    point = min(after, key=lambda row: abs(row[0] - window_end)) if end >= window_end else None
    stop = point[0] if point else end
    queued = [(t, n) for t, n in orders if first <= t <= stop]
    result["recovery"] = dict(
        before_ms=times[before], land_before=reference,
        after_ms=after[0][0], land_after=land(after[0][1]),
        restored_ms=restored, observed_after_ms=end - last,
        five_minute_ms=point[0] if point else None, land_at_five_minutes=land(point[1]) if point else None,
        orders_through_ms=stop, first_order_ms=min((t for t, _ in queued), default=None),
        citizens_ordered=sum(n for _, n in queued),
    )
    return result


def report(path, player, through_ms=None, citizen_tech=1074):
    deaths = []
    _, _, samples, *_ = game_log.read(path, citizen_losses=deaths)
    orders = citizen_orders(game_log.path_lines(path), player, citizen_tech)
    return summary(samples.get(player, []), deaths, player, orders, through_ms)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--through-ms", type=int, help="last game millisecond to consider, inclusive")
    parser.add_argument("--citizen-tech", type=int, default=1074, help="training ID from dbtechtree.csv")
    args = parser.parse_args()
    print(json.dumps(report(args.log, args.player, args.through_ms, args.citizen_tech), indent=2))
