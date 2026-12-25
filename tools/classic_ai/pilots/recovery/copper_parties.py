"""Verify the town observer and follow the assignments of pool raids and pushes."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_batteries as b

cf = b.cf


def xy(s):
    x, y = s.split(",")
    return int(x), int(y)


def parties(lines, seat, end):
    """Use the first assigned location, not an opponent's town printed at launch."""
    lines = list(lines)
    parties, goals, active, changes = {}, {}, {}, {}
    pending, members, group, accepted = None, [], None, None
    events = []
    plan = []
    for line in lines:
        if f" p{seat} next next.print " not in line:
            continue
        e = cf.play.pressure.EVENT.match(line)
        if not e:
            raise ValueError("invalid order")
        ms = int(e[1])
        body = e[5].partition(" |")[0].removeprefix("classic_lua ")
        d = cf.play.KV(body)
        if body.startswith("fort.intent "):
            plan.append(dict(ms=ms, **d))
        if body.startswith("fort.detail "):
            if pending or d["kind"] not in ("raid", "push"):
                raise ValueError("overlapping dispatches")
            pending, group, members, accepted = (ms, d), None, [], None
        elif body.startswith(("party.sent ", "push.sent ")) and pending:
            a, fields = pending
            tag = "party" if fields["kind"] == "raid" else "push"
            if (a != ms or not body.startswith(tag+".sent ") or accepted is not None and accepted != int(d["n"])
                    or group and group != d["id"]):
                raise ValueError("inconsistent roster")
            group = d["id"]
            accepted = int(d["n"])
            members += d["members"].split(",")
        elif pending and body.startswith(("army.raid sent=", "army.push sent=")):
            a, fields = pending
            kind = fields["kind"]
            n = int(fields["n"])
            if (a != ms or not body.startswith("army."+kind+" sent=") or int(d["sent"]) != n
                    or not group or group in parties or not accepted or accepted > n
                    or any(not uid.isdecimal() for uid in members)
                    or len(set(members)) != accepted or len(members) != accepted
                    or int(fields["guns"]) > int(fields["free"]) or n > int(fields["total"])):
                raise ValueError("unmatched assignment")
            if kind in active:
                raise ValueError("two simultaneous groups of one kind")
            fields["accepted"] = accepted
            active[kind] = group
            parties[group] = (ms, fields, set(members), min(ms+300000, end+1))
            goals[group] = [(ms, xy(d["at"]))] if kind == "push" else []
            changes[group] = []
            pending = None
        elif body.startswith("group next ") and d["id"] in parties and d["task"] in ("raid", "push"):
            goals[d["id"]].append((ms, xy(d["to"])))
        elif body.startswith(("party.swap ", "push.swap ")) and d["id"] in parties:
            changes[d["id"]].append((ms, d["old"], d["new"]))
        elif body.startswith(("army.raid done ", "army.push back ", "army.push done ")):
            kind = "raid" if body.startswith("army.raid") else "push"
            k = active.pop(kind, None)
            if k:
                t, fields, units, clip = parties[k]
                parties[k] = (t, fields, units, min(ms, clip))
    if pending:
        raise ValueError("missing dispatch")
    for ms, player, verb, _, d in b.march.escort.events(lines, end+1):
        if (verb == "hit" and int(d["owner"]) != player or
            verb == "unit.death" and player == seat):
            events.append((ms, player, verb, d))
    rows = []
    for k, (ms, fields, roster, stop) in parties.items():
        x, y = xy(fields.pop("at"))
        def near(u, v):
            return x >= 0 and y >= 0 and (x-u)**2+(y-v)**2 <= 144
        dest = [v for t, v in goals[k] if t < stop]
        counts, paid = Counter(), set(roster)
        for t, old, new in changes[k]:
            if t < stop:
                if old not in paid or new in paid:
                    raise ValueError("unknown or repeated replacement")
                paid.add(new)
        for t, owner, verb, d in events:
            if t < ms or t >= stop:
                continue
            if verb == "unit.death" and d["id"] in paid:
                counts["dead"] += 1
                counts["tower"] += ":b_guard_tower_" in d["killer"]
            elif verb == "hit" and owner == seat and d["source"] in paid:
                counts["dealt"] += int(d["hp"])
                if near(int(d["x"]), int(d["y"])):
                    counts["town"] += int(d["hp"])
        rows.append(dict(ms=ms, group=k, observed=stop-ms, **fields, x=x, y=y, orders=len(dest),
                         first_x=dest[0][0] if dest else None, first_y=dest[0][1] if dest else None,
                         first_inside=int(bool(dest and near(*dest[0]))), inside=int(any(near(*v) for v in dest)),
                         dealt=counts["dealt"], town=counts["town"], dead=counts["dead"], by_tower=counts["tower"]))
    return rows, plan


