"""Audit the same raiders on both sides of a saved combat decision."""
import argparse
from collections import Counter
from functools import cache
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_resume
import copper_fort as fort

duel = fort.audit.bank.duel
play = fort.play
exchange = play.pressure.priority.exchange


@cache
def classes():
    objects = play.weapons.table(exchange.TREE.with_name("dbobjects.csv"))
    return {d["row"]: name for name, d in objects.items() if name.startswith(
        ("b_guard_tower_", "b_wall_", "b_gate_"))}


_WANTED = re.compile(r" (?:party\.|group flee |army\.raid done |fort\.|combat hit "
                       r"|cp unit\.death |next next\.death |cp building\.lost |next\.cmd (?:build|repair) )")


def events(lines, until):
    hits = play.WorkerHits()
    for line in lines:
        if not _WANTED.search(line):
            continue
        e = play.pressure.EVENT.match(line)
        if e and int(e[1]) < until:
            body = e[5].partition(" |")[0].removeprefix("classic_lua ")
            ms, player, verb = int(e[1]), int(e[2]), e[4]
            d = play.KV(body)
            if verb == "hit":
                hits.hit(ms, d)
            if verb == "next.death":
                if play.pressure.game_log.off_map_citizen(body):
                    continue
                # Keep all on-map worker losses in the side totals. Credit a
                # raid only if the final hit names this victim in this tick.
                d["last"] = hits.source(ms, player, d)
            yield ms, player, verb, body, d


