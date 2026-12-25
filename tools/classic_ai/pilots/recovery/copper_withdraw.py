"""Trace a hit escort and its gun through the minute after the first pullback."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf


def trace(lines, seat, end):
    """Collect orders and their consequences in one game."""
    events = cf.play.pressure.EVENT
    calls, moves, deaths, buildings = [], {}, {}, {}
    attacks = defaultdict(list)
    for line in lines:
        if not any(x in line for x in ("fort.withdraw ", "next.cmd move ", "combat hit ",
                                       "cp unit.death ", "cp building.lost ")):
            continue
        e = events.match(line)
        if not e or int(e[1]) >= end:
            continue
        ms, who, verb = int(e[1]), int(e[2]), e[4]
        body = e[5].partition(" |")[0].removeprefix("classic_lua ")
        d = cf.play.KV(body)
        if verb == "hit" and who in (1, 2) and int(d["owner"]) == 3-who:
            attacks[d["source"], d["victim"]].append((ms, int(d["hp"])))
        if who == 3-seat and verb == "building.lost" and d["unit"].startswith("b_guard_tower_"):
            buildings[d["id"]] = (ms, int(d["built"]), d.get("last"))
        if who != seat:
            continue
        if verb == "unit.death":
            deaths[d["id"]] = (ms, d["killer"])
        if verb == "next.cmd" and body.startswith("move ") and d["result"] == "ok":
            moves[ms, d["a"]+","+d["b"], d["n"]] = d["first"]
        if verb == "next.print" and body.startswith("fort.withdraw "):
            first = moves.pop((ms, d["at"], d["n"]), None)
            if not first:
                raise ValueError("no accepted move to the withdrawal point")
            calls.append((ms, d, first == d["hit"]))

    return calls, attacks, deaths, buildings


def outcome(state, ms, d, end):
    calls, attacks, deaths, buildings = state
    stop = min(ms + 60_000, end)
    unit, tower, gun = (d[k] for k in ("hit", "target", "gun"))
    hits = attacks[tower, unit]
    last = max((at for at, _ in hits if at <= ms), default=None)
    if last is None:
        raise ValueError("no incoming shot from the reported tower")
    counter = [(t, hp) for t, hp in attacks[gun, tower] if ms < t < stop]
    loss, killer = deaths.get(unit, (stop, None))
    gone, built, final = buildings.get(tower, (stop, None, None))
    return dict(trigger_ms=last, follow_ms=stop-ms,
                early=sum(hp for t, hp in hits if ms < t < min(ms+8000, stop)),
                later=sum(hp for t, hp in hits if ms+8000 <= t < stop),
                repeat=sum(1 for t, x, _ in calls if x["hit"] == unit and ms < t < stop),
                dead=int(ms <= loss < stop), killer=killer if ms <= loss < stop else None,
                gun_dead=int(ms <= deaths.get(gun, (stop,))[0] < stop),
                reply_ms=counter[0][0]-ms if counter else None,
                reply_damage=sum(hp for _, hp in counter),
                cleared=int(ms <= gone < stop and built),
                by_gun=int(ms <= gone < stop and built and final == gun))


def follow(lines, seat, end):
    """A print names the triggering escort. Only the first ID of a move is logged."""
    state = trace(lines, seat, end)
    for ms, d, named in state[0]:
        yield dict(ms=ms, **d, named=int(named), **outcome(state, ms, d, end))


def report(rows, roots):
    seen = set()
    for r in rows:
        key = {k: r[k] for k in ("seed", "seat", "offset", "policy")}
        index = tuple(key.values())
        if index in seen:
            raise ValueError("duplicate game")
        seen.add(index)
        if not int(r["withdrawals"]):
            continue
        path = cf.panel.folder_for(roots[0], r, roots[1])
        events = list(follow(cf.audit.LOG.path_lines(path/"game.log"), int(r["seat"]), int(r["sample_ms"])))
        if len(events) != int(r["withdrawals"]) or sum(int(d["n"]) for d in events) != int(r["withdrawn"]):
            raise ValueError(f"withdrawal count changed in {path}")
        first = set()
        for d in events:
            if d["named"] and d["hit"] not in first:
                first.add(d["hit"])
                yield key | d


def return_trip(lines, seat, group, start, end):
    """Report observed group tasks after a fallback. Samples can miss a short leg."""
    state = dict(home_ms=None, attack_ms=None, volley_ms=None)
    for line in lines:
        if f" p{seat} next next.print " not in line:
            continue
        e = cf.play.pressure.EVENT.match(line)
        if not e or not start < int(e[1]) < end:
            continue
        ms, body = int(e[1]), e[5].partition(" |")[0].removeprefix("classic_lua ")
        if body.startswith(f"group id={group} "):
            d = cf.play.KV(body)
            if d["task"] == "defend" and d["state"] == "arrived":
                state["home_ms"] = state["home_ms"] or ms
            if d["task"] == "attack":
                state["attack_ms"] = state["attack_ms"] or ms
        if body.startswith(f"fort.volley group={group} "):
            state["volley_ms"] = state["volley_ms"] or ms
    return state


def first_reform(lines, seat):
    for line in lines:
        if (f" p{seat} next next.print classic_lua fort.reform " in line
                or f" p{seat} next next.print classic_lua fort.rally " in line):
            e = cf.play.pressure.EVENT.match(line)
            return int(e[1]), cf.play.KV(e[5].partition(" |")[0])
    return None, {}


def games(rows):
    seen = set()
    pairs = iter(rows)
    for a, b in zip(pairs, pairs, strict=True):
        seat = int(b["seat"])
        key = tuple(b[k] for k in ("seed", "seat", "offset"))
        if (a["policy"] == b["policy"] or seat not in (1, 2)
                or key in seen or any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("expected paired controls and attack trials")
        seen.add(key)
        yield seat, a, b


def paired_hits(rows, roots):
    """Trace the same tower, soldier and gun before either strategy has changed the battle."""
    for seat, a, b in games(rows):
        counts = [int(r["withdrawals"]) for r in (a, b)]
        if not any(counts) and not b.get("order_ms"):
            continue
        if all(counts) or not any(counts) or not b.get("order_ms"):
            raise ValueError("compare withdrawal to the same strategy with withdrawal off")
        end = int(b["sample_ms"])
        states = []
        for r, n in zip((a, b), counts):
            path = cf.panel.folder_for(roots[0], r, roots[1])
            state = trace(cf.audit.LOG.path_lines(path/"game.log"), seat, end)
            if len(state[0]) != n:
                raise ValueError("mismatched withdrawal log")
            states.append(state)
        ms, call, named = states[counts.index(max(counts))][0][0]
        if ms != int(b["order_ms"]) or any(b.get(k) and int(b[k]) < ms for k in ("tick_ms", "opponent_ms")):
            raise ValueError("the first change must be an individual withdrawal")
        unit, tower, gun = (call[k] for k in ("hit", "target", "gun"))
        before = [[h for h in s[1][tower, unit] if h[0] <= ms] for s in states]
        if not before[0] or before[0] != before[1]:
            raise ValueError("expected the same incoming tower fire")
        for r, state in zip((a, b), states):
            _, hits, losses, buildings = state
            if (any(i in losses and losses[i][0] < ms for i in (unit, gun))
                    or tower in buildings and buildings[tower][0] < ms):
                raise ValueError("participant missing at the first withdrawal")
            stop = min(end, ms + 60_000)
            damage = sum(hp for (_, victim), events in hits.items() if victim == unit
                         for at, hp in events if ms < at < stop)
            yield dict(seed=r["seed"], seat=seat, offset=r["offset"], policy=r["policy"],
                       ms=ms, group=call["group"], gun=gun, hit=unit, target=tower,
                       ordered=int(bool(state[0])), named=int(named), incoming=before[0][-1][1],
                       all_damage=damage, **outcome(state, ms, call, end))


def paired_reforms(rows, roots):
    """Use only the first decision in each affected pair. Later engagements can differ."""
    prices = cf.escort.exchange.prices()
    for seat, a, b in games(rows):
        logs = [list(cf.audit.LOG.path_lines(cf.panel.folder_for(roots[0], r, roots[1])/"game.log"))
                for r in (a, b)]
        ms, call = first_reform(logs[1], seat)
        if not ms and not b.get("order_ms"):
            continue
        if (not ms or not b.get("order_ms") or int(b["order_ms"]) != ms or first_reform(logs[0], seat)[0]
                or any(b.get(k) and int(b[k]) < ms for k in ("tick_ms", "opponent_ms"))):
            raise ValueError("the first change must be a group withdrawal")
        group, gun = int(call["group"]), int(call["gun"])
        # A 1,026 ms strategy step can miss a 1,000 ms roster window.
        # Allow one missed sample only with the exact same soldiers
        # confirmed at the next control snapshot.
        rosters = [cf.escort.regular_roster(lines, seat, group, gun, ms, max_age_ms=61000) for lines in logs]
        if rosters[0] != rosters[1]:
            raise ValueError("the same soldiers must be present before the retreat")
        if ms-rosters[0][0] > 45000:
            stamp = next((int(line.split()[1]) for line in logs[0]
                          if f" p{seat} next next.print group id={group} " in line
                          and ms < int(line.split()[1]) <= ms+16000), None)
            if not stamp:
                raise ValueError("missing next control roster")
            check = cf.escort.regular_roster(logs[0], seat, group, gun, stamp+1, max_age_ms=1)
            if check[1] != rosters[0][1]:
                raise ValueError("control did not confirm the older roster")
        end = min(int(b["sample_ms"]), ms+600_000)
        if end <= ms:
            continue
        for row, lines in zip((a, b), logs):
            yield dict(seed=b["seed"], offset=b["offset"], policy=row["policy"], follow_ms=end-ms,
                       target=call["target"], foes=call["foes"], guards=call["towers"],
                       **return_trip(lines, seat, group, ms, end),
                       **cf.escort.field(lines, seat, group, gun, ms, end, prices, rosters[0]))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", nargs=2, type=Path)
    p.add_argument("scores", type=Path, help="matched pairs from copper_counterfire.py")
    p.add_argument("output", type=Path)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--reforms", action="store_true", help="follow both attack groups at the first retreat")
    mode.add_argument("--paired", action="store_true", help="trace the first soldier in each affected pair")
    args = p.parse_args()
    with args.scores.open(newline="") as source:
        measure = paired_reforms if args.reforms else paired_hits if args.paired else report
        selected = list(measure(csv.DictReader(source), args.root))
    cf.panel.write(args.output, selected)
    print(len(selected), "party windows" if args.reforms else "paired escorts" if args.paired else "named escorts")
