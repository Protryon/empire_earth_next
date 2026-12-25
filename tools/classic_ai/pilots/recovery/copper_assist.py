"""Follow the same gun, first helper and wall at the first accepted assault order."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_range as siege


def assisted(lines, seat, end):
    marker = f" p{seat} next next.print classic_lua fort.assist "
    for i, line in enumerate(lines):
        if marker not in line:
            continue
        e = siege.cf.play.pressure.EVENT.match(line)
        if not e or not i:
            raise ValueError("malformed assist event")
        ms = int(e[1])
        if ms >= end:
            return None
        team = siege.cf.play.KV(e[5].partition(" |")[0])
        prev = lines[i-1]
        d = siege.cf.play.KV(prev.partition(" |")[0])
        if (not prev.startswith(f"EE-AI {ms} p{seat} next next.cmd attack ")
                or (d["first"], d["a"], d["n"], d["result"]) !=
                   (team["first"], team["target"], team["n"], "ok")):
            raise ValueError("missing accepted attack on the wall")
        for signal in reversed(lines[:i]):
            if f" p{seat} next next.print classic_lua fort.volley " not in signal:
                continue
            v = siege.cf.play.KV(signal.partition(" |")[0])
            if v["gun"] == team["gun"]:
                if (v["target"] != team["target"] or v["guns"] != "1"
                        or not v["type"].startswith(("b_wall_", "b_gate_"))):
                    raise ValueError("wrong target or formation for this gun")
                return dict(ms=ms, group=v["group"], wall=v["type"], spot=v["at"], **team)
        raise ValueError("gun has no matching volley")
    return None


def after(lines, seat, call, stop):
    gun, first, wall = (call[k] for k in ("gun", "first", "target"))
    gun_hp = foot_hp = total = 0
    lost = passage = killer = None
    deaths = {}
    for ms, who, verb, body, d in siege.cf.escort.events(lines, stop):
        if verb == "unit.death" and who == seat and d["id"] in (gun, first):
            deaths[d["id"]] = ms
        if verb == "building.lost" and who != seat and d["id"] == wall:
            if d["unit"] != call["wall"] or lost is not None:
                raise ValueError("unexpected wall identity")
            lost, killer = ms, d.get("last")
        if ms < call["ms"] or who != seat:
            continue
        if verb == "hit" and d["victim"] == wall:
            hp = int(d["hp"])
            if d["source"] == gun:
                gun_hp += hp
            if d["source"] == first:
                foot_hp += hp
            total += hp
        if verb == "next.print" and body.startswith("fort.passage ") and d["target"] == wall:
            if not passage and d["group"] == call["group"]:
                passage = ms
    if any(t < call["ms"] for t in deaths.values()) or lost is not None and lost < call["ms"]:
        raise ValueError("missing participant at first order")
    return dict(observed_ms=stop-call["ms"], wall_lost=lost, last=killer, passage=passage,
                gun_damage=gun_hp, helper_damage=foot_hp, total_damage=total,
                gun_lost=deaths.get(gun), helper_lost=deaths.get(first))


def observe(original, annotated, seat):
    """Accept only a roster appended to the identical order, with all other events intact."""
    marker = f" p{seat} next next.print classic_lua fort.assist "
    parties = []
    total = 0
    for a, b in zip_longest(original, annotated):
        total += 1
        if a is None or b is None:
            raise ValueError("different number of events in observer game")
        if marker in a:
            match = re.search(r" members=(\d+(?:,\d+)*)(?= \|)", b)
            if not match:
                raise ValueError("missing helpers")
            ids = match[1].split(",")
            b = b[:match.start()] + b[match.end():]
            d = siege.cf.play.KV(a.partition(" |")[0])
            if (int(d["n"]) != len(ids) or len(set(ids)) != len(ids)
                    or ids[0] != d["first"] or d["gun"] in ids):
                raise ValueError("helper list does not match the selection")
            parties.append(ids)
        if a != b:
            raise ValueError(f"observer changed event {total}")
    if not parties:
        raise ValueError("no visible assist order")
    return total, parties[0]


def evidence(root, trial, label):
    """Check the observer against the pilot independently of the unassisted control."""
    audit = siege.cf.audit
    shared = {}
    seat = int(trial["seat"])
    original, observer = (audit.load(root, int(trial["seed"]), name, ("units.lua", "siege.lua"),
                                     int(trial["offset"]), shared, keep_openings=True)
                          for name in (trial["policy"], label))
    if original.seat != seat or observer.seat != seat:
        raise ValueError("observer in wrong seat")
    same = ("units.lua",)
    siege.cf.check_reference(same, audit.verified_modules(original.path/"scripts", seat),
                             audit.verified_modules(observer.path/"scripts", seat))
    log = audit.LOG.path_lines
    ticks = siege.cf.escort.duel.copper.compare(original.path, observer.path)
    events, ids = observe(log(original.path/"game.log"), log(observer.path/"game.log"), seat)
    return dict(ticks=ticks, events=events, members=",".join(ids))


def helpers(lines, seat, call, proof, end):
    """Count losses to all towers. Assign deaths to the first crew by ID only."""
    ids = set(proof["members"].split(","))
    start = call["ms"]
    early = min(start+360_000, end)
    x, y = map(int, call["spot"].split(","))
    lost, shots = set(), set()
    early_lost = set()
    fatal = Counter()
    breach, follow, tower_losses = None, None, []
    damage = team = all_towers = early_towers = team_early = 0
    for ms, who, verb, body, d in siege.cf.escort.events(lines, end):
        if ms < start:
            continue
        if who != seat:
            if verb == "building.lost" and d["id"] == call["target"]:
                breach = ms
            continue
        if verb == "next.print" and body.startswith("fort.passage ") and d["target"] == call["target"]:
            if follow is None and d["group"] == call["group"]:
                follow = ms
            continue
        if verb == "hit" and ms < early and d["victim"] == call["target"] and d["source"] in ids:
            shots.add(d["source"])
            damage += int(d["hp"])
        if verb not in ("unit.death", "next.death") or d["unit"] == "pathpoint":
            continue
        member = d.get("id") in ids
        if member:
            lost.add(d["id"])
            if ms < early:
                early_lost.add(d["id"])
        if d["killer"].startswith(f"{3-seat}:b_guard_tower_"):
            distance = (int(d["x"])-x)**2 + (int(d["y"])-y)**2
            tower_losses.append((ms, distance))
            if d.get("last") and int(d["last"]) > 0:
                fatal[d["last"]] += 1
            all_towers += 1
            early_towers += int(ms < early)
            team += int(member)
            team_early += int(member and ms < early)
    peak, toll = fatal.most_common(1)[0] if fatal else (None, 0)
    return dict(fired=len(shots), crew_damage=damage, crew_dead=len(lost), crew_tower=team,
                crew_early=team_early, all_early=early_towers, all_towers=all_towers,
                sample_ms=end, first_losses=len(early_lost), breach=breach, follow=follow,
                within_12=sum(d <= 144 for _, d in tower_losses),
                after_90=sum(breach <= t < breach+90000 for t, _ in tower_losses) if breach else None,
                peak_tower=peak, peak_losses=toll)


def study(rows, roots, observer=None):
    for seat, a, b in siege.withdraw.games(rows):
        logs = [list(siege.source(roots, r)) for r in (a, b)]
        cutoff = int(b["sample_ms"])
        decision = assisted(logs[1], seat, cutoff)
        if assisted(logs[0], seat, cutoff):
            raise ValueError("control already helped")
        if not decision and not b.get("order_ms"):
            continue
        if (not decision or int(b.get("order_ms") or -1) != decision["ms"]
                or any(b.get(k) and int(b[k]) < decision["ms"] for k in ("tick_ms", "opponent_ms"))):
            raise ValueError("wall attack must be the first changed order")
        end = min(decision["ms"] + 360_000, cutoff)
        proof = evidence(roots[seat-1], b, observer) if observer else {}
        for row, events in zip((a, b), logs):
            crew = helpers(events, seat, decision, proof, cutoff) if observer else {}
            yield dict(seed=row["seed"], seat=seat, offset=row["offset"], policy=row["policy"],
                       **decision, **after(events, seat, decision, end), **proof, **crew)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", nargs=2, type=Path)
    p.add_argument("scores", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--observer", help="passive replay policy recording all members of the selection")
    args = p.parse_args()
    if args.observer and not args.observer.isidentifier():
        p.error("expected the observer's policy name")
    with args.scores.open(newline="") as f:
        selected = list(study(csv.DictReader(f), args.root, args.observer))
    siege.cf.panel.write(args.output, selected)
    print(len(selected), "wall windows")
