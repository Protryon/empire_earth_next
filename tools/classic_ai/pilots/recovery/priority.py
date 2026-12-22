"""Compare accepted orders at the first opportunity to put a soldier before a Temple."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import exchange
import game_log
import worker_orders


def units(tree=exchange.TREE):
    by_id = {}
    with tree.open() as stream:
        for row in csv.DictReader(line for line in stream if not line.startswith("#")):
            if row["mMakesUnit"] == "1":
                key, name = row["mID"], row["mUnitClass"]
                if by_id.setdefault(key, name) != name:
                    raise ValueError(f"multiple classes for train ID {key}")
    return by_id


def first_batch(lines, player, names):
    result, accepted, refused = {}, Counter(), 0
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != player:
            continue
        ms = int(event[1])
        if result and ms > result["ms"]:
            break
        verb, body = event.group(4, 5)
        if not result and verb == "next.print" and body.startswith("classic_lua reserve.ready "):
            fields = game_log.kv(body)
            result = dict(ms=ms, **{k: fields[k] for k in ("temple", "n", "soldier", "count", "building", "room",
                                                          "f", "w", "s", "g", "i")})
        if result and verb == "next.cmd" and body.startswith("train "):
            fields = game_log.kv(body)
            if fields["result"] == "ok":
                accepted[names[fields["a"]]] += 1
            else:
                refused += 1
    if not result:
        return {}, {}
    orders = "/".join(f"{name}:{n}" for name, n in sorted(accepted.items()))
    return result, dict(requested_soldier=accepted[result["soldier"]], accepted=sum(accepted.values()),
                        refused=refused, orders=orders)


def compare(root, schedule):
    names = units()
    for line in schedule.read_text().splitlines():
        _, seed, player, start, _, watch, trial = line.split()
        key = f"{seed}.{player}.{start}"
        (original, before), (changed, after) = (
            first_batch(game_log.path_lines(root / policy / key / "game.log"), int(player), names)
            for policy in (watch, trial)
        )
        if original != changed:
            raise ValueError(f"different first opportunity in {key}")
        if original:
            yield dict(key=key, **original, **{f"before_{k}": v for k, v in before.items()},
                       **{f"after_{k}": v for k, v in after.items()})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="directory of watchready and soldierfirst replays")
    parser.add_argument("--schedule", type=Path, default=Path(__file__).with_suffix(".txt"))
    rows = list(compare(**vars(parser.parse_args())))
    if rows:
        writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