def audit(lines, seat, group, gun, at, until, costs):
    """Follow the departure roster through upgrades for the entire time window."""
    if until <= at or seat not in (1, 2):
        raise ValueError("invalid duel combat window")
    group, gun = str(group), str(gun)
    towers, walls = set(), set()
    stream = list(events(lines, until))
    for ms, who, verb, body, d in stream:
        if who == 3-seat:
            if verb == "next.cmd" and body.startswith("build ") and d["result"] == "ok":
                name, ident = classes().get(d["a"], ""), d["b"]
            elif verb == "building.lost":
                name, ident = d["unit"], d["id"]
            else:
                continue
        elif verb == "unit.death" and d["killer"].partition(":")[2].startswith("b_guard_tower_"):
            towers.add(d["last"])
            continue
        elif body.startswith("fort.volley "):
            name, ident = d["type"], d["target"]
        else:
            continue
        if name.startswith("b_guard_tower_"):
            towers.add(ident)
        elif name.startswith(("b_wall_", "b_gate_")):
            walls.add(ident)
    party, p, all_ids, counts = None, set(), set(), Counter()
    sources = set()
    released = reason = killer = None
    own, enemy = Counter(), Counter()
    shots, bombard, initial, lost, fled = None, None, None, None, None
    for ms, who, verb, body, d in stream:
        if who not in (seat, 3-seat):
            continue
        if who == seat and verb == "next.print" and d.get("id") == group:
            if body.startswith("party.sent "):
                if ms >= at:
                    raise ValueError("raid not underway at cutoff")
                party = party or play.raid_parties.Party(ms, d, "")
                party.add(ms, d)
                p.update(d["members"].split(","))
                all_ids.update(p)
            elif body.startswith("party.swap "):
                if d["old"] not in p or d["new"] in all_ids:
                    raise ValueError("missing or reused raid member")
                p.remove(d["old"])
                p.add(d["new"])
                all_ids.add(d["new"])
                if ms >= at:
                    sources.add(d["new"])
                if ms >= at and gun == d["old"]:
                    gun = d["new"]
            elif body.startswith("group flee ") and ms >= at and fled is None:
                fled = ms
        if who == seat and body.startswith("army.raid done ") and party and ms-int(d["ms"]) == party.at:
            if int(d["sent"]) != party.expected or released is not None or ms < at:
                raise ValueError("inconsistent raid release")
            released, reason = ms, d["why"]
        if ms < at:
            if who == seat and verb == "unit.death":
                p.discard(d["id"])
            continue
        if initial is None:
            if not party or party.expected != len(party.members) or gun not in p:
                raise ValueError("incomplete departure or missing weapon")
            initial = len(p)
            # An arrow or stone can arrive after its shooter dies or upgrades.
            sources.update(p)
        if who == seat and d.get("group") == group:
            if body.startswith("fort.regroup "):
                counts["regroups"] += 1
            elif body.startswith("fort.withdraw "):
                counts["withdrawals"] += 1
                counts["ordered"] += int(d["n"])
            elif body.startswith("fort.volley ") and d["type"].startswith("b_guard_tower_"):
                bombard = bombard or ms
        if verb == "hit":
            src, dst, value = d["source"], d["victim"], int(d["hp"])
            if who == seat and src in sources and int(d["owner"]) == 3-seat:
                counts["dealt"] += value
                if dst in towers:
                    counts["tower_damage"] += value
                    if src == gun:
                        shots = shots or ms
                        counts["gun_on_tower"] += value
                if dst in walls:
                    counts["wall_damage"] += value
            if who != seat and int(d["owner"]) == seat and dst in p:
                counts["received"] += value
                if src in towers:
                    counts["gun_hp" if dst == gun else "escort_hp"] += value
                    if dst != gun:
                        counts["escort_hits"] += 1
        if verb == "building.lost" and who != seat and d.get("last") in sources and int(d["last_owner"]) == seat:
            counts["buildings"] += 1
            if d["id"] not in walls and int(d["built"]):
                counts["finished"] += 1
            if d["id"] in towers and int(d["built"]):
                counts["towers"] += 1
        if verb not in ("unit.death", "next.death"):
            continue
        side = own if who == seat else enemy
        exchange.charge(side, "citizen" if d["unit"] in play.pressure.CITIZENS else d["unit"], costs)
        if d["unit"] == "pathpoint":
            continue
        if who == seat and d.get("id") in p:
            p.remove(d["id"])
            counts["dead"] += 1
            counts["price"] += costs[d["unit"]]
            if d["id"] == gun:
                lost, killer = ms, d["killer"]
            elif ":b_guard_tower_" in d["killer"]:
                counts["escort_losses"] += 1
        elif who != seat and d.get("last") in sources and d["killer"].startswith(f"{seat}:"):
            counts["kills"] += 1
            unit = "citizen" if d["unit"] in play.pressure.CITIZENS else d["unit"]
            counts["killed_price"] += costs[unit]
            if unit in ("boat", "citizen"):
                counts[unit+"_kills"] += 1
    if initial is None:
        raise ValueError("missing attack")
    return dict(seat=seat, group=group, at=at, until=until, alive=initial, gun=gun, lost_ms=lost,
                killer=killer, release_ms=released, reason=reason, fled_ms=fled,
                volley=bombard, first=shots, army_lost=own["military"],
                enemy_lost=enemy["military"], worker_cost=own["worker"], enemy_worker_cost=enemy["worker"],
                **{k: counts[k] for k in ("regroups", "withdrawals", "ordered", "dealt",
                                         "received", "tower_damage",
                                         "gun_on_tower", "wall_damage", "escort_hits", "escort_hp", "gun_hp",
                                         "buildings", "finished", "towers", "dead", "price", "kills", "killed_price",
                                         "citizen_kills", "boat_kills", "escort_losses")})


def regular_roster(lines, seat, group, gun, cutoff, *, max_age_ms=45000):
    """Read every chunk of the last attack roster before saving, including any intervening deaths."""
    stamp, size, members = None, None, []
    removed = set()
    for line in lines:
        if f" p{seat} " not in line or (" next.print group" not in line and " cp unit.death " not in line):
            continue
        e = play.pressure.EVENT.match(line)
        if not e or int(e[1]) >= cutoff:
            continue
        ms, body = int(e[1]), e[5].partition(" |")[0]
        d = play.KV(body)
        if e[4] == "unit.death":
            if stamp and d.get("id") in members:
                removed.add(d["id"])
        elif d.get("id") == str(group):
            if body.startswith("group id="):
                stamp, size = ms, int(d["units"]) if d["task"] == "attack" else None
                members, removed = [], set()
            elif body.startswith("group.roster ") and ms == stamp:
                members.extend(d["units"].split(","))
    known = set(members)
    if (not size or size != len(members) or len(known) != size or cutoff-stamp > max_age_ms
            or str(gun) not in known-removed or not all(x.isdecimal() for x in members)):
        raise ValueError("missing, stale or incomplete pre-save attack roster")
    return stamp, known-removed


