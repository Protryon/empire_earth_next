"""Track a redirected gatherer along with the town's resource mix."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import economy_windows
import game_log
import tower_orders
import worker_orders


def follow(lines, seat, at, order, duration, *, allow_explore=False):
    """Only count deliveries and enemy hits after the verified receipt."""
    uid, target = tower_orders.gather_target(order, allow_explore=allow_explore)
    outcome = dict(worker=uid, target=target, first_hit_ms="", hit_x="", hit_y="",
                   death_ms="", activity="", enemy_kill=0, amount=0)
    found = False
    for line in lines:
        if uid not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event or not at <= int(event[1]) <= at + duration:
            continue
        ms, player, verb = int(event[1]), int(event[2]), event[4]
        body = event[5].partition(" | ")[0].rstrip()
        if ms == at:
            if player == seat and verb == "next.cmd" and body == order:
                if found:
                    raise ValueError("ambiguous worker order")
                found = True
            continue
        if verb not in ("hit", "next.death", "deposit"):
            continue
        d = game_log.kv(body)
        if verb == "hit" and player == 3-seat and d["victim"] == uid and int(d["owner"]) == seat:
            if int(d["hp"]) > 0 and not outcome["first_hit_ms"]:
                outcome.update(first_hit_ms=ms-at, hit_x=d["x"], hit_y=d["y"])
        if player == seat and verb == "deposit" and d["unit"] == uid:
            if int(d["amount"]) < 0:
                raise ValueError("negative delivery")
            outcome["amount"] += int(d["amount"])
        if player == seat and verb == "next.death" and d["id"] == uid:
            if d["unit"] != "citizen":
                raise ValueError("gatherer was not a citizen")
            enemy = d["killer"].startswith(f"{3-seat}:") and not game_log.off_map_citizen(body)
            outcome.update(death_ms=ms-at, activity=d["now"], enemy_kill=int(enemy))
            break
    if not found:
        raise ValueError(f"missing accepted worker order at {at}")
    return outcome


def mix(timeline, seat, row):
    owner = ("local", "opponent")[seat-1]
    start, stop = (s for s in csv.DictReader(timeline) if s["seat"] == owner and
                   s["ms"] in (row["before_ms"], row["after_ms"]))
    gains = {r: int(stop[r])-int(start[r]) for r in economy_windows.RES}
    if (start["ms"] != row["before_ms"] or int(stop["ms"]) <= int(start["ms"]) or
            min(gains.values()) < 0 or sum(gains.values()) != int(row["income"])):
        raise ValueError("inconsistent income samples")
    return gains


def rows(root, table, *, allow_explore=False):
    """Use the two intervals with both matched combat and income reported."""
    seen = set()
    with table.open(newline="") as f:
        pairs = [r for r in csv.DictReader(f) if int(r["seconds"]) in (300, 1800)]
    for a, b in zip(pairs[::2], pairs[1::2], strict=True):
        fields = ("seed", "seat", "count", "order_ms", "seconds")
        key = tuple(int(a[k]) for k in fields)
        seed, seat, count, at, seconds = key
        if (key in seen or seat not in (1, 2) or a["policy"] == b["policy"] or
                any(a[k] != b[k] for k in (*fields, "draws", "before", "after"))):
            raise ValueError("expected one matched pair per replay and interval")
        seen.add(key)
        decision = "redirect" if allow_explore else "retarget"
        tower_orders.difference(([a["before"]], [a["after"]]), decision=decision)
        for row, order in ((a, a["before"]), (b, b["after"])):
            policy = row["policy"]
            arm = f"{policy}At{at}R{count}" if count else policy
            game = Path(f"{root}{seat}") / f"rng{arm}00" / str(seed)
            worker = follow(game_log.path_lines(game/"game.log"), seat, at, order, seconds*1000,
                            allow_explore=allow_explore and row is b)
            with (game/"economy.csv").open(newline="") as timeline:
                gains = mix(timeline, seat, row)
            yield dict(zip(fields, key), policy=policy, **worker, **gains, income=row["income"],
                       deaths=row["workers_lost"], exchange=row["exchange"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="path prefix before the seat number")
    parser.add_argument("table", type=Path, help="tower_orders --decision retarget or redirect windows")
    parser.add_argument("--allow-explore", action="store_true",
                        help="allow a gatherer sent to explore in a verified --decision redirect pair")
    args = parser.parse_args()
    writer = None
    for record in rows(args.root, args.table, allow_explore=args.allow_explore):
        if not writer:
            writer = csv.DictWriter(sys.stdout, record, lineterminator="\n")
            writer.writeheader()
        writer.writerow(record)
    if not writer:
        parser.error("no worker orders")


if __name__ == "__main__":
    main()
