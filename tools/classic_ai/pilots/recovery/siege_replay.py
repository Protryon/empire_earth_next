"""Compare direct siege responses on a verified local_duel checkpoint."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2)]
import copper
import counter_pressure
import decision_rolls as rolls
import local_duel
import siege_members

log = siege_members.log
MODULE, HOOK = rolls.HOOKS["siege"]
EVENTS = frozenset(("next.cmd", "next.print", "hit", "deposit", "unit.death", "building.lost"))


def module(arms, src, policy, seat, start, count, *, decision="siege"):
    if not policy.isalnum() or not policy.isascii():
        raise ValueError("invalid policy name")
    directory = arms / f"rng{policy}00"
    if not directory.is_dir():
        raise ValueError("unknown policy")
    name, hook = rolls.HOOKS[decision]
    file = directory / name
    contents = file.read_bytes() if file.is_file() else rolls.source(src, seat, name)
    if count:
        return f"{policy}At{start}R{count}", rolls.alter(contents, hook, start, count)
    return policy, contents


def prepare(arms, src, policy, seat, start, count, *, decision="siege"):
    """Use the same policy directory for the replay and its full-game check."""
    arm, contents = module(arms, src, policy, seat, start, count, decision=decision)
    name, _ = rolls.HOOKS[decision]
    data = {name: contents}
    # A full game needs the control's other overlays too, such as the
    # Copper marker. Only the selected script may change after loading.
    for path in (arms / f"rng{policy}00").glob("*.lua"):
        if path.name != name:
            data[path.name] = path.read_bytes()
            if data[path.name] != rolls.source(src, seat, path.name):
                raise ValueError(f"unexpected change in {path.name}")
    rolls.write_arm(arms, arm, data)


def events(lines, after):
    # Incident numbers and periodic diagnostics start again on load.
    # Keep commands, script messages, combat hits and payments exactly.
    return [line for line in lines if (m := siege_members.worker_orders.EVENT.match(line))
            and int(m[1]) > after and m[4] in EVENTS]


def branch(lines, control, seat, start, count):
    tag = f"EE-AI {start} p{seat} next next.print classic_lua {rolls.TAG} "
    draws = []
    for i, line in enumerate(lines):
        if f" classic_lua {rolls.TAG} " not in line:
            continue
        if not line.startswith(tag) or not count or draws or lines[:i] != control[:i]:
            raise ValueError("unexpected decision marker or earlier change")
        draws = [int(x) for x in log.kv(line)["draws"].split(",")]
    if len(draws) != count:
        raise ValueError("missing or wrong draw count")

    def prefix(records):
        return [line for line in records if int(line.split()[1]) < start]
    if prefix(lines) != prefix(control):
        raise ValueError("changed before the selected response")
    return tuple(draws)


def outcome(lines, seat, start, end, gun, prices):
    costs = counter_pressure.engagement(lines, seat, start, end, prices)
    calls = [r for r in siege_members.counter_orders.orders(lines, seat)
             if start <= r["ms"] < end and r["target"] == gun]
    sites, killers = [], Counter()
    death = first = None
    hit = dealt = lost = 0
    for t, who, verb, _, data in counter_pressure.march.escort.events(lines, end):
        if t < start:
            continue
        if verb == "hit":
            if who == seat and int(data["victim"]) == gun:
                lost += int(data["hp"])
                if first is None:
                    first = t-start
            if who != seat and int(data["source"]) == gun and int(data["owner"]) == seat:
                hit += 1
                dealt += int(data["hp"])
        elif verb == "unit.death" and int(data["id"]) == gun:
            if who == seat or death is not None:
                raise ValueError("unexpected target death")
            death = t-start
        elif who == seat:
            if verb == "next.death" and data["unit"] == "citizen":
                killers[data["killer"].split(":")[1]] += 1
            if verb == "building.lost" and data["built"] == "1":
                sites.append(data["unit"])
    if len(sites) != costs["sites"] or sum(killers.values()) != costs["citizens"]:
        raise ValueError("loss detail mismatch")
    return dict(first_new=calls[0]["accepted"] if calls else 0, calls=len(calls),
                sent=sum(c["accepted"] for c in calls), first_hit_ms=first,
                target_damage=lost, incoming_hits=hit, incoming_damage=dealt, killed_ms=death,
                sites_lost="/".join(sites), killers="/".join(f"{k}:{killers[k]}" for k in sorted(killers)),
                **{k: costs[k] for k in ("citizens", "military", "sites", "towers", "boats", "guns",
                                         "enemy_military", "enemy_guns", "enemy_sites", "enemy_citizens")})


def check_modules(src, run, seat, code, *, decision="siege"):
    for player in (1, 2):
        expected = rolls.cf.audit.verified_modules(src / "scripts", player)
        if player == seat:
            expected[rolls.HOOKS[decision][0]] = sha256(code).hexdigest()
        if rolls.cf.audit.verified_modules(run / "scripts", player) != expected:
            raise ValueError("unexpected script change")


def audit(src, arms, full, root, at, start, seat, policies, counts):
    record = src/f"resume-{at}"
    verified = json.loads((record/"verified.json").read_text())
    after = verified["at_ms"]
    ticks = copper.compare(src, record)
    if verified != local_duel.checkpoint_record(src, record, src/f"checkpoint-{at}.sav", after, ticks):
        raise ValueError("invalid checkpoint")
    seed, = json.loads((src/"config.json").read_text())["seeds"]
    end = copper.read_result(record)["game_ms"]
    if not at <= after < start < end:
        raise ValueError("response outside the verified window")
    original = list(log.path_lines(record/"game.log"))
    target, = [r["target"] for r in siege_members.counter_orders.orders(original, seat) if r["ms"] == start]
    prices = counter_pressure.march.escort.exchange.prices()
    base = events(original, after)
    for n in counts:
        matching = None
        for policy in policies:
            arm, code = module(arms, src, policy, seat, start, n)
            run = root/f"rng{arm}00"/str(seed)
            if policy == policies[0] and not n:
                if rolls.source(src, seat, MODULE) != code:
                    raise ValueError("baseline mismatch")
                run = record
            else:
                info = json.loads((run/"config.json").read_text())
                if info["checkpoint"] != verified or info["candidate_seat"] != seat:
                    raise ValueError("different initial state or seat")
                check_modules(src, run, seat, code)
                copper.compare(src, run, allow_drift=True)
            report = copper.read_result(run)
            if report["game_ms"] != end:
                raise ValueError("unequal observation period")
            raw = list(log.path_lines(run/"game.log"))
            rows = events(raw, after)
            draws = branch(rows, base, seat, start, n)
            if matching is not None and matching != draws:
                raise ValueError("unmatched draws")
            matching = draws
            checked = 0
            if not n and full is not None:
                other = full / f"rng{arm}00" / str(seed)
                if not other.is_dir():
                    raise ValueError(f"missing full reference for {arm}")
                check_modules(src, other, seat, code)
                checked = copper.compare(other, run)
                if rows != events(log.path_lines(other/"game.log"), after):
                    raise ValueError("full game and replay have different orders or hits")
            yield dict(seed=seed, seat=seat, start_ms=start, end_ms=end, target=target, policy=policy, count=n,
                       draws="/".join(map(str, draws)), full_ticks=checked) | outcome(raw, seat, start, end, target, prices)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("arms", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("--at", type=int, required=True)
    parser.add_argument("--start", type=int, required=True)
    parser.add_argument("--seat", type=int, choices=(1, 2), required=True)
    parser.add_argument("--policies", nargs="+", required=True, help="control followed by each comparison")
    parser.add_argument("--counts", type=int, nargs="+", default=[0, 1, 5, 10])
    parser.add_argument("--full", type=Path, help="bank to check the unmodified draw sequence against")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", action="store_true")
    mode.add_argument("--score", type=Path)
    args = parser.parse_args()
    if (min(args.counts) != 0 or len(set(args.counts)) != len(args.counts)
            or len(set(args.policies)) != len(args.policies) or len(args.policies) < 2):
        parser.error("need distinct policies and counts including zero")
    if args.prepare:
        for label in args.policies:
            for n in args.counts:
                if n:
                    prepare(args.arms, args.source, label, args.seat, args.start, n)
        return
    series = list(audit(args.source, args.arms, args.full, args.root, args.at, args.start,
                        args.seat, args.policies, args.counts))
    rolls.cf.panel.write(args.score, series)
    print(len(series), "outcomes,", sum(bool(r["full_ticks"]) for r in series), "full games verified")


if __name__ == "__main__":
    main()
