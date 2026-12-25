"""Identify the group and available siege on the first observed hit from each tower."""
import argparse
from collections import defaultdict
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_raid_return as raids

siege = raids.siege


def trace(original, observer, seat, event="exposure"):
    """Only full extra exposure records may differ. Decisions and commands must match."""
    tag = f" p{seat} next next.print classic_lua fort.{event} "
    hits = []

    def decisions():
        for line in observer:
            if tag not in line:
                yield line
                continue
            e = siege.cf.play.pressure.EVENT.match(line)
            if not e or not e[5].startswith(f"classic_lua fort.{event} "):
                raise ValueError("broken exposure observation")
            d = siege.cf.play.KV(e[5].partition(" |")[0])
            hits.append(dict(ms=int(e[1]), **d))

    count = 0
    for a, b in zip_longest(original, decisions()):
        count += 1
        if not a or a != b or tag in a:
            raise ValueError(f"observer changed the game at event {count}")
    return count, hits


def verify(root, row, rotations=False, notices=False):
    seat, seed, offset = (int(row[k]) for k in ("seat", "seed", "offset"))
    tags = {"livegun": ("traceGuard", ("units.lua",)), "chip": ("traceChip", ("units.lua", "siege.lua"))}
    label, modules = tags[row["policy"]]
    audit, shared = siege.cf.audit, {}
    games = ((row["policy"], modules), (label, ("units.lua", "siege.lua")))
    old, new = (audit.load(root, seed, name, files, offset, shared, keep_openings=True) for name, files in games)
    if old.seat != seat or new.seat != seat or old.seconds != 9000 or new.seconds != 9000:
        raise ValueError("wrong player or duration")
    siege.cf.check_reference(("units.lua",), audit.verified_modules(old.path/"scripts", seat),
                             audit.verified_modules(new.path/"scripts", seat))
    ticks = siege.cf.escort.duel.copper.compare(old.path, new.path)
    lines = list(audit.LOG.path_lines(old.path/"game.log"))
    count, hits = trace(lines, audit.LOG.path_lines(new.path/"game.log"), seat)
    proof = dict(ticks=ticks, events=count)
    pending = None
    if rotations:
        turn = "originalTurn" if label == "traceGuard" else "chipTurn"
        test = audit.load(root, seed, turn, ("units.lua", "siege.lua", "lib/groups.lua"), offset,
                          shared, keep_openings=True)
        if test.seat != seat or test.seconds != 9000:
            raise ValueError("wrong rotation seat or duration")
        anchor = audit.private_reference(new.path/"scripts"/audit.bank.duel.ENGINES[seat-1],
                                         audit.verified_modules(new.path/"scripts", seat))
        siege.cf.check_reference(("units.lua", "siege.lua"), anchor,
                                 audit.verified_modules(test.path/"scripts", seat))
        proof["step_ticks"] = siege.cf.escort.duel.copper.compare(new.path, test.path)
        proof["step_events"], pending = trace(audit.LOG.path_lines(new.path/"game.log"),
                                              audit.LOG.path_lines(test.path/"game.log"), seat, "rotation")
    incoming = None
    if notices:
        name = "hotBase" if label == "traceGuard" else "hotChip"
        probe = audit.load(root, seed, name, modules+("army.lua",), offset, shared, keep_openings=True)
        if probe.seat != seat or probe.seconds != 9000:
            raise ValueError("wrong damage seat or duration")
        siege.cf.check_reference(modules, audit.verified_modules(old.path/"scripts", seat),
                                 audit.verified_modules(probe.path/"scripts", seat))
        proof["notice_ticks"] = siege.cf.escort.duel.copper.compare(old.path, probe.path)
        proof["notice_events"], incoming = trace(lines, audit.LOG.path_lines(probe.path/"game.log"),
                                                 seat, "notice")
    return lines, hits, proof, pending, incoming


def describe(raid, hit):
    ms = hit["ms"]
    latest = next((t for t in reversed(raid.drafts[hit["id"]]) if t <= ms), None)
    wave = done = why = None
    if latest is not None:
        for party in reversed(raid.parties.values()):
            if party.at <= latest and hit["id"] in raids.membership(raid, party, ms):
                wave = party.group
                if party.at in raid.releases and raid.releases[party.at][0] <= ms:
                    done, why, _ = raid.releases[party.at]
                break
    d = int(hit["d2"])
    if d < 0:
        cover = "absent"
    elif d > 15**2:
        cover = "distant"
    elif 0 <= int(hit["own_d2"]) <= 15**2:
        cover = "own"
    else:
        cover = "other"
    return hit | dict(cover=cover, wave=wave, released=done, reason=why, since_ms=ms-done if done else None)