def corrections(original, trial, seat, groups):
    """Verify the specific diagnostic differences in the corrected replay."""
    departures = {g["ms"]: g for g in groups if int(g["n"]) != g["accepted"]}
    if len(departures) > 1 or any(g["kind"] != "raid" for g in departures.values()):
        raise ValueError("check more than one adjustment separately")
    sent = losses = 0
    pool = None
    for old, new in zip(original, trial, strict=True):
        if old == new:
            continue
        match = cf.play.pressure.EVENT.match(old)
        if not match or f" p{seat} next next.print " not in old or not departures:
            raise ValueError("unexpected change outside the adjusted party")
        ms = int(match[1])
        start, g = next(iter(departures.items()))
        delta = int(g["n"]) - g["accepted"]
        body = match[5].removeprefix("classic_lua ")
        d = cf.play.KV(body)
        if body.startswith(("army.raid sent=", "army.raid done ")):
            if (int(d["sent"]) != int(g["n"]) or (sent == 0 and ms != start)
                    or (sent == 1 and ms <= start) or body.startswith("army.raid done ") != bool(sent)
                    or re.sub(r" sent=\d+", f' sent={g["accepted"]}', old, count=1) != new):
                raise ValueError("unexpected change to reported departure")
            sent += 1
        elif body.startswith(("group id=", "group gone ")) and sent:
            if d["id"] == g["group"]:
                expected = int(d["lost"]) - delta
            else:
                if d["task"] != "defend" or pool not in (None, d["id"]):
                    raise ValueError("unexpected loss outside the reserve")
                pool = d["id"]
                expected = int(d["lost"]) + delta
            if expected < 0 or re.sub(r" lost=\d+", f" lost={expected}", old, count=1) != new:
                raise ValueError("unexpected group state change")
            losses += 1
        else:
            raise ValueError("unexpected event difference")
    if sent != 2 * len(departures):
        raise ValueError("missing changes to the dispatch or return")
    return dict(corrected=len(departures), sent_lines=sent, loss_lines=losses)


def smaller_raid(original, trial, seat, groups, change):
    """Check the separate case where keeping a live guard changes an actual order."""
    ms = change["order_ms"]
    if (not ms or change["tick_ms"] is None or change["tick_ms"] < ms
            or (change["opponent_ms"] is not None and change["opponent_ms"] < ms)):
        raise ValueError("world or opponent changed before the muster")
    g, = [g for g in groups if g["ms"] == ms and g["kind"] == "raid"]
    before = g["accepted"]
    after = before-1
    if before != int(g["n"]) or int(g["total"]) != before+2:
        raise ValueError("unexpected guard size")
    for old, new in zip(original, trial, strict=True):
        if old != new:
            break
    else:
        raise ValueError("missing raid change")
    marker = f"EE-AI {ms} p{seat} next next.cmd move "
    if (not old.startswith(marker) or not new.startswith(marker) or f" n={before} " not in old
            or " result=ok " not in old
            or re.sub(r" ids=\w+", "", old).replace(f" n={before} ", f" n={after} ") !=
            re.sub(r" ids=\w+", "", new) or f" n={after} " not in new):
        raise ValueError("unexpected first order")
    def departing(lines, n):
        members = []
        for line in lines:
            if not line.startswith(f"EE-AI {ms} p{seat} "):
                break
            d = cf.play.KV(line)
            if " party.sent " in line and d["id"] == g["group"] and int(d["n"]) == n:
                members.extend(d["members"].split(","))
            elif " army.raid sent=" in line and int(d["sent"]) == n and len(set(members)) == len(members) == n:
                return members
        raise ValueError("missing amended raid")
    if departing(original, before)[:-1] != departing(trial, after):
        raise ValueError("unexpected change in membership")
    return dict(corrected=0, sent_lines=0, loss_lines=0, changed_ms=ms, before=before, after=after)


