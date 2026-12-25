"""Trace a hit escort and its gun through the minute after the first pullback."""
import argparse
from collections import defaultdict
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf


def trace(lines, seat, end, marker="fort.withdraw "):
    """Collect orders and their consequences in one game."""
    events = cf.play.pressure.EVENT
    calls, moves, deaths, buildings = [], {}, {}, {}
    attacks = defaultdict(list)
    identify = marker == "fort.estimate "
    labels = defaultdict(set)
    for line in lines:
        if not (identify and "fort.volley " in line) and not any(
                x in line for x in (marker, "next.cmd move ", "combat hit ", "cp unit.death ", "cp building.lost ")):
            continue
        e = events.match(line)
        if not e or int(e[1]) >= end:
            continue
        ms, who, verb = int(e[1]), int(e[2]), e[4]
        body = e[5].partition(" |")[0].removeprefix("classic_lua ")
        d = cf.play.KV(body)
        if identify:
            if verb in ("unit.death", "building.lost"):
                labels[d["id"]].add(d["unit"])
                if who == seat and d.get("last") and d.get("killer", "").startswith(f"{3-seat}:"):
                    labels[d["last"]].add(d["killer"].split(":")[1])
            elif who == seat and body.startswith("fort.volley "):
                labels[d["target"]].add(d["type"])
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
        if verb == "next.print" and body.startswith(marker):
            first = moves.pop((ms, d["at"], d["n"]), None)
            if not first:
                raise ValueError("no accepted move to the withdrawal point")
            calls.append((ms, d, first == d["hit"]))

    if identify:
        for _, d, _ in calls:
            result = attribution(attacks, d)
            names = labels.get(result["sources"], ())
            d["shooter"] = next(iter(names)) if len(names) == 1 else None
            d["impact"] = sum(hp for src in result["sources"].split(",")
                              for t, hp in attacks.get((src, d["hit"]), ()) if t == int(d["hit_ms"]))
    return calls, attacks, deaths, buildings


def attribution(attacks, d):
    """Use the combat log after play to check a guess made through fog."""
    at = int(d["hit_ms"])
    sources = sorted({source for (source, unit), strikes in attacks.items()
                      if unit == d["hit"] and any(t == at for t, _ in strikes)})
    return dict(sources=",".join(sources), candidates=len(sources),
                correct=int(sources == [d["target"]]))


def outcome(state, ms, d, end, kind="withdraw"):
    calls, attacks, deaths, buildings = state
    stop = min(ms + 60_000, end)
    unit, tower, gun = (d[k] for k in ("hit", "target", "gun"))
    hits = attacks[tower, unit]
    last = max((at for at, _ in hits if at <= ms), default=None)
    if last is None and kind not in ("estimate", "preempt"):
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
                by_gun=int(ms <= gone < stop and built and final == gun)) | (
                    attribution(attacks, d) if kind == "estimate" else {})


def follow(lines, seat, end, kind="withdraw"):
    """A print names the triggering escort. Only the first ID of a move is logged."""
    state = trace(lines, seat, end, f"fort.{kind} ")
    for ms, d, named in state[0]:
        yield dict(ms=ms, **d, named=int(named), **outcome(state, ms, d, end, kind))


def report(rows, roots, kind="withdraw"):
    seen = set()
    for r in rows:
        key = {k: r[k] for k in ("seed", "seat", "offset", "policy")}
        index = tuple(key.values())
        if index in seen:
            raise ValueError("duplicate game")
        seen.add(index)
        if kind == "withdraw" and not int(r["withdrawals"]):
            continue
        path = cf.panel.folder_for(roots[0], r, roots[1])
        events = list(follow(cf.audit.LOG.path_lines(path/"game.log"), int(r["seat"]), int(r["sample_ms"]), kind))
        if kind == "withdraw" and (len(events) != int(r["withdrawals"])
                                   or sum(int(d["n"]) for d in events) != int(r["withdrawn"])):
            raise ValueError(f"withdrawal count changed in {path}")
        first = set()
        for d in events:
            if kind != "withdraw" and (not d["named"] or d["n"] != "1"):
                raise ValueError("expected one named soldier")
            if d["named"] and (kind == "estimate" or d["hit"] not in first):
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


def casualties(lines, seat, end):
    for ms, who, verb, _, d in cf.escort.events(lines, end):
        if (who == seat and verb in ("unit.death", "next.death") and d["unit"] != "pathpoint"
                and d["killer"].startswith(f"{3-seat}:b_guard_tower_")):
            yield dict(ms=ms, victim=d["id"], unit=d["unit"], killer=d["killer"], tower=d.get("last"),
                       worker=int(d["unit"] in cf.play.pressure.CITIZENS))


