"""Measure buying requested guns and borrowing idle escorts for a particular attack."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_rolls as rolls
import siege_escorts as escort

march = escort.march
POLICIES = {"fieldPair": "standing", "poolScreen": "departure", "deepScreen": "departure",
            "reserve": "departure"}
ORDERS = {"gun_siege04_catapult": "4028", "gun_siege06_trebuchet": "6029"}
FINAL = ("result", "sample_ms", "epoch", "workers", "army", "strength", "buildings", "land_combat_deaths",
         "enemy_epoch", "enemy_workers", "enemy_army", "enemy_strength", "enemy_buildings",
         "enemy_land_combat_deaths", "military_exchange", "deposited", "deposit_net_advantage")


def payments(lines, seat):
    """Require the successful train, the group and the budget receipt on the same turn."""
    for i, line in enumerate(lines):
        if f" p{seat} next next.print classic_lua fort.next " not in line:
            continue
        if not 0 < i < len(lines)-1:
            raise ValueError("missing purchase records")
        t = int(line.split()[1])
        stem = f"EE-AI {t} p{seat} next next."
        order, mark, receipt = map(march.cf.play.KV, lines[i-1:i+2])
        if (not lines[i-1].startswith(stem+"cmd train ") or order["result"] != "ok"
                or order["a"] != ORDERS[mark["name"]] or order["n"] != "1" or order["b"] != "1"
                or not lines[i+1].startswith(stem+"print classic_lua fort.prepaid ")
                or any(mark[k] != receipt[k] for k in ("name", "have", "paid"))
                or int(mark["n"]) < 8 or int(mark["have"]) not in (2, 3) or int(receipt["army"]) < 32
                or int(mark["paid"]) not in range(1, 5)):
            raise ValueError("unverified siege purchase")
        yield t, int(mark["id"]), 1


def reinforcements(lines, seat, policy):
    if policy == "reserve":
        for at, _, f in march.decisions(lines, seat, prefixes=("army.guards ",)):
            given, gap, spare = (int(f[k]) for k in ("take", "gap", "spare"))
            if given < 0 or given > gap or (given and spare - given < 4):
                raise ValueError("invalid transfer from the town guard")
            if given:
                yield at, int(f["id"]), given
        return
    if POLICIES[policy] == "standing":
        yield from payments(lines, seat)
        return
    for t, _, f in march.decisions(lines, seat, prefixes=("fort.screen ",)):
        n = int(f["add"])
        if not n:
            continue
        if not 0 < n <= min(int(f["close"]), int(f["spare"])-int(f["keep"])) or int(f["threat"]):
            raise ValueError("unsafe or missing escorts")
        yield t, int(f["id"]), n


def rosters(logs, seat, at, policy):
    additions = list(reinforcements(logs[1], seat, policy))
    if not additions or additions[0][0] != at or list(reinforcements(logs[0], seat, policy)):
        raise ValueError("expected the first purchase or transfer on the chosen turn")
    group = additions[0][1]
    request, teams = None, []
    for lines in logs:
        calls = [(t, msg) for t, msg, f in march.decisions(lines, seat)
                 if msg.startswith("army.attack id=") and int(f["id"]) == group]
        if len(calls) != 1 or calls[0][0] > at or (request is not None and calls[0] != request):
            raise ValueError("different group requests")
        request = calls[0]
        (row, team), = [(r, units) for r, units in escort.deployments(lines, seat) if r["group"] == group]
        if row["march_ms"] < at:
            raise ValueError("army had already departed")
        teams.append((row, team))
    issued = [(t, n) for t, gid, n in additions if gid == group]
    if max(t for t, _ in issued) > teams[1][0]["march_ms"]:
        raise ValueError("late reinforcement")
    if POLICIES[policy] == "departure":
        (base, left), (trial, right) = teams
        if (base["march_ms"] != at or trial["march_ms"] != at or len(issued) != 1
                or list(left.items()) != list(right.items())[:len(left)] or base["guns"] != trial["guns"]
                or len(right)-len(left) != issued[0][1]):
            raise ValueError("transfer did not reach the original group")
    return request, teams, sum(n for _, n in issued)


def economy(run, at, stop):
    """Read the town at common half-minute samples, independent of departure delays."""
    series = run.game[2]
    owner, enemy = series[run.seat], series[3-run.seat]
    start, end = [max(i for i, row in owner.items() if row["ms"] <= t) for t in (at, stop)]
    row = dict(before_ms=owner[start]["ms"], after_ms=owner[end]["ms"])
    for name, data in (("", owner), ("enemy_", enemy)):
        if any(data[i]["ms"] != owner[i]["ms"] for i in (start, end)):
            raise ValueError("different town clocks")
        row[name+"income"] = data[end]["gathered"] - data[start]["gathered"]
        for k in ("workers", "army", "buildings", "epoch"):
            row[name+k+"_at_stop"] = data[end][k]
    return row


def measure(root, seed, seat, at, policy, counts, seconds, periods=(300, 900, 1800)):
    prices = march.escort.exchange.prices()
    schedule = rolls.load_pairs(root, seed, seat, at, {"policy": "home"}, {"policy": policy},
                                counts, seconds, decision=POLICIES[policy])
    previous, original = None, None
    for n in sorted(schedule):
        pair = schedule[n]
        runs = [run for name, run, _ in pair]
        scores = rolls.cf.opening_rows(runs)
        if n == 0:
            original = scores[1], runs
        rolls.first_change(scores[1], original[0], at, runs=runs, original=original[1])
        logs = [(run.path/"game.log").read_text().splitlines() for run in runs]
        request, teams, amount = rosters(logs, seat, at, policy)
        if previous is not None and request != previous:
            raise ValueError("a different group was ordered on a repeat")
        previous = request
        until = min(row["sample_ms"] for row in scores)
        for sec in periods:
            if max(r["march_ms"] for r, _ in teams)+1000*sec > until:
                continue
            clock = None
            for (name, run, draws), lines, (row, team), score in zip(pair, logs, teams, scores, strict=True):
                start = row["march_ms"]
                combat = march.fight(lines, seat, team, start, start+1000*sec, prices, follow=True, structures=True)
                town = economy(run, at, at+1000*sec)
                if clock and clock != (town["before_ms"], town["after_ms"]):
                    raise ValueError("unmatched income periods")
                clock = town["before_ms"], town["after_ms"]
                yield dict(seed=seed, seat=seat, order_ms=at, count=n, draws="/".join(map(str, draws)),
                           policy=name, added=amount if name != "home" else 0, seconds=sec, **row, **combat,
                           **town, **{"final_"+k: score[k] for k in FINAL})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="duel directory prefix without seat suffix")
    parser.add_argument("scores", type=Path, help="verified paired copper_counterfire CSV")
    parser.add_argument("--policy", choices=POLICIES, required=True)
    parser.add_argument("--seconds", type=int, default=12000)
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    parser.add_argument("--prepare", type=Path, help="stage matched draws on the first changed order")
    args = parser.parse_args()
    if (0 not in args.counts or len(set(args.counts)) != len(args.counts)
            or not all(0 <= i <= 10 for i in args.counts)):
        parser.error("need different counts from zero to ten, including zero")
    with args.scores.open() as stream:
        rows = list(csv.DictReader(stream))
    seen, output = set(), []
    for control, trial in zip(rows[::2], rows[1::2], strict=True):
        key = seed, seat = int(trial["seed"]), int(trial["seat"])
        if (key in seen or key != (int(control["seed"]), int(control["seat"])) or seat not in (1, 2)
                or control["policy"] != "home" or trial["policy"] != args.policy
                or control["order_ms"] or int(control["offset"]) or int(trial["offset"])):
            raise ValueError("expected unique unperturbed duels")
        seen.add(key)
        if not trial["order_ms"]:
            continue
        root, at = Path(f"{args.root}{seat}"), int(trial["order_ms"])
        if args.prepare:
            plans = rolls.plan(root, seed, seat, at, control, trial, args.counts, args.seconds,
                               decision=POLICIES[args.policy])
            rolls.prepare(args.prepare, plans)
        else:
            output.extend(measure(root, seed, seat, at, args.policy, args.counts, args.seconds))
    if not args.prepare:
        if not output:
            parser.error("no supported marches")
        writer = csv.DictWriter(sys.stdout, list(output[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(output)


if __name__ == "__main__":
    main()