def rotation_details(reports, actions):
    """A skipped group can be hit again on a later step. Count each notice once."""
    skipped = 0
    for r in reports:
        k, n, active = map(int, (r["turn"], r["groups"], r["served"]))
        if not 1 <= k <= n or not 1 <= active <= n:
            raise ValueError("invalid turn report")
        skipped += k > active
        if k > active and r["ms"] in actions:
            raise ValueError("decision recorded in a skipped turn")
    first = reports[0] if reports else {}
    return dict(notices=len(reports), skipped=skipped, decisions=len(actions),
                earliest=first.get("ms"), initial_task=first.get("task"),
                initial_group=first.get("group"), initial_goal=first.get("to"))


def damage_notices(tower, target, times, records):
    """Link by simulation hit time and victim. Combat can merge damage in one notice."""
    events = []
    for at in times:
        matches = records.get((target, at), [])
        direct = [r for r in matches if r["src"] == tower]
        item = direct[0] if direct else matches[0] if len(matches) == 1 else None
        if not item:
            events.append(("unknown", None))
        elif item["src"] == "0":
            events.append(("hidden", item))
        elif item["src"] != tower:
            events.append(("other", item))
        elif not item["by"].startswith("b_guard_tower_"):
            events.append(("unseen", item))
        else:
            events.append(("seen", item))
    status, first = events[0] if events else ("missing", None)
    live = [r for label, r in events if label == "seen" and r["alive"] == "1"]
    return dict(first_source=status, first_notice=first["ms"] if first else None,
                first_hp=first["hp"] if first else None, identified=live[0]["ms"] if live else None,
                hidden=sum(label == "hidden" for label, _ in events))


def classify(lines, hits, row, pending=None, notices=None):
    # A unit can meet several different towers. Credit one fatal hit only.
    start, end, seat = int(row["ms"]), int(row["sample_ms"]), int(row["seat"])
    raid = raids.history(lines, seat, end)
    victims, first = {}, {}
    receipts, actions, shots = defaultdict(list), defaultdict(list), defaultdict(list)
    incoming = defaultdict(list)
    for r in notices or ():
        incoming[r["id"], int(r["hit_ms"])].append(r)
    for r in pending or ():
        if start <= r["ms"] < end:
            receipts[r["tower"], r["id"]].append(r)
    for hit in hits:
        if start <= hit["ms"] < end:
            key = (hit["tower"], hit["id"])
            actions[key].append(hit["ms"])
            if key not in first:
                first[key] = describe(raid, hit)
    for ms, who, verb, _, d in siege.cf.escort.events(lines, end):
        if ms >= start and who != seat and verb == "hit" and d["owner"] == str(seat):
            shots[d["source"], d["victim"]].append(ms)
        if (ms >= start and who == seat and verb in ("unit.death", "next.death")
                and d["unit"] != "pathpoint" and d["killer"].startswith(f"{3-seat}:b_guard_tower_")):
            key = d.get("last"), d["id"]
            if key in victims:
                raise ValueError("duplicate fatal hit")
            victims[key] = ms, d["unit"]
    if len(victims) != int(row["all_towers"]):
        raise ValueError("different total of tower deaths")
    for key in dict.fromkeys([*first, *victims, *receipts]):
        fatal, kind = victims.get(key, (None, None))
        data = dict.fromkeys("ms group task id type hp at tower post reply order near d2 own own_d2 "
                             "same target line done cover wave released reason since_ms".split())
        data.update(tower=key[0], id=key[1], type=kind)
        data.update(first.get(key, {}))
        if fatal and data["ms"] and data["ms"] > fatal:
            raise ValueError("observation after death")
        data.update(fatal=fatal, shots=len(shots[key]), first_shot=shots[key][0] if shots[key] else None)
        if pending is not None:
            data.update(rotation_details(receipts[key], actions[key]))
        if notices is not None:
            data.update(damage_notices(*key, shots[key], incoming))
        yield data


def study(rows, roots, rotations=False, checks=None, notices=False):
    for seat, a, b in siege.withdraw.games(rows):
        for r in (a, b):
            logs, hits, proof, pending, incoming = verify(roots[seat-1], r, rotations, notices)
            game = {k: r[k] for k in ("seed", "seat", "offset", "policy")}
            if checks is not None:
                checks.append(game | proof | dict(exposure=len(hits), notices=len(pending or ()),
                               skipped=sum(int(x["turn"]) > int(x["served"]) for x in pending or ())))
            for contact in classify(logs, hits, r, pending, incoming):
                yield game | proof | contact


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", nargs=2, type=Path)
    parser.add_argument("crews", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rotations", action="store_true", help="check the additional turn observer")
    parser.add_argument("--notices", action="store_true", help="check the source ID delivered to the player")
    parser.add_argument("--checks", type=Path, help="include all games, even without a tower contact")
    args = parser.parse_args()
    checks = []
    with args.crews.open(newline="") as f:
        rows = list(study(csv.DictReader(f), args.root, args.rotations, checks, args.notices))
    siege.cf.panel.write(args.output, rows)
    if args.checks:
        siege.cf.panel.write(args.checks, checks)
    print(len(rows), "contacts")