def tower_deaths(rows, roots):
    """Separate immediate losses from the later fights in a diverging pair."""
    for seat, a, b in games(rows):
        if not b.get("order_ms"):
            if any(a[k] != b[k] for k in ("fallen", "fallen_workers")):
                raise ValueError("tower losses differ without a changed order")
            continue
        start, end = int(b["order_ms"]), int(b["sample_ms"])
        prefix = None
        for r in (a, b):
            path = cf.panel.folder_for(roots[0], r, roots[1])
            lost = list(casualties(cf.audit.LOG.path_lines(path/"game.log"), seat, end))
            if len(lost) != int(r["fallen"]) or sum(x["worker"] for x in lost) != int(r["fallen_workers"]):
                raise ValueError("unexpected casualties in the combat sample")
            early = [x for x in lost if x["ms"] < start]
            if prefix is not None and early != prefix:
                raise ValueError("different tower casualties before the change")
            prefix = early
            for loss in lost:
                age = loss["ms"]-start
                if age < 0:
                    continue
                band = next((str(s) for s in (60, 180, 600) if age < 1000*s), "later")
                yield dict(seed=r["seed"], seat=seat, offset=r["offset"], policy=r["policy"], order_ms=start,
                           age_ms=age, before_seconds=band, **loss)


def first_move(logs, seat, ms, call):
    for a, b in zip_longest(*logs):
        if a == b:
            continue
        if b and b.startswith(f"EE-AI {ms} p{seat} next next.cmd move "):
            move = cf.play.KV(b.partition(" |")[0])
            if (move["result"] == "ok" and move["n"] == "1" and move["first"] == call["hit"]
                    and move["a"]+","+move["b"] == call["at"]):
                return
        break
    raise ValueError("the first changed event must move the named soldier")


def redirected(attacks, ms, call, end):
    """Did the same tower just start hitting someone else? Include other targets already under fire."""
    tower, unit, gun = call["target"], call["hit"], call["gun"]
    incoming, reply = [], []
    for (source, target), hits in attacks.items():
        if source == tower:
            incoming.extend((t, target, hp) for t, hp in hits if ms < t < min(ms+60000, end))
        if target == tower:
            reply.extend(hp for t, hp in hits if ms < t < min(ms+60000, end))
    out = dict(tower_first_ms=min((t-ms for t, _, _ in incoming), default=None),
               other_first_ms=min((t-ms for t, v, _ in incoming if v != unit), default=None),
               other_victims=len({v for t, v, _ in incoming if v != unit}),
               gun_from_tower=sum(hp for _, v, hp in incoming if v == gun),
               all_on_tower=sum(reply))
    for s in (8, 60):
        strikes = [(victim, hp) for t, victim, hp in incoming if t < ms+1000*s]
        out[f"tower_hits_{s}"] = len(strikes)
        out[f"tower_hp_{s}"] = sum(hp for _, hp in strikes)
        out[f"other_hp_{s}"] = sum(hp for v, hp in strikes if v != unit)
    return out


def shared_move(logs, seat, states):
    """For support after a retreat, require an identical battle through the first move."""
    first, second = (calls[0] if calls else None for calls, *_ in states)
    if first is None or first != second:
        raise ValueError("expected the same named withdrawal in both games")
    ms, call, named = first
    if not named or call["n"] != "1":
        raise ValueError("expected the same named withdrawal in both games")
    for a, b in zip_longest(*logs):
        if a != b:
            break
        if a.startswith(f"EE-AI {ms} p{seat} next next.print classic_lua fort.withdraw "):
            return ms
    raise ValueError("battle changed before the shared withdrawal")


