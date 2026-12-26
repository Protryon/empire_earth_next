"""Follow the first replanned land group from its requested formation to its own kills and losses."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf

escort = cf.escort
GUNS = {"gun_siege13_paladin_cannon", "gun_siege10_howitzer_cannon", "gun_siege09_serpentine_cannon",
        "gun_siege07_basilisk_cannon", "gun_siege06_trebuchet", "gun_siege04_catapult"}


def decisions(lines, seat, *, prefixes=("army.", "fort.mix ")):
    tag = f" p{seat} next next.print classic_lua "
    for line in lines:
        if tag not in line:
            continue
        e = cf.play.pressure.EVENT.match(line)
        if not e or not e[5].startswith("classic_lua "):
            raise ValueError("bad army log")
        body = e[5].partition(" |")[0].removeprefix("classic_lua ")
        if body.startswith(prefixes):
            yield int(e[1]), body, cf.play.KV(body)


def first(lines, seat):
    """The request can precede the first changed command by many minutes."""
    stamp = None
    for ms, body, d in decisions(lines, seat):
        if stamp is not None:
            if ms != stamp:
                break
            if body.startswith("army.attack ") and d.get("mission") == "2":
                if d["target"] != str(3-seat) or d.get("kind") != "0" or body.endswith((" navy", " air")):
                    raise ValueError("unexpected subgroup")
                return ms, d["id"], mix
        if body.startswith("fort.mix "):
            if stamp is not None:
                raise ValueError("two plans before a land attack")
            stamp, mix = ms, d
    if stamp is not None:
        raise ValueError("no land group after the changed request")
    return None


def issued(lines, seat, start, group):
    request = dispatch = cancelled = None
    roster = []
    for ms, body, d in decisions(lines, seat):
        if ms < start or d.get("id") != group:
            continue
        if body.startswith("army.attack "):
            if ms != start or request is not None or d["mission"] != "2":
                raise ValueError("different land order")
            request = int(d["size"])
        elif body.startswith("army.release "):
            if cancelled is not None:
                raise ValueError("duplicate release")
            cancelled = int(d["cancelled"])
        elif body.startswith("army.roster "):
            if dispatch is not None and ms != dispatch:
                raise ValueError("duplicate departure")
            dispatch = ms
            roster.extend(d["units"].split(","))
    if not request or len(roster) != len(set(roster)) or not all(x.isdecimal() for x in roster):
        raise ValueError("invalid requested or departing roster")
    return request, dispatch, cancelled, roster


def observe(original, trial, seat, group, start, dispatch, roster):
    """Require an exact replay apart from extra class records, including when no group leaves."""
    tag = f" p{seat} next next.print classic_lua army.march "
    members, removed = {}, set()

    def without_marks():
        for line in trial:
            if tag not in line:
                if f" p{seat} cp unit.death " in line:
                    e = cf.play.pressure.EVENT.match(line)
                    if e and int(e[1]) >= start:
                        removed.add(cf.play.KV(e[5]).get("id"))
                yield line
                continue
            e = cf.play.pressure.EVENT.match(line)
            if not e or not e[5].startswith("classic_lua army.march "):
                raise ValueError("bad observation")
            d = cf.play.KV(e[5].partition(" |")[0])
            if d["id"] != group or int(e[1]) < start:
                continue
            if int(e[1]) != dispatch or int(d["n"]) != len(roster) or int(d["at"]) != len(members)+1:
                raise ValueError("march time or count mismatch")
            for item in d["ids"].split(","):
                uid, name = item.split(":")
                # Historical launches could list a soldier killed since
                # the previous group step. An absent class alone is not
                # enough to explain it. Require the death before this line.
                if uid in members or not name or (name == "-") != (uid in removed):
                    raise ValueError("invalid march member")
                members[uid] = name

    i = 0
    for i, (a, b) in enumerate(zip(original, without_marks(), strict=True), 1):
        if a != b:
            raise ValueError(f"observation changed command or event {i}")
    if not i or list(members) != roster:
        raise ValueError("unobserved or reordered member")
    return i, {uid:name for uid, name in members.items() if name != "-"}


def members_after_upgrades(lines, seat, group, start, team):
    """Map a soldier's successive IDs back to the member who left town.

    The owner learns the new ID at the next roster refresh. Shots can land
    under the new ID before the refresh and under the old ID after it.
    Pass group=None to keep following these soldiers after reassignment.
    """
    classes = dict(team)
    members = {uid: uid for uid in team}
    active = set(members)
    swaps = (line for line in lines if ".swap " in line)
    for ms, body, data in decisions(swaps, seat, prefixes=("army.swap ", "party.swap ", "push.swap ")):
        if ms < start or (group is not None and data["id"] != str(group)):
            continue
        old, new = data["old"], data["new"]
        if old not in members:
            continue  # Joined the group after it marched.
        # Army logs carry the upgraded class. Raid and push logs carry
        # only the ID change. Keep their kill credit without guessing
        # a class for the weapon-specific counters.
        name = data.get("type", "")
        if (old not in active or new in members or not new.isdecimal() or int(new) < 1
                or name == "-" or (body.startswith("army.swap ") and not name)):
            raise ValueError("inconsistent upgrade in the departure roster")
        active.remove(old)
        active.add(new)
        classes[new] = name
        members[new] = members[old]
    return classes, members


def fight(lines, seat, team, start, end, prices, opponents=None, *, group=None, departed=None, follow=False,
          walls=None, structures=False):
    """Honor actual kill credit. Do not attribute other fights to this group."""
    if opponents is None:
        if seat not in (1, 2):
            raise ValueError("identify opponents outside a duel")
        opponents = {3-seat}
    if not team or seat < 1 or not opponents or min(opponents) < 1 or seat in opponents or end <= start:
        raise ValueError("empty dispatch or time window")
    if follow and group is not None:
        raise ValueError("choose a single group or follow reassigned members")
    if departed is not None and ((group is None and not follow) or not 0 <= departed <= start):
        raise ValueError("the roster must precede the combat window")
    if group is not None or follow:
        if iter(lines) is lines:
            lines = list(lines)
        team, member = members_after_upgrades(lines, seat, group, start if departed is None else departed, team)
    else:
        member = {uid: uid for uid in team}
    totals, own, foe, fired, fallen = Counter(), Counter(), Counter(), set(), set()
    first_hit = None
    for ms, player, verb, body, d in escort.events(lines, end):
        if ms < start:
            continue
        if verb == "hit" and player != int(d["owner"]):
            if player == seat and int(d["owner"]) in opponents and d["source"] in team:
                if first_hit is None:
                    first_hit = ms-start
                fired.add(member[d["source"]])
                totals["dealt"] += int(d["hp"])
                if team[d["source"]] in GUNS:
                    totals["gun_damage"] += int(d["hp"])
                    if walls is not None and d["victim"] in walls:
                        totals["wall_damage"] += int(d["hp"])
            elif player in opponents and int(d["owner"]) == seat and d["victim"] in team:
                totals["taken"] += int(d["hp"])
        elif verb == "building.lost" and player in opponents and d["last"] in team and d["built"] == "1":
            totals["buildings"] += 1
            totals["towers"] += d["unit"].startswith("b_guard_tower_")
            if structures:
                totals["barriers"] += d["unit"].startswith(("b_wall_", "b_gate_"))
                totals["farms"] += d["unit"] in ("b_farm", "b_robotic_farm")
        elif verb in ("unit.death", "next.death") and d["unit"] != "pathpoint":
            if player == seat and d["id"] in team:
                if member[d["id"]] in fallen:
                    raise ValueError("duplicate member death")
                fallen.add(member[d["id"]])
                escort.exchange.charge(own, d["unit"], prices)
                totals["guns_lost"] += team[d["id"]] in GUNS
                totals["by_tower"] += any(d["killer"].startswith(f"{p}:b_guard_tower_") for p in opponents)
            elif player in opponents and d.get("last") in team:
                name = "citizen" if d["unit"] in cf.play.pressure.CITIZENS else d["unit"]
                escort.exchange.charge(foe, name, prices)
                totals["citizens"] += name == "citizen"
    result = {k:totals[k] for k in ("dealt", "taken", "gun_damage", "buildings", "towers",
                                    "guns_lost", "by_tower", "citizens")}
    if walls is not None:
        result["wall_damage"] = totals["wall_damage"]
    if structures:
        result.update(barriers=totals["barriers"], farms=totals["farms"],
                      other_buildings=totals["buildings"]-totals["barriers"]-totals["farms"]-totals["towers"])
    return result | dict(first_hit_ms=first_hit, shooters=len(fired), dead=len(fallen),
                         lost=own["military"], killed=foe["military"], exchange=foe["military"]-own["military"])


def score(banks, rows, observers, seconds=300):
    if len(rows) == 0 or seconds <= 0:
        raise ValueError("no pairs or invalid duration")
    prices, banks_seen, keys = escort.exchange.prices(), {1: {}, 2: {}}, set()
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        key = seed, seat, offset = tuple(int(a[k]) for k in ("seed", "seat", "offset"))
        if (key in keys or seat not in (1, 2) or a["policy"] != "home" or b["policy"] != "pikeLine"
                or any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("unpaired assault")
        keys.add(key)
        bank, seen = banks[seat-1], banks_seen[seat]
        found = first(cf.audit.LOG.path_lines(bank/f"rngpikeLine{offset:02}"/str(seed)/"game.log"), seat)
        if not found:
            if b["order_ms"]:
                raise ValueError("new order without a changed plan")
            continue
        start, group, plan = found
        if b["order_ms"] and int(b["order_ms"]) < start:
            raise ValueError("intervention after the effect")
        request = None
        for row, observer in zip((a,b), observers, strict=True):
            arm = row["policy"]
            modules = ("army.lua",)
            trial = cf.audit.load(bank, seed, observer, modules, offset, seen, keep_openings=True)
            base = cf.audit.load(bank, seed, arm, modules if arm == "pikeLine" else (), offset, seen, keep_openings=True)
            if any(x.seat != seat or x.seconds != 9000 for x in (base, trial)):
                raise ValueError("different seat or game time")
            ticks = escort.duel.copper.compare(base.path, trial.path)
            lines = list(cf.audit.LOG.path_lines(base.path/"game.log"))
            size, at, cancelled, roster = issued(lines, seat, start, group)
            if request is not None and request != size:
                raise ValueError("changed initial size")
            request = size
            events, team = observe(lines, cf.audit.LOG.path_lines(trial.path/"game.log"), seat, group, start, at, roster)
            row_out = dict(seed=seed, seat=seat, offset=offset, policy=arm, group=group, start_ms=start, ticks=ticks,
                           events=events, requested=size, before=plan["had"], rams=plan["rams"], wanted=plan["want"],
                           changed=plan["changes"], released_early=cancelled is not None, cancelled=cancelled,
                           march_ms=at, wait_ms=at-start if at else None, listed=len(roster), size=len(team),
                           guns=sum(u in GUNS for u in team.values()), phalanxes=sum(u == "inf04_phalanx" for u in team.values()),
                           value=sum(prices[u] for u in team.values()),
                           members="/".join(f"{uid}:{name}" for uid, name in team.items()))
            if team:
                stop = min(at+seconds*1000, int(row["end_ms"])+1)
                row_out.update(observed_ms=stop-at, **fight(lines, seat, team, at, stop, prices, group=group))
            yield row_out


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("banks", type=Path, nargs=2)
    p.add_argument("pairs", type=Path, help="verified home vs pikeLine games from copper_counterfire")
    p.add_argument("output", type=Path)
    p.add_argument("--observers", nargs=2, default=["readArm","readLine"])
    p.add_argument("--seconds", type=int, default=300)
    args = p.parse_args()
    with args.pairs.open(newline="") as stream:
        games = list(csv.DictReader(stream))
    rows = list(score(args.banks, games, args.observers, args.seconds))
    if not rows:
        raise ValueError("no changed requests")
    cf.panel.write(args.output, rows)
    print(len(rows)//2, "replayed formation changes in", len(games)//2, "games")


if __name__ == "__main__":
    main()
