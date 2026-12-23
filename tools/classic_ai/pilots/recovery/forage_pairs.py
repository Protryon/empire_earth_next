"""Compare the opening food crews and first changed orders in paired full Classic games."""
import argparse
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import economy_windows
import game_log
import granary_pairs
import local_duel
import worker_orders


def commands(lines, end):
    """Compare receipts for both seats. Ignore resource balances printed after the command."""
    for line in lines:
        if " next.cmd " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if event and int(event[1]) <= end:
            yield int(event[1]), int(event[2]), event[5].partition(" | ")[0]


def first_change(left, right, end):
    pair = next(((a, b) for a, b in zip_longest(commands(left, end), commands(right, end)) if a != b),
                (None, None))

    def describe(row):
        if row is None:
            return dict(order_ms=None, player=None, action="", first=None, target=None, result="")
        ms, player, body = row
        d = game_log.kv(body)
        return dict(order_ms=ms, player=player, action=body.split()[0], first=d.get("first"),
                    target=d["a"], result=d["result"])

    return tuple(describe(r) for r in pair)


def opening(samples, epochs, end):
    """Compare the first twenty minutes. Report age arrivals only within the shared horizon."""
    if (40 not in samples or 0 not in samples or samples[0]["epoch"] != 0 or samples[40]["ms"] > end
            or any(i not in samples or samples[i]["ms"] // 30000 != i for i in range(41))):
        raise ValueError("expected a complete Prehistoric start through minute 20")
    result = dict(first_ms=samples[0]["ms"], minute_20_ms=samples[40]["ms"],
                  low_crew_samples=sum(samples[i]["gather_food"] <= 6 for i in range(16, 31)),
                  food_minutes=economy_windows.activity(samples, 0, 40, "gather_food"),
                  wood_minutes=economy_windows.activity(samples, 0, 40, "gather_wood"))
    for minute in (10, 20):
        s = samples[2 * minute]
        for key in ("workers", "gather_food", "food", "wood", "stock_food", "army"):
            result[key + "_" + str(minute)] = s[key]
    for i, label in enumerate(("stone", "copper", "bronze"), 1):
        result[label + "_ms"] = epochs[i] if i in epochs and epochs[i] <= end else None
    return result


def compare(before, after):
    seat = int(before[0]["seat"])
    end = int(before[0]["last_sample_ms"])
    change = first_change(game_log.path_lines(before[1]), game_log.path_lines(after[1]), end)
    first = min((r["order_ms"] for r in change if r["order_ms"] is not None), default=None)
    granary_pairs.check_change(first, before[0]["first_changed_tick_ms"], before[0]["seed"])
    times = None
    for (score, log), order in zip((before, after), change, strict=True):
        game, _, samples, epochs = local_duel.read(log)
        if (int(game["seed"]) != int(score["seed"]) or end not in [r["ms"] for r in samples[seat].values()]
                or int(score["seat"]) != seat or int(score["last_sample_ms"]) != end):
            raise ValueError(f"wrong map or observation period in {log}")
        stats = opening(samples[seat], epochs[seat], end)
        clock = [samples[seat][i]["ms"] for i in range(41)]
        if times is not None and times != clock:
            raise ValueError(f"different opening clocks in {log}")
        times = clock
        last_index = max(samples[seat])
        last, enemy = samples[seat][last_index], samples[3 - seat][last_index]
        stats.update(own_last_sample_ms=last["ms"], own_last_epoch=last["epoch"],
                     own_last_workers=last["workers"], own_last_army=last["army"],
                     opponent_last_workers=enemy["workers"], opponent_last_army=enemy["army"])
        yield dict(seed=score["seed"], seat=seat, policy=score["policy"], through_ms=end, **order, **stats)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scores", nargs=3, action="append", type=Path, required=True,
                        metavar=("CSV", "CONTROL", "TRIAL"))
    args = parser.parse_args()
    rows = [row for pair in granary_pairs.score_pairs(args.scores) for row in compare(*pair)]
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