def paired_hits(rows, roots, kind="withdraw", holds=None, *, fire=False, shared=False):
    """Trace the same tower, soldier and gun before either strategy has changed the battle."""
    for seat, a, b in games(rows):
        # Both sides can already use close escort withdrawals. When
        # checking the second policy, isolate just its additional orders.
        if not shared and kind == "withdraw" and not b.get("order_ms") and not any(int(r["withdrawals"]) for r in (a, b)):
            continue
        marker = f"fort.{kind} "
        end = int(b["sample_ms"])
        states, logs = [], []
        for r in (a, b):
            path = cf.panel.folder_for(roots[0], r, roots[1])
            lines = cf.audit.LOG.path_lines(path/"game.log")
            if kind != "withdraw" or shared:
                lines = list(lines)
                logs.append(lines)
            state = trace(lines, seat, end, marker)
            if kind == "withdraw" and len(state[0]) != int(r["withdrawals"]):
                raise ValueError("mismatched withdrawal log")
            states.append(state)
        counts = [len(s[0]) for s in states]
        if shared:
            ms = shared_move(logs, seat, states)
        elif not any(counts) and not b.get("order_ms"):
            continue
        elif all(counts) or not b.get("order_ms"):
            raise ValueError("compare withdrawal to the same strategy with withdrawal off")
        else:
            ms = int(b["order_ms"])
        first = states[counts.index(max(counts))][0][0] if any(counts) else None
        moved = first is not None and first[0] == ms
        hold = None
        if moved:
            _, call, named = first
        elif holds is not None and (first is None or first[0] > ms):
            # A hit soldier already resting at cover or moving towards it
            # can leave an attack selection without needing a move order.
            valid = [(r["policy"], p) for r in (a, b)
                     for p in holds.get((int(r["seed"]), seat, int(r["offset"]), r["policy"], ms), [])]
            if len(valid) != 1 or any(n and r["policy"] != valid[0][0] for n, r in zip(counts, (a, b))):
                raise ValueError("expected one verified soldier staying at cover")
            hold, call = valid[0]
            named = True
        else:
            raise ValueError("the first change must be an individual withdrawal")
        if any(b.get(k) and int(b[k]) < ms for k in ("order_ms", "tick_ms", "opponent_ms")):
            raise ValueError("the first change must be an individual withdrawal")
        unit, tower, gun = (call[k] for k in ("hit", "target", "gun"))
        if logs and not shared:
            first_move(logs if counts[1] else logs[::-1], seat, ms, call)
        before = [[h for h in s[1][tower, unit] if h[0] <= ms] for s in states]
        if (not before[0] and kind not in ("estimate", "preempt")) or before[0] != before[1]:
            raise ValueError("expected the same incoming tower fire")
        for r, state in zip((a, b), states):
            _, hits, losses, buildings = state
            if (any(i in losses and losses[i][0] < ms for i in (unit, gun))
                    or tower in buildings and buildings[tower][0] < ms):
                raise ValueError("participant missing at the first withdrawal")
            stop = min(end, ms + 60_000)
            damage = sum(hp for (_, victim), events in hits.items() if victim == unit
                         for at, hp in events if ms < at < stop)
            extra = dict(response="move" if moved else "hold",
                         sheltered=int(r["policy"] == hold or moved and bool(state[0]))) if holds is not None else {}
            if fire:
                extra.update(redirected(hits, ms, call, end))
            yield dict(seed=r["seed"], seat=seat, offset=r["offset"], policy=r["policy"],
                       ms=ms, group=call["group"], gun=gun, hit=unit, target=tower,
                       ordered=int(moved and bool(state[0])), named=int(named),
                       incoming=before[0][-1][1] if before[0] else None,
                       all_damage=damage, **extra, **outcome(state, ms, call, end, kind))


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
    mode.add_argument("--losses", action="store_true", help="all tower casualties after the first order change")
    kind = p.add_mutually_exclusive_group()
    kind.add_argument("--distant", action="store_const", dest="kind", const="distant", help="isolate distant support")
    kind.add_argument("--preempt", action="store_const", dest="kind", const="preempt", help="approaching a tower")
    kind.add_argument("--estimate", action="store_const", dest="kind", const="estimate", help="check all inferred shooters")
    kind.add_argument("--positions", type=Path, help="verified existing moves and holds from copper_shelter.py")
    kind.add_argument("--shared", action="store_true", help="compare support following the same first withdrawal")
    p.add_argument("--fire", action="store_true", help="follow every victim of the same tower with --paired")
    args = p.parse_args()
    if args.kind and (args.reforms or args.losses):
        p.error("choose either a soldier or a group withdrawal")
    if (args.positions or args.fire or args.shared) and not args.paired:
        p.error("--positions, --fire and --shared need --paired")
    with args.scores.open(newline="") as source:
        measure = tower_deaths if args.losses else paired_reforms if args.reforms else paired_hits if args.paired else report
        options = {"kind": args.kind} if args.kind else {}
        if args.fire:
            options["fire"] = True
        if args.shared:
            options["shared"] = True
        if args.positions:
            import copper_shelter
            with args.positions.open(newline="") as f:
                options["holds"] = copper_shelter.holds(csv.DictReader(f))
        selected = list(measure(csv.DictReader(source), args.root, **options))
    cf.panel.write(args.output, selected)
    print(len(selected), "tower losses" if args.losses else
          "party windows" if args.reforms else "paired escorts" if args.paired else "named escorts")
