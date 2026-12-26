"""Trace overlapping withdrawal orders when a second tower fires at a teammate."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_withdraw as retreat
import crossing_orders as orders


def switches(state, stop):
    """Two accepted orders on one battery, to different escorts, less than eight seconds apart."""
    calls, _, deaths, _ = state
    previous = {}
    seen = set()
    for ms, hit, named in calls:
        group = hit["group"]
        older = previous.get(group)
        previous[group] = ms, hit, named
        if older is None:
            continue
        start, prior, first = older
        if not 0 <= ms - start < 8000 or prior["gun"] != hit["gun"] or prior["target"] == hit["target"]:
            continue
        unit = prior["hit"]
        died, killer = deaths.get(unit, (stop, None))
        if unit == hit["hit"] or died <= ms:
            continue
        yield dict(group=int(group), gun=hit["gun"], first_ms=start, second_ms=ms,
                   first_tower=prior["target"], second_tower=hit["target"],
                   first_escort=unit, second_escort=hit["hit"], named=int(first and named),
                   first_for_escort=int(unit not in seen), observed_ms=min(30000, stop-ms),
                   dead=int(died < min(stop, ms + 30000)), killer=killer if died < min(stop, ms + 30000) else None)
        seen.add(unit)


def exposures(roots, rows):
    for seat, base, _ in retreat.games(rows):
        seed, stop = int(base["seed"]), int(base["sample_ms"])
        p = retreat.cf.panel.folder_for(roots[0], base, roots[1])
        state = retreat.trace(retreat.cf.audit.LOG.path_lines(p/"game.log"), seat, stop)
        for case in switches(state, stop):
            yield dict(seed=seed, seat=seat, policy=base["policy"], **case)


def contact(states, at, allow_single=False):
    # Orders can first differ on the following target selection.
    # Look for both receipts while the first withdrawal was active.
    options = {}
    for state in states:
        for case in switches(state, at+1):
            if case["first_ms"] + 8000 <= at or case["second_ms"] > at:
                continue
            key = (case["group"], case["gun"], case["first_ms"], case["first_escort"], case["first_tower"])
            if case["first_ms"] == case["second_ms"]:
                # With simultaneous hits, only the new policy may print
                # both moves. Distinguish these from interrupted retreats.
                case["simultaneous"] = 1
            else:
                case["simultaneous"] = 0
            options[key] = case
    if not options and allow_single:
        # A hit can protect a soldier who is already returning, without
        # issuing another move. Attribute only the observed order and
        # never include a one-receipt comparison in the switch count.
        lone = {(int(d["group"]), d["gun"], ms, d["hit"], d["target"])
                for calls, _, deaths, _ in states for ms, d, named in calls
                if named and ms <= at < ms + 8000 and deaths.get(d["hit"], (at + 1,))[0] > at}
        if len(lone) == 1:
            group, gun, start, escort, tower = lone.pop()
            return dict(group=group, gun=gun, first_ms=start, first_escort=escort, first_tower=tower,
                        second_ms=None, second_escort=None, second_tower=None, simultaneous=None, named=1)
    if not options or len({k[:2] for k in options}) != 1:
        raise ValueError("expected withdrawals from two towers on one battery")
    return max(options.values(), key=lambda case: (case["second_ms"], case["first_ms"]))


def following(state, event, at, end, ids):
    _, attacks, deaths, buildings = state
    target, soldier, gun = event["first_tower"], event["first_escort"], event["gun"]
    def identity(uid):
        return [v for v in ids if ids[v] == ids[uid]]

    dead, killer = min((deaths[uid] for uid in identity(soldier) if uid in deaths), default=(end, None))
    if dead < at:
        raise ValueError("escort died before the decision")
    shots = (shot for uid in identity(soldier) for shot in attacks.get((target, uid), ()))
    return dict(first_dead=int(dead < end), first_killer=killer if dead < end else None,
                first_damage=sum(hp for ms, hp in shots if at <= ms < end),
                lead_dead=int(any(deaths.get(uid, (end,))[0] < end for uid in identity(gun))),
                first_down=int(at <= buildings.get(target, (end,))[0] < end))


def roster(lines, seat, group, at, stop):
    """Use the departure list. Party reports omit types, so charge losses from actual deaths."""
    party = None
    role = None
    swaps = []
    tags = (" party.sent ", " push.sent ", " party.swap ", " push.swap ", " army.swap ")
    records = (line for line in lines if any(k in line for k in tags))
    for line in records:
        e = retreat.cf.play.pressure.EVENT.match(line)
        if not e or int(e[1]) >= stop or int(e[2]) != seat or e[4] != "next.print":
            continue
        ms = int(e[1])
        body = e[5].partition(" |")[0].removeprefix("classic_lua ")
        d = retreat.cf.play.KV(body)
        if d.get("id") != str(group):
            continue
        kind = body.split(".", 1)[0]
        if body.startswith(("party.sent ", "push.sent ")):
            if ms >= at or (role and kind != role):
                raise ValueError("invalid party departure")
            party = party or retreat.cf.play.raid_parties.Party(ms, d, "")
            party.add(ms, d)
            role = kind
        elif body.startswith(("party.swap ", "push.swap ", "army.swap ")):
            swaps.append((ms, kind, d["old"], d["new"]))
    if party:
        if len(party.members) != party.expected:
            raise ValueError("missing raid members")
        start, members = party.at, party.members
    else:
        start, members = orders.departure(lines, seat, group, at)
        role = "army"

    # Attribute a projectile under an old ID even after an upgrade.
    # No gun counts are inferred from the untyped party lists.
    active = set(members)
    ids = {v: v for v in members}
    prior = dict(ids)
    for ms, kind, old, new in swaps:
        if ms < start or kind != role or old not in ids:
            continue
        if old not in active or new in ids or not new.isdecimal() or not int(new):
            raise ValueError("bad unit upgrade")
        active.remove(old)
        active.add(new)
        ids[new] = ids[old]
        if ms <= at:
            prior[new] = ids[old]
    return (role, start, len(members), prior), ids


def outcomes(lines, seat, at, stop, event, prices, seconds):
    dispatch, ids = roster(lines, seat, event["group"], at, stop)
    kind, start, size, prior = dispatch
    if any(event[k] is not None and event[k] not in prior for k in ("gun", "first_escort", "second_escort")):
        raise ValueError("gun or escort missing from the dispatch")
    def fight(units, end):
        # Only membership, kills, losses and damage are used. A raid lacks type data.
        return orders.march.fight(lines, seat, dict.fromkeys(units), start, end, prices)
    before = fight(prior, at)
    fields = ("dealt", "taken", "buildings", "towers", "by_tower", "citizens", "dead", "lost", "killed", "exchange")
    data = []
    for duration in seconds:
        end = min(at + duration * 1000, stop)
        after = fight(ids, end)
        data.append(dict(group=event["group"], role=kind, start_ms=start, size=size, seconds=duration,
                         observed_ms=end-at, **{k: after[k]-before[k] for k in fields}))
    return (dispatch, before), data, ids


def score(roots, rows, seconds=(30, 60, 300)):
    prices = retreat.cf.escort.exchange.prices()
    for key, cases in orders.assault.decisions(rows):
        seed, seat, at, count = key
        logs = [orders.assault.draw_lines(roots, key, case) for case in cases]
        audit = retreat.cf.audit
        changed = audit.first_order(*(audit.orders(lines, seat) for lines in logs))
        if changed != (at, cases[1].get("original", changed[1]), cases[1].get("changed", changed[2])):
            raise ValueError("orders differ from the verified comparison")
        stop = int(cases[0]["sample_ms"])
        states = [retreat.trace(lines, seat, stop) for lines in logs]
        event = contact(states, at, allow_single=True)
        before, results, rosters = zip(*(outcomes(lines, seat, at, stop, event, prices, seconds)
                                        for lines in logs))
        if before[0] != before[1]:
            raise ValueError("different combat before the decision")
        if event["second_ms"] is None:
            prior = before[0][0][3]
            if not any(retreat.cf.play.KV(cmd)["first"] in prior for cmd in changed[1:]
                       if cmd.startswith(("attack ", "move ")) and "result=ok" in cmd.split()):
                raise ValueError("no changed order from the withdrawing group")
        for pair in zip(*results, strict=True):
            for case, row, state, ids in zip(cases, pair, states, rosters, strict=True):
                event_keys = ("gun", "first_ms", "second_ms", "first_tower", "second_tower",
                              "first_escort", "second_escort", "simultaneous", "named")
                yield dict(seed=seed, seat=seat, order_ms=at, count=count, draws=case["draws"],
                           policy=case["policy"], **{k: event[k] for k in event_keys}, **row,
                           **following(state, event, at, at+row["observed_ms"], ids))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("comparison", type=Path)
    parser.add_argument("roots", nargs=2, type=Path)
    parser.add_argument("--exposures", action="store_true", help="report all switches in the control logs")
    args = parser.parse_args()
    with args.comparison.open() as f:
        reader = exposures if args.exposures else score
        table = list(reader(args.roots, list(csv.DictReader(f))))
    if not table:
        parser.error("no observed changes")
    writer = csv.DictWriter(sys.stdout, table[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(table)