def panel(roots, selection, observer, corrected=None):
    loaded, seen = {1: {}, 2: {}}, set()
    modules = cf.BASELINES["receipt"]
    for game in selection:
        key = seed, seat, offset = tuple(int(game[k]) for k in ("seed", "seat", "offset"))
        if key in seen or seat not in loaded or observer == "receipt":
            raise ValueError("duplicate game or invalid seat or observer")
        seen.add(key)
        runs = [cf.audit.load(roots[seat-1], seed, name, modules, offset, loaded[seat], keep_openings=True)
                for name in ("receipt", observer)]
        if any(g.seat != seat or g.seconds != 9000 for g in runs):
            raise ValueError("different seat or duration")
        cf.check_reference(modules[1:], *(cf.audit.verified_modules(g.path/"scripts", seat) for g in runs))
        original, marked = (g.path for g in runs)
        ticks = b.march.escort.duel.copper.compare(original, marked)
        lines = list(cf.audit.LOG.path_lines(marked/"game.log"))
        marker = f" p{seat} next next.print classic_lua fort.intent "
        events = b.observe(cf.audit.LOG.path_lines(original/"game.log"),
                           (line for line in lines if marker not in line), seat, "fort.detail")
        end = max(int(e[1]) for line in lines if (e := cf.play.pressure.EVENT.match(line)))
        groups, plans = parties(lines, seat, end)
        stats = dict(ticks=ticks, events=events, groups=len(groups), plans=len(plans))
        if corrected:
            run = cf.audit.load(roots[seat-1], seed, corrected, modules, offset, loaded[seat], keep_openings=True)
            if run.seat != seat or run.seconds != 9000:
                raise ValueError("wrong seat or duration for the adjustment")
            cf.check_reference(modules[1:], *(cf.audit.verified_modules(d/"scripts", seat)
                                             for d in (original, run.path)))
            change = cf.audit.compare(run, runs[0])
            streams = [iter(cf.audit.LOG.path_lines(d/"game.log")) for d in (original, run.path)]
            if change["order_ms"] is None:
                b.march.escort.duel.copper.compare(original, run.path)
                stats.update(corrections(*streams, seat, groups))
            else:
                stats.update(smaller_raid(*streams, seat, groups, change))
        yield dict(seed=seed, seat=seat, offset=offset), stats, groups, plans


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("roots", type=Path, nargs=2)
    p.add_argument("selection", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--observer", default="townWatch")
    p.add_argument("--corrected")
    args = p.parse_args()
    games, parties, plans = [], [], []
    with args.selection.open(newline="") as source:
        for key, game, rows, strategy in panel(args.roots, csv.DictReader(source), args.observer, args.corrected):
            games.append(key | game)
            parties.extend(key | r for r in rows)
            plans.extend(key | r for r in strategy)
    if not games or not parties or not plans:
        p.error("need games, parties and attack orders")
    cf.panel.write(args.out, games)
    cf.panel.write(args.out.with_suffix(".parties.csv"), parties)
    cf.panel.write(args.out.with_suffix(".plans.csv"), plans)
    print(len(games), "matched games,", len(parties), "parties,", len(plans), "plans")


if __name__ == "__main__":
    main()