def field(lines, seat, group, gun, at, until, costs, roster):
    """Follow the pre-save members and a named gun separately from all losses on the map."""
    if until <= at or seat not in (1, 2):
        raise ValueError("invalid duel combat window")
    group, gun = str(group), str(gun)
    stamp, original = roster
    own, enemy, counts = Counter(), Counter(), Counter()
    towers, dealt, received = set(), Counter(), Counter()
    first_hit, last_hit, repairs = {}, {}, []
    first = last = step = death = killer = None
    for ms, who, verb, body, d in events(lines, until):
        # An ID can become identifiable only after a shot, on a kill
        # or a later sighting. Keep this a lower bound for this window.
        if who == 3-seat and verb == "building.lost" and d["unit"].startswith("b_guard_tower_"):
            towers.add(d["id"])
        elif who == seat and verb in ("unit.death", "next.death"):
            if d["killer"].startswith(f"{3-seat}:b_guard_tower_") and d.get("last"):
                towers.add(d["last"])
        elif who == seat and verb == "next.print" and d.get("target"):
            if (body.startswith(("fort.withdraw ", "fort.stand ", "fort.reply ", "fort.reform ", "fort.rally "))
                    or body.startswith("fort.volley ") and d["type"].startswith("b_guard_tower_")):
                towers.add(d["target"])
        if ms < at or who not in (seat, 3-seat):
            continue
        if verb == "hit":
            if who == seat and d["source"] in original and int(d["owner"]) == 3-seat:
                counts["party_damage"] += int(d["hp"])
            if who == 3-seat and d["victim"] in original and int(d["owner"]) == seat:
                received[d["source"]] += int(d["hp"])
            if who == seat and d["source"] == gun and int(d["owner"]) == 3-seat:
                counts["gun_dealt"] += int(d["hp"])
                dealt[d["victim"]] += int(d["hp"])
                first_hit.setdefault(d["victim"], ms)
                last_hit[d["victim"]] = ms
                counts["shots"] += 1
                last = ms
            if who == 3-seat and d["victim"] == gun and int(d["owner"]) == seat:
                first = first or ms
                counts["gun_received"] += int(d["hp"])
        elif verb == "next.cmd" and who == 3-seat and body.startswith("repair ") and d["result"] == "ok":
            repairs.append((d["a"], ms))
        elif verb == "building.lost" and who == 3-seat and d["last_owner"] == str(seat):
            if d["unit"].startswith("b_guard_tower_"):
                key = "towers" if int(d["built"]) else "foundations"
                counts[key] += 1
                if d.get("last") == gun:
                    counts["gun_"+key] += 1
            elif not int(d["built"]):
                continue
            elif d["unit"].startswith(("b_wall_", "b_gate_")):
                counts["barriers"] += 1
            else:
                counts["other"] += 1
        elif verb in ("unit.death", "next.death"):
            name = "citizen" if d["unit"] in play.pressure.CITIZENS else d["unit"]
            exchange.charge(own if who == seat else enemy, name, costs)
            if who == seat and d.get("id") in original and name != "pathpoint":
                counts["party_losses"] += 1
                counts["party_cost"] += costs[name]
                counts["party_guns"] += name.startswith("gun_siege")
                counts["party_tower"] += d["killer"].startswith(f"{3-seat}:b_guard_tower_")
            if who == seat and name.startswith("gun_siege"):
                counts["guns_lost"] += 1
                if d["id"] == gun:
                    death, killer = ms, d["killer"]
            if who == seat and name != "pathpoint" and d["killer"].startswith(f"{3-seat}:b_guard_tower_"):
                counts["tower_losses"] += 1
        elif who == seat and verb == "next.print" and d.get("group") == group:
            if body.startswith("fort.draw "):
                counts["moves"] += 1
                if d["gun"] == gun:
                    step = step or ms
            elif body.startswith("fort.withdraw "):
                counts["withdrawn"] += int(d["n"])
            elif body.startswith(("fort.reform ", "fort.rally ")):
                counts["reforms"] += 1
            elif body.startswith(("fort.reply ", "fort.stand ")):
                counts["responses"] += 1
            elif body.startswith("fort.passage "):
                counts["passages"] += 1
    return dict(seat=seat, group=group, at=at, until=until, roster_ms=stamp, tracked=len(original),
                gun=gun, first_incoming=first, last_hit=last,
                moved_ms=step, lost_ms=death, killer=killer, army_lost=own["military"],
                enemy_lost=enemy["military"], worker_cost=own["worker"], enemy_worker_cost=enemy["worker"],
                gun_to_tower=sum(dealt[t] for t in towers), tower_to_party=sum(received[t] for t in towers),
                # Accepted orders between hits establish a response, not the amount healed.
                repair_orders=sum(t in towers and t in dealt and first_hit[t] <= ms <= last_hit[t]
                                  for t, ms in repairs),
                foundations=counts["foundations"], gun_foundations=counts["gun_foundations"],
                gun_towers=counts["gun_towers"],
                towers_firing=sum(received[t] > 0 for t in towers),
                reforms=counts["reforms"], responses=counts["responses"],
                **{k: counts[k] for k in ("gun_dealt", "gun_received", "shots", "guns_lost", "tower_losses",
                                          "towers", "barriers", "other", "moves", "withdrawn", "passages",
                                          "party_damage", "party_losses", "party_cost", "party_guns", "party_tower")})


