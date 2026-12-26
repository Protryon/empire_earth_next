"""Score short, replay-checked alternatives to a single soldier's siege charge."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_decisions as decisions

replay = decisions.siege_replay


def check_history(full, branch, after, end):
    """Check all ticks through the stop and events strictly between the save and stop."""
    if replay.copper.read_result(full)["game_ms"] < end:
        raise ValueError("complete game ended before the replay")
    ticks = replay.copper.compare(full, branch, allow_drift=True, trial_end_ms=end)
    if type(ticks) is not int or ticks <= 0:
        raise ValueError("the short run did not reproduce the complete game")

    def interval(lines):
        return [line for line in replay.events(lines, after) if int(line.split()[1]) < end]

    # Older binaries could omit first-tick deposits from game.log. The
    # trace has those too. The full game can continue processing events
    # at the exact time the shorter run stops.
    original = interval(replay.log.path_lines(full / "game.log"))
    with (branch / "trace").open() as raw:
        observed = interval(line.removeprefix("debugstring ") for line in raw
                            if line.startswith("debugstring EE-AI "))
    if not original or original != observed:
        raise ValueError("orders or combat events differ from the complete game")
    return ticks


def check_fighter(lines, seat, start, fighter, target):
    """A rally has to redirect the same fighter, even after an extra draw."""
    for time, body in decisions.audit.orders(lines, seat):
        if time != start or not body.startswith("move "):
            continue
        move = decisions.paired.march.cf.play.KV(body)
        if move.get("result") == "ok" and move.get("n") == "1" and int(move["first"]) == fighter:
            break
    else:
        raise ValueError("expected a move by the original defender")
    markers = [decisions.paired.march.cf.play.KV(line) for line in lines
               if line.startswith(f"EE-AI {start} p{seat} next next.print classic_lua siege.post ")]
    if (len(markers) != 1 or int(markers[0]["id"]) != fighter or int(markers[0]["gun"]) != target
            or markers[0]["at"] != move["a"] + "," + move["b"] or markers[0]["elapsed"] != "0"):
        raise ValueError("missing or inconsistent rally marker")
    return int(markers[0]["tower"])


def rally_order(control, lines, seat, start, gun):
    """Keep a later move in the original observation window and identify the actual respondent."""
    at, _, _ = decisions.audit.first_order(*(decisions.audit.orders(log, seat) for log in (control, lines)))
    if at is None or at < start:
        raise ValueError("missing or premature change of order")
    if at > start:
        def prefix(log):
            return [line for line in replay.events(log, start - 1) if int(line.split()[1]) < at]
        if prefix(control) != prefix(lines):
            raise ValueError("the delayed rally changed the earlier fight")
    target, _ = decisions.clock([control, lines], seat, at, {})
    if target != gun:
        raise ValueError("rally against a different weapon")
    soldier = decisions.solo_order(control, seat, at, gun)
    return at, soldier, check_fighter(lines, seat, at, soldier, gun)


def evaluate(src, arms, root, full, confirm, at, start, seat, policies, counts):
    if (not policies or policies[0] != "home" or len(set(policies)) != len(policies)
            or len(set(counts)) != len(counts) or 0 not in counts or not all(0 <= n <= 10 for n in counts)
            or not set(confirm) <= set(policies) or "home" not in confirm):
        raise ValueError("expected the control, unique trials and matched draw counts")
    source = src / f"resume-{at}"
    reference = list(replay.log.path_lines(source / "game.log"))
    encounter, = [r for r in decisions.respond.orders(reference, seat) if r["ms"] == start]
    target = encounter["target"]
    fighter = decisions.solo_order(reference, seat, start, target)
    end = replay.copper.read_result(source)["game_ms"]
    if end < start + 300000:
        raise ValueError("missing five-minute observation")
    saved = json.loads((source / "verified.json").read_text())["at_ms"]
    prices = replay.counter_pressure.march.escort.exchange.prices()
    for row in replay.audit(src, arms, None, root, at, start, seat, policies, counts):
        n, policy, seed = row["count"], row["policy"], row["seed"]
        label, code = replay.module(arms, src, policy, seat, start, n)
        branch = source if policy == "home" and n == 0 else root / f"rng{label}00" / str(seed)
        lines = list(replay.log.path_lines(branch / "game.log"))
        order = respondent = tower = None
        if policy == "home":
            if decisions.solo_order(lines, seat, start, target) != fighter:
                raise ValueError("original fighter changed with the draws")
            control = lines
        elif policy == "soloWait":
            decisions.clock([control, lines], seat, start, {})
        else:
            order, respondent, tower = rally_order(control, lines, seat, start, target)
        checked = 0
        if policy in confirm:
            test = full / f"rng{label}00" / str(seed)
            replay.check_modules(src, test, seat, code)
            checked = check_history(test, branch, saved, end)
        orders = [q for q in decisions.respond.orders(lines, seat) if start <= q["ms"]]
        for seconds in (90, 300):
            stop = start + seconds * 1000
            result = replay.outcome(lines, seat, start, stop, target, prices)
            yield dict(seed=seed, seat=seat, start_ms=start, target=target, tower=tower, policy=policy,
                       rally_ms=order, rally_fighter=respondent, count=n, draws=row["draws"],
                       seconds=seconds, checked_ticks=checked,
                       **decisions.dispatches([q for q in orders if q["ms"] < stop]),
                       exchange=result["enemy_military"] - result["military"], **result,
                       **decisions.contact(lines, seat, start, stop, target, fighter),
                       **decisions.deliveries(lines, seat, start, stop))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "arms", "root", "full", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--at", required=True, type=int)
    parser.add_argument("--start", required=True, type=int)
    parser.add_argument("--seat", required=True, type=int, choices=(1, 2))
    parser.add_argument("--policies", nargs="+", required=True)
    parser.add_argument("--confirm", nargs="+", default=["home"])
    parser.add_argument("--counts", type=int, nargs="+", default=[0, 1, 5, 10])
    args = parser.parse_args()
    table = list(evaluate(args.source, args.arms, args.root, args.full, args.confirm,
                          args.at, args.start, args.seat, args.policies, args.counts))
    replay.rolls.cf.panel.write(args.output, table)
    print(len(table), "verified response windows")
