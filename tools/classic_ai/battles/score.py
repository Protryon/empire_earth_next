"""Validate the two deployments, then score only the ordered encounter roster."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from scenarios import (Battle, BARRACKS, BUILDINGS, COPPER, EARLY, GUN, GUNS, PIKE, TOWER, TOWERS, WALLS,
                       WINGS, cost, matchup, objects, premade, WEAPONS)
import counter_orders


def csv_file(path, rows):
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def require(condition, why):
    if not condition:
        raise ValueError(why)


def fields(line):
    return dict(w.split("=", 1) for w in line.split() if "=" in w)


def fingerprint(values):
    return hashlib.sha256(json.dumps(values, sort_keys=True).encode()).hexdigest()


def enlist(battle, sites, roster, arrivals=None):
    require(set(sites) == {1, 2} and sites[1] == sites[2], "different or missing staging sites")
    x, y, dx, dy = sites[1]
    require((dx, dy) in ((0, 1), (1, 0)), "unexpected direction")
    expected = Counter((seat, name, x+i*dx-j*dy, y+i*dy+j*dx, due*1000)
                       for seat, name, i, j, due in battle.deployment() if arrivals is not None or not due)
    actual = Counter((*unit, (arrivals or {}).get(i, 0)) for i, unit in roster.items())
    require(actual == expected, "wrong deployment, ownership, time or starting position")


def max_hp(name, epoch):
    # Three starting-age upgrades each add half the base Barracks HP.
    hp = int(objects()[name]["mHitPoints"])
    if name == BARRACKS:
        return hp + (hp//2) * ((epoch >= 4) + (epoch >= 8) + (epoch >= 12))
    return hp


def crew_start(battle, seat, data):
    """Check current HP, reported maximum and attack separately for the early fixtures."""
    current, maximum, attack = (int(data[k]) for k in ("hp", "max", "attack"))
    if battle.epoch in (2, 3) and set(battle.attack).intersection(COPPER):
        # economy.civ occupies seat 1 and Germany occupies seat 2.
        # All German Bronze workers spawn with one HP above the
        # reported limit. Do not accept a tolerance for any other unit.
        profile = {(2, 1): (65, 65, 5), (2, 2): (84, 84, 5),
                   (3, 1): (110, 110, 8), (3, 2): (130, 129, 8)}
        require((current, maximum, attack) == profile[battle.epoch, seat], "unexpected early repair crew")
    elif (battle.epoch in (3, 5, 8) and seat == 2 and battle.seat == 1 and battle.repair
          and set(battle.attack).intersection(GUNS) and premade(battle) == "Germany"):
        # The German crew also spawns one point over its displayed
        # maximum in Industrial. Keep the actual and reported values separate.
        profile = {3: (130, 129, 8), 5: (174, 174, 10), 8: (220, 219, 12)}
        require((current, maximum, attack) == profile[battle.epoch], "unexpected siege repair crew")
    else:
        require(current == maximum, "unexpected starting health")
    return current


def heartbeat(total, parts, seat, roster, dead, epoch, crew_hp=None, guard_hp=None):
    live = {i for i, u in roster.items() if u[0] == seat and i not in dead}
    units = [tuple(map(int, item.split(":"))) for part in parts for item in part.split(",") if item]
    require(len(units) == total == len(live) and {u[0] for u in units} == live, "death log and roster disagree")
    def limit(i):
        name = roster[i][1]
        if name == PIKE and guard_hp:
            return guard_hp
        return crew_hp if name == "citizen" and crew_hp else max_hp(name, epoch)
    require(all(len(u) == 4 and 0 < u[1] <= limit(u[0]) for u in units),
            "invalid survivor state")
    return units


def crossings(battle, site, roster, samples, until):
    """Measure the original wall line. A unit can also round the end of a wall."""
    x, y, dx, dy = site
    def forward(px, py):
        return ((px-x)*dx + (py-y)*dy)*battle.facing

    line = {forward(px, py) for _, name, px, py in roster.values() if name in WALLS}
    require(len(line) <= 1, "walls in multiple ranks")
    crossed = {}
    if line:
        plane, = line
        for t, units in sorted(samples):
            if t > until:
                break
            for i, _, px, py in units:
                if roster[i][0] == battle.seat and forward(px, py) > plane:
                    crossed.setdefault(i, t)
    return dict(beyond_wall=int(bool(crossed)), beyond_count=len(crossed),
                beyond_guns=sum(roster[i][1] in GUNS for i in crossed), beyond_ms=min(crossed.values(), default=None))


# Normal prices in food and iron, followed by the completed Phalanx
# profile at release. The scenario is limited to the Middle Ages.
GUARD_PROFILE = {
    "stock": ((), (155, 24, 60)),
    "attack": (((1, 60), (1, 120)), (155, 31, 60)),
    "line": (((1, 60), (1, 120), (9, 60), (9, 120), (14, 60)), (201, 31, 66)),
}


# Both seats pay the same cumulative wood and gold, with no combat perks.
RANGE_COST = (0, 100, 301)
RANGE_REACH = (700, 805, 910)


def trace(lines, battle, engine, end):
    settings = battle.settings()
    scripts, starts, sites, orders, roster, deaths, pulses = {}, {}, {}, {}, {}, {}, {}
    chunks, live_before, releases = {}, {}, {}
    opening, arrivals, present = {}, {}, {}
    hits, checks, events = [], [], []
    splash, lethal = [], {}
    costs = Counter()
    riders, moves, receipt = {}, {}, None
    repair_order = None
    arm = battle.range_trial
    launch = 140000 if battle.gun_levels else 65000 if arm else 303000 if battle.guard_upgrades else 3000
    levels = dict(zip((battle.seat, 3-battle.seat), battle.gun_levels))
    orders_paid, batteries = Counter(), {}
    purchases, profile = GUARD_PROFILE.get(battle.guard_upgrades, ((), ()))
    guard_paid, guard_count, guard_launch = 0, 0, None
    charges = []
    improvement = paid = battery = None
    defense = spent = towers = None
    blades = escort = None
    crew_stats = None
    crew_hp = None
    first_order, contact, unrelated = None, None, []
    for raw in lines:
        line = raw.removeprefix("debugstring ").partition(" |")[0].rstrip()
        require("next.error" not in line and "budget exceeded" not in line, "script error")
        if not line.startswith("EE-AI ") or line.startswith("EE-AI engine "):
            continue
        _, stamp, player, group, code, *words = line.split()
        t, seat = int(stamp), int(player[1:])
        if group == "sim" and code == "hash":
            require(seat == 0 and (not checks or 9000 <= t - checks[-1][0] <= 11000), "dropped simulation check")
            if not checks:
                require(not roster and fields(line).get("units", "").startswith("2/"),
                        "arena must start with just two capitals")
            checks.append((t, words))
            continue
        damage = group == "combat" and code in ("hit", "own_hit")
        if seat not in (1, 2) and not damage:
            continue
        data = fields(line)
        if code == "next.script":
            require(seat not in scripts, "duplicate script")
            scripts[seat] = data["name"]
        elif code == "start" and group == "cp":
            require(seat not in starts and data["cheats"] == "none" and data["cheating"] == "0"
                    and data["cost100"] == "100" and data["difficulty"] == "1" and data["personality"] == "balanced",
                    "nonstandard cost or cheats")
            starts[seat] = data["engine"]
        elif code == "next.print" and words and words[0].startswith("battle."):
            tag = words[0]
            if tag == "battle.site":
                require(data["token"] == settings["token"] and seat not in sites, "wrong scenario token or reload")
                sites[seat] = tuple(int(data[k]) for k in ("x", "y", "dx", "dy"))
            elif tag == "battle.unit":
                i, name = int(data["id"]), data["type"]
                require(i not in roster and i > 0, "duplicate unit")
                if "due" in data:
                    due = int(data["due"])
                    require(len(orders) == 2 and seat != battle.seat and due > 0 and
                            due <= t < due+2200 and battle.arrivals, "unexpected or mistimed reinforcement")
                    arrivals[i] = due
                else:
                    require(not orders, "late unit")
                base = objects()[name]
                stats = int(data["max"]), int(data["attack"])
                expected = max_hp(name, battle.epoch), int(base["mAttack"])
                starting_hp = stats[0]
                if name == "citizen":
                    # The civilization and starting age have already
                    # upgraded these workers. Compare their exact stats
                    # across the whole crew and every paired deployment.
                    require(seat != battle.seat and stats[0] >= expected[0] and stats[1] >= expected[1],
                            "invalid repair worker")
                    crew_stats = crew_stats or stats
                    expected = crew_stats
                    crew_hp = starting_hp = crew_start(battle, seat, data)
                require(int(data["hp"]) == starting_hp and stats == expected and
                        int(data["range"]) == round(100*float(base["mRange"])), "unexpected health, attack or range")
                roster[i] = (seat, name, int(data["x"]), int(data["y"]))
            elif tag == "battle.defense":
                require(battle.tower_range and seat != battle.seat and spent is None
                        and defense == (t, int(data["id"])) and t < 3000 and data["stone"] == "175",
                        "wrong tower payment")
                spent = t
            elif tag == "battle.towers":
                require(battle.tower_range and seat != battle.seat and towers is None and seat not in orders
                        and int(data["n"]) == battle.defense.count(TOWER) and data["range"] == "600",
                        "wrong tower range")
                towers = t
            elif tag == "battle.blades":
                require(arm == "attack" and seat == battle.seat and blades is None and t < 3000
                        and improvement == (t, int(data["id"])) and data["food"] == data["iron"] == "60",
                        "wrong escort payment")
                blades = t
            elif tag == "battle.escort":
                require(arm == "attack" and seat == battle.seat and escort is None and seat not in orders
                        and int(data["n"]) == battle.attack.count(PIKE) and data["attack"] == "28",
                        "wrong escort attack")
                escort = t
            elif tag == "battle.paid":
                require(arm and seat == battle.seat and paid is None and improvement == (t, int(data["id"]))
                        and data["wood"] == data["gold"] == "100", "wrong range payment")
                paid = t
            elif tag == "battle.duel":
                side = battle.attack if seat == battle.seat else battle.defense
                require(levels and seat not in batteries and seat not in orders
                        and int(data["n"]) == side.count(GUN) and orders_paid[seat] == levels[seat]
                        and int(data["range"]) == RANGE_REACH[levels[seat]], "wrong counterbattery range")
                batteries[seat] = t
            elif tag == "battle.battery":
                require(arm and seat == battle.seat and battery is None and seat not in orders
                        and int(data["n"]) == battle.attack.count(GUN)
                        and int(data["range"]) == (805 if arm == "ready" else 700), "wrong launch range")
                battery = t
            elif tag == "battle.go":
                require(seat not in orders and launch <= t < launch + 1500, "invalid start")
                enlist(battle, sites, roster)
                if not orders:
                    opening = roster.copy()
                orders[seat] = data["policy"]
                releases[seat] = t
            elif tag == "battle.repair":
                tower = int(data["tower"])
                require(repair_order == (t, seat, data["tower"], data["n"])
                        and roster[tower][0] == seat and roster[tower][1] in TOWERS and tower not in deaths
                        and 0 < int(data["hp"]) < max_hp(roster[tower][1], battle.epoch),
                        "missing or invalid tower repair order")
                repair_order = None
                costs["repairs"] += 1
                events.append(line)
            elif tag == "battle.rider":
                i, target, side = (int(data[k]) for k in ("id", "target", "side"))
                require(seat != battle.seat and orders[seat] in WINGS and i not in riders and i not in deaths
                        and roster[i][0] == seat and (target == 0 if orders[seat] in EARLY else
                                                      roster[target][0] == battle.seat and roster[target][1] in GUNS)
                        and side in (-1, 0, 1), "invalid mounted sortie")
                riders[i] = (t, side)
                events.append(line)
            elif tag in ("battle.cross", "battle.motion"):
                require(seat == battle.seat and orders.get(seat) in ("tower_stop", "tower_cross"),
                        "unexpected tower lane data")
                events.append(line)
            elif tag == "battle.live":
                require(seat in orders and t >= pulses.get(seat, 0), "out-of-order pulse")
                if seat not in pulses:
                    require(t == releases[seat], "dropped initial pulse")
                elif t != pulses[seat]:
                    require(5000 <= t - pulses[seat] < 6500, "dropped pulse")
                pulses[seat] = t
                key = t, seat
                live_before.setdefault(key, set(deaths))
                if battle.arrivals:
                    present.setdefault(key, set(roster))
                n, items = chunks.setdefault(key, (int(data["total"]), []))
                require(int(data["total"]) == n, "inconsistent roster chunks")
                items.append(data["units"])
            else:
                raise ValueError(f"invalid deployment or unexpected marker {tag}")
        elif code == "next.cmd" and words[:1] == ["improve"] and levels:
            require(orders_paid[seat] < levels[seat] and t < 3000
                    and roster[int(data["first"])][:2] == (seat, GUN)
                    and data["b"] == "11" and data["result"] == "ok" and data["n"] == "1",
                    "unexpected catapult purchase")
            orders_paid[seat] += 1
            expense = RANGE_COST[orders_paid[seat]]
            stock = fields(raw.partition(" |")[2])
            require(int(stock["w"]) == 15000-expense and int(stock["g"]) == 10000-expense,
                    "wrong catapult price")
            events.append(line)
        elif code == "next.cmd" and words[:1] == ["improve"] and battle.guard_upgrades:
            require(seat != battle.seat and t < 3000 and guard_count < len(purchases)
                    and roster[int(data["first"])][:2] == (seat, PIKE), "unexpected guard purchase")
            attribute, price = purchases[guard_count]
            guard_count += 1
            guard_paid += price
            stock = fields(raw.partition(" |")[2])
            require(data["b"] == str(attribute) and data["n"] == "1" and data["result"] == "ok"
                    and int(stock["f"]) == 15000-guard_paid and int(stock["i"]) == 10000-guard_paid,
                    "wrong Phalanx upgrade or price")
            events.append(line)
        elif code == "next.cmd" and words and words[0] == "improve" and arm:
            i = int(data["first"])
            melee = seat == battle.seat and arm == "attack"
            require(data["b"] == ("1" if melee else "11") and data["result"] == "ok" and data["n"] == "1",
                    "unexpected improvement")
            if seat == battle.seat:
                require(arm in ("late", "ready", "attack") and improvement is None
                        and roster[i][:2] == (seat, PIKE if melee else GUN),
                        "unexpected battery order")
                improvement = t, i
            else:
                require(battle.tower_range and defense is None and roster[i][:2] == (seat, TOWER),
                        "unexpected tower order")
                defense = t, i
        elif code == "next.cmd" and words[:1] == ["improve"]:
            raise ValueError("unrequested improvement")
        elif code == "next.cmd" and words and words[0] == "repair":
            require(battle.repair and seat != battle.seat and seat in orders and repair_order is None
                    and roster[int(data["first"])][:2] == (seat, "citizen") and int(data["first"]) not in deaths
                    and 0 < int(data["n"]) <= battle.defense.count("citizen"), "unexpected repair crew")
            if data["result"] == "ok":
                repair_order = t, seat, data["a"], data["n"]
        elif code == "next.cmd" and words and words[0] in ("attack", "move"):
            require(seat in orders, "order before deployment")
            if seat != battle.seat:
                receipt = t, words[0], data
            if (seat != battle.seat and words[0] == "move" and data["result"] == "ok" and
                    data.get("n") == "1"):
                moves.setdefault(t, []).append(int(data["first"]))
            if data["result"] == "ok" and seat == battle.seat:
                if first_order is None:
                    first_order = t
                costs["orders"] += 1
            events.append(line)
        elif code == "next.print" and words[:1] == ["classic_lua"]:
            if words[1:2] == ["test.equipment"]:
                require(profile and seat != battle.seat and guard_launch is None and seat not in orders
                        and guard_count == len(purchases) and int(data["n"]) == battle.defense.count(PIKE)
                        and int(data["hp"]) == profile[0]
                        and tuple(int(data[k]) for k in ("max", "attack", "speed")) == profile,
                        "missing or unfinished Phalanx upgrades")
                guard_launch = t
                events.append(line)
            if words[1:2] == ["test.charge"]:
                target, n = int(data["gun"]), int(data["n"])
                require(orders.get(seat) == "charge_gun" and seat != battle.seat
                        and receipt and receipt[:2] == (t, "attack") and receipt[2]["result"] == "ok"
                        and int(receipt[2]["a"]) == target and int(receipt[2]["n"]) == n
                        and roster[target][0] == battle.seat and roster[target][1] in GUNS and target not in deaths
                        and 0 < n <= sum(u[0] == seat and u[1] not in BUILDINGS and i not in deaths
                                        for i, u in roster.items()), "invalid charge order")
                receipt = None
                charges.append((target, n))
                events.append(line)
            if seat == battle.seat and len(words) > 1 and words[1].startswith("fort."):
                costs[words[1]] += 1
            if words[1:2] in (["siege.respond"], ["siege.form"]):
                require(seat != battle.seat and battle.response in ("hunt", "trial"), "unexpected militia activation")
            if words[1:2] == ["siege.respond"]:
                if "selected" in data:
                    counter_orders.check(t, data, receipt)
                    receipt = None
                else:
                    require(0 <= int(data["cavalry"]) <= int(data["sent"]), "bad counter count")
                costs["counter_orders"] += 1
                costs["mounted_orders"] += int(data["cavalry"]) > 0
            elif words[1:2] == ["siege.form"]:
                # The live militia issues individual moves immediately before
                # reporting a formation. Count each rider only on its first
                # sortie, including when it is later recalled and sent again.
                n = int(data["sent"])
                sent = moves.pop(t, [])[-n:]
                require(0 < n <= int(data["guard"]) and n == len(sent) == len(set(sent)) and
                        all(i in roster and roster[i][0] == seat and i not in deaths for i in sent),
                        "formation without matching rider moves")
                for i in sent:
                    riders.setdefault(i, (t, None))
                costs["formations"] += 1
                costs["sent"] += n
            events.append(line)
        elif damage:
            a, b, hp = int(data["source"]), int(data["victim"]), int(data["hp"])
            if a not in roster or b not in roster:
                if a in roster or b in roster:
                    unrelated.append(t)
                continue
            require(len(orders) == 2 and roster[a][0] == seat and roster[b][0] == int(data["owner"]),
                    "damage before release or inconsistent hit owner")
            require(hp > 0 and b not in deaths and b not in lethal, "invalid hit")
            require((code == "own_hit") == (seat == roster[b][0]), "wrong damage category")
            if code == "own_hit":
                # A projectile can also splash its own launcher at short range.
                require(data.get("lethal") in ("0", "1") and
                        float(objects()[roster[a][1]]["mFriendlyDamageFactor"]) > 0, "invalid friendly damage")
                splash.append((t, a, b, hp))
                if data["lethal"] == "1":
                    lethal[b] = (t, a)
            else:
                hits.append((t, a, b, hp))
                if contact is None:
                    contact = t
            events.append(line)
        elif code in ("unit.death", "building.lost", "next.death"):
            i = int(data["id"])
            if i not in roster:
                continue
            require(len(orders) == 2 and i not in deaths and roster[i][:2] == (seat, data["unit"]),
                    "premature, duplicate or mismatched loss")
            require((code == "building.lost") == (roster[i][1] in BUILDINGS), "wrong loss category")
            if code == "next.death":
                # Citizens have a killer class but no last attacker ID.
                # Use the exact hit at death, never a nearby fighter.
                source = next((src for ms, src, victim, _ in reversed(hits) if ms == t and victim == i), 0)
                require(data["unit"] == "citizen" and (source or i in lethal), "missing lethal citizen hit")
            else:
                source = int(data["last"])
            deaths[i] = (t, source)
            if data.get("killer", "").startswith("0:"):
                unrelated.append(t)
            events.append(line)
    require(scripts == starts == {1: engine, 2: engine}, "wrong battle scripts")
    require(orders == dict(enumerate(settings["orders"], 1)), "wrong policy in battle")
    if levels:
        require(batteries == releases, "missing gun stats at release")
    if profile:
        require(guard_launch == releases[3-battle.seat], "missing defenders at release")
    if arm:
        require(battery == releases[battle.seat], "missing battery at release")
        if arm == "attack":
            require(blades is not None and escort == battery, "missing escort upgrade at release")
        if battle.tower_range:
            require(spent is not None and towers == releases[3-battle.seat], "missing tower upgrade at release")
        if arm in ("ready", "late"):
            require(paid is not None and (paid < 3000 if arm == "ready" else paid == battery),
                    "missing or mistimed range purchase")
    if battle.arrivals:
        enlist(battle, sites, roster, arrivals)
        for key, existing in present.items():
            live_before[key].update(roster.keys()-existing)
    require(len(pulses) == 2 and all(0 <= end-t < 6500 for t in pulses.values()), "missing final pulse")
    sample = [(key[0], heartbeat(count, items, key[1], roster, live_before[key], battle.epoch,
                                crew_hp, profile[0] if profile and key[1] != battle.seat else None))
              for key, (count, items) in chunks.items()]
    require(checks and 0 <= checks[0][0] < 1000 and 0 <= end-checks[-1][0] < 11000, "incomplete hash trace")
    # The death record retains the last hostile attacker or zero. A
    # confirmed finishing blow on this tick supersedes that stale credit.
    for victim, (stamp, source) in lethal.items():
        require(victim in deaths and deaths[victim][0] == stamp, "unmatched lethal friendly damage")
        last = deaths[victim][1]
        require(last == 0 or (last in roster and roster[last][0] != roster[victim][0]),
                "outside killer on friendly loss")
        deaths[victim] = (stamp, source)
    require(repair_order is None, "missing repair marker")
    row = summarize(battle, roster, hits, deaths, unrelated, end)
    row.update(guard_upgrades=battle.guard_upgrades, improved_cost=guard_paid*2,
               charged=len(charges), guns_targeted=len({i for i, _ in charges}),
               first_charge=charges[0][1] if charges else None)
    if "citizen" in battle.defense:
        row["repair_orders"] = costs["repairs"]
        opening = opening, crew_stats
    for side, prefix in ((battle.seat, "own"), (3-battle.seat, "defense")):
        row[prefix+"_damage"] = sum(hp for _, a, _, hp in splash if roster[a][0] == side)
        row[prefix+"_lethal"] = sum(roster[i][0] == side for i in lethal)
    row.update(crossings(battle, sites[1], roster, sample, row["engagement_ms"]))
    row["site"] = ",".join(map(str, sites[1]))
    row.update(rider_metrics(battle, roster, hits, deaths, riders))
    row.update(first_contact(battle.seat, roster, hits, deaths, row["engagement_ms"]))
    row.update(range_trial=arm, range_paid_ms=paid, tower_paid_ms=spent, attack_paid_ms=blades,
               attacker_ms=releases[battle.seat], defender_ms=releases[3-battle.seat],
               first_order=first_order, first_hit=contact, orders=costs["orders"], volleys=costs["fort.volley"],
               recalls=costs["fort.withdraw"], counter_orders=costs["counter_orders"],
               formations=costs["formations"], formation_orders=costs["sent"],
               mounted_orders=costs["mounted_orders"], checks=len(checks), initial=fingerprint([sites[1], opening, checks[0]]),
               replay=fingerprint([checks, events, chunks_as_rows(chunks)]))
    return row


def chunks_as_rows(chunks):
    return [[t, seat, n, items] for (t, seat), (n, items) in chunks.items()]


def first_contact(seat, roster, hits, deaths, until):
    """Distinguish losses on approach from attackers who died without ever connecting."""
    active = {uid for uid, u in roster.items() if u[0] == seat}
    outgoing = {}
    for at, source, target, damage in hits:
        if at <= until and damage > 0 and source in active and target not in active:
            outgoing.setdefault(source, at)
    first = min(outgoing.values(), default=None)
    fallen = {uid: t for uid, (t, _) in deaths.items() if uid in active and t <= until}
    before = until + 1 if first is None else first
    received = sum(hp for at, source, target, hp in hits
                   if at < before and target in active and source not in active)
    return dict(first_attack_hit_ms=first, attack_hitters=len(outgoing),
                lost_before_contact=sum(at < before for at in fallen.values()),
                damage_before_contact=received, lost_without_hit=len(fallen.keys() - outgoing.keys()))


def rider_metrics(b, roster, hits, deaths, riders):
    """Count unique actual hits. Being ordered close to a gun is not contact."""
    guns = {i for i, u in roster.items() if u[0] == b.seat and u[1] in GUNS}
    guard = {i for i, u in roster.items() if u[0] == b.seat} - guns
    families = {"mounted_archer", "lancer", "curiassier", "mounted_spear"}
    mounted = {i for i, u in roster.items() if u[0] != b.seat and objects()[u[1]]["mFamily"] in families}
    require(set(riders) <= mounted, "non-rider on sortie")
    struck, intercepted, after_launch = {}, {}, set()
    for t, a, v, _ in hits:
        if a in mounted and v in guns:
            struck.setdefault(a, t)
            if a in riders and t >= riders[a][0]:
                after_launch.add(a)
        if a in guard and v in mounted:
            intercepted.setdefault(v, t)
    return dict(mounted=len(mounted), launched=len(riders), detoured=sum(bool(side) for _, side in riders.values()),
                sides_used=len({side for _, side in riders.values() if side}),
                already_hit=sum(intercepted.get(i, t) < t for i, (t, _) in riders.items()),
                launch_ms=min((t for t, _ in riders.values()), default=None),
                first_gun_hit_ms=min(struck.values(), default=None), riders_hit=len(struck),
                wing_hit=len(after_launch),
                stopped=sum(i in deaths and i not in struck for i in mounted),
                hit_first=sum(i in struck and (i not in intercepted or struck[i] < intercepted[i]) for i in mounted),
                rider_losses=len(mounted & deaths.keys()))


def summarize(b, roster, hits, deaths, unrelated, end):
    own = {i for i, u in roster.items() if u[0] == b.seat}
    enemy = set(roster) - own
    by_type = {i: u[1] for i, u in roster.items()}
    guns = {i for i in own if by_type[i] in GUNS}
    towers = {i for i in enemy if by_type[i] in TOWERS}
    walls = {i for i in enemy if by_type[i] in WALLS}
    back = {i for i in enemy if by_type[i] == BARRACKS}
    crew = {i for i in enemy if by_type[i] == "citizen"}
    guards = enemy - towers - walls - back - crew
    fallen = set(deaths)

    def last(ids):
        return max(deaths[i][0] for i in ids) if ids and ids <= fallen else None

    def loss(ids):
        return cost([by_type[i] for i in ids & fallen])

    # Once either force has no combatants, a surviving group can wander
    # towards an unrelated town. Keep damage between roster IDs only.
    captured, wiped = last(guards | towers | back), last(own)
    until = min(t for t in (captured, wiped, end) if t is not None)
    require(not any(t <= until for t in unrelated), "other units involved during engagement")
    require(all(source in roster for t, source in deaths.values() if t <= until),
            "outside killer during engagement")
    dead_at = {i for i, (t, _) in deaths.items() if t <= until}
    # Losses from shells already in flight still count if both IDs belong
    # to the engagement. Discard later deaths to the unrelated towns.
    fallen = dead_at | {i for i, (_, source) in deaths.items() if source in roster}
    first_tower = min((deaths[i][0] for i in towers & fallen), default=None)
    breach = min((deaths[i][0] for i in walls & fallen), default=None)
    cleared = last(towers)
    held = last(own)
    target = last(guards | towers)
    outcome = "mutual" if target and held else "clear" if target else "lost" if held else "time"
    own_cost, foe_cost = loss(own), loss(guards)
    vs = matchup(b.attack[0], b.defense[0])
    built = towers | walls | back
    def formation(side):
        return " ".join(f"{k}*{n}" for k,n in Counter(side).items())

    extra = {}
    if b.gun_levels:
        defending = {i for i in guards if by_type[i] == GUN}
        for side, level, src, dst in (("attack", b.gun_levels[0], guns, defending),
                                      ("defense", b.gun_levels[1], defending, guns)):
            extra[side+"_level"] = level
            extra[side+"_price"] = 2 * RANGE_COST[level]
            extra[side+"_guns_lost"] = len(src & fallen)
            extra[side+"_counterfire"] = sum(h for t, a, v, h in hits if t <= until and a in src and v in dst)
    if crew:
        # A tower that absorbs more than its initial health must have
        # recovered at least the difference. Exclude any friendly fire.
        damage = Counter()
        for _, src, victim, hp in hits:
            if src in own and victim in towers:
                damage[victim] += hp
        extra.update(crew=len(crew), crew_lost=len(crew & fallen),
                     restored_min=sum(max(0, damage[i]-max_hp(by_type[i], b.epoch)) for i in towers))
    return dict(**extra, label=b.label, seed=b.seed, epoch=b.epoch, seat=b.seat, facing=b.facing, gap=b.gap, width=b.width,
                order=b.order, response=b.response, unit=b.attack[0], opposing=b.defense[0],
                attacking=formation(b.attack), defending=formation(b.defense),
                weight=vs["counter_weight"], percent=vs["family_pct"], start=cost(b.attack),
                defense=cost(b.defense), men=len(own), guns=len(guns), guards=len(guards), towers=len(towers),
                walls=len(walls), outcome=outcome, end_ms=end, clear_ms=target, wiped_ms=held,
                first_tower_ms=first_tower, towers_ms=cleared, breach_ms=breach,
                engagement_ms=until, breached=int(breach is not None), rear=len(back), rear_ms=last(back),
                rear_hit=int(any(a in own and v in back for _, a, v, _ in hits)), rear_kill=int(last(back) is not None),
                rear_damage=sum(h for _, a, v, h in hits if a in own and v in back),
                towers_down=len(towers & fallen), walls_down=len(walls & fallen), lost=len(own & fallen),
                guns_lost=len(guns & fallen), guards_lost=len(guards & fallen), own_cost=own_cost,
                guards_cost=foe_cost, structures_cost=loss(built),
                military_net=foe_cost-own_cost, total_net=foe_cost+loss(built)+loss(crew)-own_cost,
                tower_to_escort=sum(h for _, a, v, h in hits if a in towers and v in own-guns),
                tower_to_gun=sum(h for _, a, v, h in hits if a in towers and v in guns),
                guards_to_gun=sum(h for _, a, v, h in hits if a in guards and v in guns),
                gun_to_tower=sum(h for _, a, v, h in hits if a in guns and v in towers),
                gun_to_wall=sum(h for _, a, v, h in hits if a in guns and v in walls),
                gun_to_rear=sum(h for _, a, v, h in hits if a in guns and v in back),
                gun_to_guard=sum(h for _, a, v, h in hits if a in guns and v in guards),
                tower_kills=sum(deaths[i][1] in towers for i in own & fallen),
                dealt=sum(h for _, a, v, h in hits if a in own and v in enemy),
                received=sum(h for _, a, v, h in hits if a in enemy and v in own))


def checked_report(path, battle, seconds):
    require(json.loads((path / "case.json").read_text()) == json.loads(json.dumps(battle.record())), "case mismatch")
    engine = json.loads((path / "run.json").read_text())["engine"]
    report = json.loads((path / "report.json").read_text())
    setup = report["setup"]
    require(report["exit_code"] == 0 and report["outcome"] == "time-cap" and
            seconds*1000 <= report["game_ms"] < seconds*1000+1000, "incomplete simulation")
    require(setup["seed"] == battle.seed and setup["engine"] == setup["local_ai"] == engine and
            Path(setup["local_civ"]).name == "economy.civ" and
            setup["opponent_civ"] == premade(battle) and
            setup["game_seconds"] == seconds and setup["cheats"] == "none" and setup["pt_rate"] == 44 and
            setup["computers"] == 1 and setup["personality"] == "balanced" and
            {p["index"]: p["epoch"] for p in report["players"]} == {1: battle.epoch, 2: battle.epoch},
            "wrong battle settings")
    return engine, report["game_ms"]


def score_one(path, battle, seconds):
    engine, end = checked_report(path, battle, seconds)
    with (path / "trace").open() as lines:
        return trace(lines, battle, engine, end)


def siege_panel(root, cases, seconds):
    """Rescore a fixed schedule only with the recorded attacking script."""
    setup = json.loads((root / "setup.json").read_text())
    actual = [Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    require(setup["seconds"] == seconds and actual == cases, "unexpected siege schedule or time limit")
    digest = hashlib.sha256((root / "trial_siege.lua").read_bytes()).hexdigest()
    require(digest == setup["harness"]["trial_siege.lua"], "siege script changed")
    return score(root, quiet=True)


def score(root, *, quiet=False):
    setup = json.loads((root / "setup.json").read_text())
    require(set(setup.get("arena", {})) == {"Plains.rmv", "Plains Small.rmv", "Tourney Common Initial Units.rmv"},
            "missing arena metadata")
    games = [Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    require(games and len(games) == json.loads((root / "elapsed.json").read_text())["games"], "incomplete schedule")
    rows, starts, repeats, sites = [], {}, {}, {}
    for i, battle in enumerate(games):
        folder = root / f"{i:05}"
        try:
            row = score_one(folder, battle, setup["seconds"])
            if battle.footprint:
                key = battle.seed, battle.epoch, battle.gap, battle.footprint
                require(sites.setdefault(key, row["site"]) == row["site"], "different staging sites in comparison")
            start = (battle.seed, battle.epoch, battle.seat, tuple(battle.deployment()))
            require(starts.setdefault(start, row["initial"]) == row["initial"], "different initial states")
            require(repeats.setdefault(battle.encounter(), row["replay"]) == row["replay"], "non-repeatable engagement")
        except (ValueError, KeyError, OSError) as exc:
            raise ValueError(f"{folder}: {exc}") from exc
        rows.append(dict(index=i) | row)
    if any("attack_level" in row for row in rows):
        for row in rows:
            for side in ("attack", "defense"):
                for suffix in ("level", "price", "guns_lost", "counterfire"):
                    row.setdefault(side + "_" + suffix, None)
    if any("crew" in row for row in rows):
        # A replay file can mix encounters with and without workers.
        for row in rows:
            if "crew" not in row:
                row.update(crew=0, crew_lost=0, repair_orders=0, restored_min=0)
    csv_file(root / "engagements.csv", rows)
    csv_file(root / "matchups.csv", [matchup(a, b) for a in WEAPONS for b in WEAPONS])
    if not quiet:
        print(f"{len(games)} verified encounters, {len(starts)} starting positions, "
              f"{len(games)-len(repeats)} exact repeats")
    return rows


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    score(p.parse_args().root)