def verify_scripts(info, detail, seat, scripts, groups=None, *, militia=False):
    """Only declared changes on the selected seat may differ from the original."""
    expected = info["scripts"].copy()
    engine = duel.ENGINES[seat-1]
    group = f"{engine}/trial_groups.lua"
    if militia:
        path = f"{engine}/militia.lua"
        if (groups or path not in expected or not detail.get("militia_code") or
                "raid_code" in detail or "siege_code" in detail):
            raise ValueError("expected a militia-only branch")
        expected[path] = detail["militia_code"]
    elif "militia_code" in detail:
        raise ValueError("unexpected militia patch for an escort trial")
    elif (groups and group not in expected) or not (groups or detail.get("siege_code")):
        raise ValueError("missing private groups module or change declaration")
    if groups:
        expected[group] = duel.copper.digest(groups)
    for module, key in (("siege", "siege_code"), ("army", "raid_code")):
        name = f"{engine}/{module}.lua"
        if name not in expected:
            raise ValueError(f"missing original {name}")
        if key in detail:
            expected[name] = detail[key]
    if (expected != duel.pair.fingerprint(scripts)
            or expected.get(group) != detail["group_code"]
            or info["manifest"] != duel.copper.digest(scripts/"ais.json")):
        raise ValueError("unexpected change to combat scripts or manifest")


def verified_prefix(shorter, longer):
    """A longer observation of the same tactic must also replay the short one."""
    start, finish = [json.loads((p/"branch.json").read_text()) for p in (shorter, longer)]
    if (start["end_ms"] >= finish["end_ms"]
            or any(start[k] != finish[k] for k in ("seed", "seat", "save", "at_ms", "group_code"))
            or any(start.get(k) != finish.get(k) for k in ("siege_code", "raid_code", "militia_code"))
            or duel.pair.fingerprint(shorter/"scripts") != duel.pair.fingerprint(longer/"scripts")):
        raise ValueError("not a longer run of the same branch")
    for name in ("ticks", "game.log"):
        prefix = (shorter/name).read_bytes()
        if not prefix or not (longer/name).read_bytes().startswith(prefix):
            raise ValueError(f"changed prefix in {name}")
    ticks = duel.copper.compare(longer, shorter, allow_drift=True, trial_end_ms=start["end_ms"])
    if not isinstance(ticks, int):
        raise ValueError("incomplete branch prefix")
    return ticks


