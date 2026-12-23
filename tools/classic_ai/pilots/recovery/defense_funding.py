"""Check Classic land reinforcement trials against accepted orders and resource balances."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import granary_pairs
import priority
import worker_orders


def balance(fields):
    return tuple(int(fields[k]) for k in "fwsgi")


def garrison(fields):
    army, queued, threat, age = (int(fields[k]) for k in ("army", "queued", "threat", "age"))
    if min(army, queued) < 0 or army + queued >= 12 or threat <= 0 or age < 2:
        raise ValueError("invalid guard shortage")
    return army, queued, threat, age


def measure(lines, seat, end, names):
    opportunities, empty = set(), set()
    samples = exposed = no_army = 0
    paid, troops = Counter(), Counter()
    total = [0] * 5
    receipt = blocked = first = last = None
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end:
            continue
        ms, verb, body = int(event[1]), event[4], event[5]
        if verb == "next.view":
            d = game_log.kv(body)
            samples += 1
            if int(d["epoch"]) >= 2 and d["army"].startswith("0/"):
                no_army += 1
                exposed += int(d["threat"]) > 0
        elif verb == "next.print" and body.startswith("classic_lua relief.blocked "):
            d = game_log.kv(body)
            state = garrison(d)
            if ms in opportunities:
                raise ValueError(f"duplicate opportunity at {ms}")
            blocked = ms, state, balance(d)
            receipt = None
            opportunities.add(ms)
            if state[0] == 0:
                empty.add(ms)
        elif verb == "next.cmd":
            receipt = None
            if blocked and blocked[0] == ms and body.startswith("train "):
                d = game_log.kv(body)
                if d["n"] == d["b"] == "1" and d["result"] == "ok":
                    receipt = ms, names.get(d["a"]), balance(d)
        elif verb == "next.print" and body.startswith("classic_lua relief.order "):
            d = game_log.kv(body)
            state = garrison(d)
            age = state[3]
            if (not blocked or blocked[:2] != (ms, state) or last == ms or int(d["n"]) != paid[age] + 1
                    or receipt != (ms, d["class"], balance(d))):
                raise ValueError(f"unmatched reinforcement at {ms}")
            delta = tuple(a - b for a, b in zip(blocked[2], receipt[2], strict=True))
            if delta != tuple(map(int, d["cost"].split("/"))) or min(delta) < 0:
                raise ValueError(f"reinforcement charge disagrees at {ms}")
            if first is None:
                first = ms
            last = ms
            paid[age] += 1
            troops[d["class"]] += 1
            total = [a + b for a, b in zip(total, delta, strict=True)]
            receipt = blocked = None
    if not samples:
        raise ValueError("missing army observations")
    return dict(views=samples, no_land_copper_on=no_army, exposed=exposed, blocked_steps=len(opportunities),
                blocked_empty=len(empty), first_block=min(opportunities, default=None),
                orders=sum(paid.values()), copper=paid[2], later=sum(paid.values()) - paid[2],
                first_order=first, last_order=last, food=total[0], wood=total[1], stone=total[2], gold=total[3],
                iron=total[4], classes="/".join(f"{k}={v}" for k, v in sorted(troops.items())))


def full_games(inputs, names):
    for pair in granary_pairs.score_pairs(inputs):
        after, _ = pair[1]
        seed, seat = after["seed"], int(after["seat"])
        for score, log in pair:
            end = int(score["last_sample_ms"])
            summary = measure(game_log.path_lines(log), seat, end, names)
            granary_pairs.check_change(summary["first_order"], score["first_changed_tick_ms"] if score is after else "", seed)
            yield dict(seed=seed, seat=seat, policy=score["policy"], through_ms=end, **summary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--trial", action="append", nargs=2, metavar=("LABEL", "FOLDER"))
    source.add_argument("--games", action="append", type=Path, nargs=3, metavar=("SCORES", "CONTROL", "CANDIDATE"))
    args = parser.parse_args()
    names = priority.units()

    def read(folder, seat, end):
        return measure(game_log.path_lines(folder / "game.log"), seat, end, names)

    rows = list(crew_losses.rows(args.trial, True, reader=read) if args.trial else full_games(args.games, names))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