def compare(base, requested, seat, group, gun, at, seconds, branches, *, earlier=None, original=None,
            groups=None, regular=False):
    """Check the replay before measuring either side of the first contact."""
    checkpoint = base / f"checkpoint-{requested}.sav"
    resume = base / f"resume-{requested}"
    info = json.loads((resume/"verified.json").read_text())
    actual = duel.checkpoint_record(base, resume, checkpoint, info["at_ms"], info["ticks"])
    end = at + seconds*1000
    if info != actual or not requested <= info["at_ms"] < at:
        raise ValueError("expected an intact save before the encounter")
    if duel.copper.compare(base, resume) != info["ticks"]:
        raise ValueError("incomplete unmodified replay")
    if duel.copper.read_result(base)["game_ms"] < end:
        raise ValueError("control ends during the combat window")
    config = json.loads((base/"config.json").read_text())
    seed, = config["seeds"]
    breach_resume.replay_seat(config, seat)
    record = dict(seed=seed, requested=requested, loaded=info["at_ms"], save=info["save"])
    if original:
        record["repeated"] = duel.copper.compare(original, base)
    if earlier and earlier.keys() != branches.keys():
        raise ValueError("expected a shorter replay for every branch")
    if groups and not groups.keys() <= branches.keys():
        raise ValueError("unexpected group script label")
    costs = exchange.prices()
    lines = list(fort.audit.LOG.path_lines(base/"game.log"))
    roster = regular_roster(lines, seat, group, gun, requested) if regular else None

    def measure(log):
        args = (log, seat, group, gun, at, end, costs)
        return field(*args, roster) if regular else audit(*args)

    prefix = [line for line in lines if int(line.split()[1]) <= info["at_ms"]]
    rows = [dict(**record, arm="base", equal=info["ticks"], active=0, siege_code=None, raid_code=None, prefix=None,
                 **measure(lines))]
    for label, path in branches.items():
        detail = json.loads((path/"branch.json").read_text())
        if (detail["seat"] != seat or detail["seed"] != seed or detail["save"] != info["save"]
                or detail["at_ms"] != info["at_ms"] or detail["end_ms"] < end
                or detail.get("stop_ms", end) < end):
            raise ValueError(f"{label} does not cover the same encounter")
        if detail["end_ms"] != duel.copper.read_result(path)["game_ms"]:
            raise ValueError(f"{label} replay ended at a different time")
        verify_scripts(info, detail, seat, path/"scripts", (groups or {}).get(label))
        # Either replay can start sampling on the save tick or the next one.
        # Anchor both to the original, which has both observations.
        result = duel.copper.compare(base, path, allow_drift=True,
                                     trial_end_ms=detail["end_ms"] if "stop_ms" in detail else None)
        if result != detail["comparison"]:
            raise ValueError(f"{label} replay changed")
        same = isinstance(result, int)
        sample = prefix + list(fort.audit.LOG.path_lines(path/"game.log"))
        rows.append(dict(**record, arm=label, equal=result if same else result["equal_ticks"],
                         active=int(not same), siege_code=detail.get("siege_code"), raid_code=detail.get("raid_code"),
                         prefix=verified_prefix(earlier[label], path) if earlier else None,
                         **measure(sample)))
    if groups:
        for row in rows:
            code = groups.get(row["arm"])
            row["groups_code"] = duel.copper.digest(code) if code else None
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("checkpoint", type=int)
    parser.add_argument("output", type=Path)
    for name in ("seat", "group", "gun", "at-ms", "seconds"):
        parser.add_argument("--"+name, type=int, required=True)
    parser.add_argument("--branch", nargs=2, action="append", metavar=("NAME", "PATH"), required=True)
    parser.add_argument("--earlier", nargs=2, action="append", metavar=("NAME", "PATH"), default=[])
    parser.add_argument("--groups", nargs=2, action="append", metavar=("NAME", "SCRIPT"), default=[],
                        help="verify the declared groups.lua for a branch that changes group orders")
    parser.add_argument("--original", type=Path, help="uninterrupted game before requesting the checkpoint")
    parser.add_argument("--regular", action="store_true", help="follow a named gun and its pre-save attack roster")
    args = parser.parse_args()
    trials = {label: Path(path) for label, path in args.branch}
    previous = {label: Path(path) for label, path in args.earlier}
    modules = {label: Path(path) for label, path in args.groups}
    if (len(trials) != len(args.branch) or "base" in trials or len(previous) != len(args.earlier)
            or len(modules) != len(args.groups)):
        parser.error("use distinct branch labels other than base")
    fort.panel.write(args.output, compare(args.source, args.checkpoint, args.seat, args.group, args.gun,
                                         args.at_ms, args.seconds, trials, earlier=previous, original=args.original,
                                         groups=modules, regular=args.regular))
