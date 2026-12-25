"""Verify tower sites, gate coverage and siege opportunities on paired Classic games."""
import argparse
from collections import Counter, defaultdict
from itertools import zip_longest
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_frontier as frontier
import copper_pursuit as pursuit
import playtest_walls as play

panel, audit = frontier.panel, frontier.audit
OBSERVE = ("fort.seen", "fort.post", "fort.start", "fort.gate", "fort.option")
FORT = ("army.lua", "build.lua")
ARMS = {"outerpost": FORT, "frontgate": FORT, "firstgun": (*FORT, "units.lua"), "fundgun": (*FORT, "units.lua")}
ARMS.update(gunview=ARMS["firstgun"], fundview=ARMS["fundgun"])
ARMS["sparegun"] = ARMS["fundgun"]
ARMS["guardgate"] = ARMS["fundgun"]
ARMS["fundgate"] = ARMS["fundgun"]
ARMS["readygun"] = ARMS["fundgun"]
ARMS["twingun"] = ARMS["fundgun"]
ARMS["lineview"] = ARMS["fundgun"]
FIRE = ("fort.fire", "fort.hold")
BATTERY = ("fort.volley", "fort.passage")
ESCORT = (*BATTERY, "fort.rescue", "fort.wait", "fort.extend", "fort.follow", "fort.continue", "fort.adjust")
FOLLOW = {"mend": ("outerpost", "fort.mend"), "wing": ("outerpost", "fort.wing"),
          "shell": ("fundview", FIRE), "shoot": ("gunview", FIRE),
          "covergun": ("gunview", BATTERY), "bringgun": ("fundview", BATTERY),
          "screengun": ("fundview", BATTERY), "battery": ("fundview", BATTERY),
          "crossgun": ("fundview", BATTERY), "towerlead": ("fundview", BATTERY),
          "gunmix": ("fundview", "fort.mix"), "batterycap": ("fundview", "fort.mix"),
          "prepgap": ("fundview", ESCORT), "charge": ("fundview", ESCORT),
          "watchgap": ("fundview", ESCORT),
          "staygoal": ("fundview", ESCORT), "readyfire": ("readygun", ESCORT),
          "gatewatch": ("fundgate", ESCORT),
          "gap": ("fundview", FIRE), "opengap": ("gunview", FIRE)}
ARMS.update({trial: ARMS[base] for trial, (base, _) in FOLLOW.items()})
for mode, (_, trigger) in FOLLOW.items():
    if trigger in (FIRE, BATTERY, ESCORT):
        ARMS[mode] += ("lib/groups.lua",)


def xy(point):
    x, y = map(int, point.split(","))
    return x, y


def direction(d):
    x, y = xy(d["site"])
    a, b = xy(d["gate"])
    tx, ty = xy(d["home"])
    dx, dy = xy(d["normal"])
    if (not 1 <= dx*dx+dy*dy <= 2 or (x-a)*dx+(y-b)*dy <= 0 or
            (tx-a)*dx+(ty-b)*dy >= 0 or (x-a)*dy == (y-b)*dx):
        raise ValueError("not outside the gate or in the road")
    if d["old"] != "-1,-1":
        ox, oy = xy(d["old"])
        if (ox-a)*dx+(oy-b)*dy > 0:
            raise ValueError("already facing out")


def observation(lines, seat):
    """Check every placement proposal and collect a point sample of actual finished towers."""
    times, options, posts = {}, defaultdict(list), defaultdict(dict)
    gates, starts, decisions = [], [], []
    route = None
    for ms, label, d in pursuit.events(lines, seat, (*OBSERVE, "wall.gate", "wall.build", "fort.face", "fort.battery")):
        if label == "wall.build" and d["result"] == "ok":
            route = tuple(map(xy, d["at"].split("-")))
        elif label == "wall.gate":
            if route is None:
                raise ValueError("gate without a wall")
            gates.append((ms, xy(d["at"]), route))
            route = None
        elif label == "fort.start":
            starts.append((ms, d))
        elif label == "fort.face":
            direction(d)
            decisions.append((ms, label, d))
        elif label == "fort.battery":
            if int(d["army"]) < 16 or not d["class"].startswith("gun_siege") or int(d["wall"]) <= 0:
                raise ValueError("missing escort, weapon or wall")
            decisions.append((ms, label, d))
        elif label == "fort.seen":
            if ms in times:
                raise ValueError("duplicate survey")
            times[ms] = d
        elif label == "fort.post":
            if ms not in times or d["id"] in posts[ms]:
                raise ValueError("unexpected tower reading")
            posts[ms][d["id"]] = d
        elif label == "fort.option":
            if ms not in times or int(times[ms]["factories"]) == 0:
                raise ValueError("reported production without a factory")
            options[ms].append(d)
    return times, options, posts, gates, starts, decisions


def gate_sample(when, gate, segment, home, posts):
    """Coverage of a gate order can become stale if the wall is later destroyed."""
    near, outside, count = False, False, 0
    for d in posts:
        p = xy(d["at"])
        if int(d["built"]) and hypot(p[0]-gate[0], p[1]-gate[1])*100 <= int(d["range"]):
            near = True
            if (play.relation(p, segment, home)["depth"] or 0) > 0:
                outside = True
                count += 1
    return dict(ms=when, gate_x=gate[0], gate_y=gate[1], covered=int(near),
                outside=int(outside), outer_towers=count)


def receipt(d, payment, spent):
    """Rebuild reserve spending from stock, actual train cost and measured deposits."""
    if "face" in d or "tower" in d:
        if (not d.get("face") or not d.get("tower") or int(d["tower"]) <= 0 or d["wall"] == d["tower"]
                or hypot(*(a-b for a, b in zip(xy(d["at"]), xy(d["face"])))) > 9):
            raise ValueError("no tower covering this wall")
    if (payment.get("result") != "ok" or payment.get("n") != "1" or payment.get("b") != "1"
            or d["tech"] != payment.get("a") or int(payment["first"]) <= 0):
        raise ValueError("missing single train receipt")
    if "pending" not in d:
        return
    stock, cost, rates, goal = [tuple(map(int, d[k].split("/"))) for k in ("stock", "cost", "rates", "goal")]
    if any(len(v) != 5 or min(v) < 0 for v in (stock, cost, rates, goal)):
        raise ValueError("bad stock or cost data")
    paid = tuple(s-int(payment[k]) for s, k in zip(stock, "fwsgi", strict=True))
    if paid != cost or any(s < c for s, c in zip(stock, cost)):
        raise ValueError("wrong price paid")
    pending, share = int(d["pending"]), int(d["share"])
    using = [i for i in range(5) if cost[i] and stock[i]-cost[i] < goal[i]*share//1000]
    if bool(using) != bool(pending) or d["req"] not in ("0", "1"):
        raise ValueError("unrecorded reserve use")
    if "spare" in d:
        if d["spare"] != "1" or int(d["army"]) < 32:
            raise ValueError("undersized escort")
        if using:
            lag = max((min(5000, (g-s)*1000//r if r else 5000)
                       for g, s, r in zip(goal, stock, rates) if g > s), default=0)
            if lag <= 2000 or any((goal[i]-stock[i]+cost[i])*1000 > (lag-1000)*rates[i]
                                  for i in using):
                raise ValueError("insufficient slack for siege")
    if using:
        if (pending <= 0 or pending in spent or share != 1000 or any(cost[i] > rates[i] for i in using)
                or not any(goal[i] > stock[i]+2*rates[i] for i in range(5))):
            raise ValueError("advanced too late or too expensive")
        spent.add(pending)


def battery_options(options):
    """The observer includes melee rams. A ram cannot fill a ranged escort slot."""
    guns = [g for g in options if g["type"].startswith("gun_siege")]
    ready = [g for g in guns if int(g["can"]) and int(g["pay"]) and not int(g["obsolete"])]
    return bool(ready), any(int(g["have"]) for g in guns), any(int(g["want"]) for g in ready)


def battery_delay(d, pair_due, second_ms):
    if second_ms is not None:
        if (second_ms not in (60000, 300000) or d.get("owned") not in ("0", "1")
                or "standing" in d or int(d["army"]) < (64 if d["owned"] == "1" else 32)):
            raise ValueError("invalid second gun order")
        return second_ms if d["owned"] == "1" else 300000
    if "owned" in d or d.get("standing", "0") not in ("0", "1"):
        raise ValueError("too many existing siege weapons")
    return 45000 if pair_due and d.get("standing") == "1" else 300000


def inspect(lines, seat, end, objects, names, *, second_ms=None):
    times, options, posts, gates, starts, decisions = observation(lines, seat)
    summary = Counter()
    sites, orders, samples = [], [], []
    last = -1
    for ms, info in times.items():
        if ms >= end:
            continue
        barriers = int(info["walls"])+int(info["gates"])
        ready, have, requested = battery_options(options[ms])
        idle = int(info["idle"]) > 0
        opportunity = idle and ready and barriers > 0 and not have
        rams = sum(int(g["want"]) for g in options[ms] if g["type"].endswith("_ram"))
        samples.append(dict(ms=ms, **info, can_buy=int(ready), have=int(have), requested=int(requested), rams=rams,
                            opportunity=int(opportunity)))
        # Count at most one reading per minute of game time.
        if ms//60000 == last:
            continue
        last = ms//60000
        summary.update(surveys=1, known=barriers > 0, idle=idle, buy=idle and ready, has_gun=have,
                       opportunities=opportunity, waiting=opportunity and requested)
        for at, gate, segment in gates:
            if at <= ms:
                site = gate_sample(ms, gate, segment, xy(info["town"]), posts[ms].values())
                sites.append(dict(gate_ms=at, **site))
                summary.update(gate_samples=1, covered=site["covered"], outside=site["outside"])
    started = {(ms, d["at"]):d for ms, d in starts}
    accepted, spent = defaultdict(list), set()
    for line in lines:
        if f" p{seat} next next.cmd train " in line:
            event = play.pressure.EVENT.match(line)
            d = play.KV(event[5])
            accepted[int(event[1]), d["a"]].append(d)
    last_gun = None
    pair_due = False
    for ms, label, d in decisions:
        if label == "fort.face":
            built = started.get((ms, d["site"]))
            if built and d["old"] == "-1,-1" and int(built["guard"]):
                raise ValueError("a mine lost its tower request")
            orders.append(dict(ms=ms, label=label, started=int(bool(built)), **d))
            if ms < end:
                summary.update(proposed=1, redirected=bool(built))
        else:
            receipts = accepted[ms, d["tech"]]
            delay = battery_delay(d, pair_due, second_ms)
            pair_due = d.get("standing") == "0"
            if (len(receipts) != 1 or names[d["tech"]] != d["class"]
                    or (last_gun is not None and ms-last_gun < delay)):
                raise ValueError("unpaid gun")
            payment = receipts.pop()
            receipt(d, payment, spent)
            last_gun = ms
            orders.append(dict(ms=ms, label=label, started=1, factory=payment["first"], **d))
            if ms < end:
                summary["batteries"] += 1
    for label, row in play.siege(lines, names, objects):
        if label == "units" and row["ms"] < end and row["seat"] == seat and row["unit"].startswith("gun_siege"):
            summary["guns"] += row["n"]
    for line in lines:
        if " cp unit.death " not in line:
            continue
        event = play.pressure.EVENT.match(line)
        ms, victim = int(event[1]), int(event[2])
        if ms >= end:
            continue
        d = play.KV(event[5])
        if victim == seat and d["unit"].startswith("gun_siege"):
            summary["guns_lost"] += 1
        if victim != seat and d["killer"].startswith(f"{seat}:b_guard_tower_"):
            summary["tower_kills"] += 1
            x, y = int(d["x"]), int(d["y"])
            if any(ms >= at and play.relation((x, y), seg, (0, 0))["distance"] <= 12 for at, _, seg in gates):
                summary["near_kills"] += 1
    result = {k:summary[k] for k in ("surveys known idle buy has_gun opportunities waiting gate_samples covered outside "
                                     "proposed redirected batteries guns guns_lost tower_kills near_kills").split()}
    result.update(gates=sum(t < end for t, *_ in gates), towers_started=sum(t < end for t, _ in starts))
    return result, sites, orders, samples


def check_purchase(row, orders):
    """Only an accepted single-gun purchase can change orders in this comparison."""
    first = orders[0] if orders else None
    if any(o["label"] != "fort.battery" or int(o["army"]) < 32 for o in orders):
        raise ValueError("unexpected purchase or insufficient army")
    if row["policy"] == "home" and first:
        raise ValueError("control used the trial purchase")
    if not first:
        if row.get("order_ms") is not None:
            raise ValueError("different command without a purchase")
        return
    ms = first["ms"]
    changed = row["changed"]
    d = play.KV(changed)
    if (row["order_ms"] != ms or not changed.startswith("train ")
            or d["a"] != first["tech"] or d["first"] != first["factory"]
            or any(row[k] is not None and row[k] < ms for k in ("tick_ms", "opponent_ms"))):
        raise ValueError("first change was not the purchase")


def battery_score(lines, row):
    """Validate the whole game's first change. Score results only up to the shared clock."""
    seat, end = row["seat"], row["sample_ms"]
    names = play.pressure.priority.units()
    objects = play.weapons.table(play.pressure.priority.exchange.TREE.with_name("dbobjects.csv"))
    totals, _, orders, _ = inspect(lines, seat, end, objects, names)
    check_purchase(row, orders)
    salvos = [v for v in play.volleys(lines, before=end) if v["seat"] == seat]
    return dict(guns_paid=totals["batteries"], guns_trained=totals["guns"], guns_dead=totals["guns_lost"],
                reserve_orders=sum(o["ms"] < end and int(o["pending"]) > 0 for o in orders),
                shot_fort=int(any(v["hits"] for v in salvos)),
                shot_tower=int(any(v["hits"] and v["type"].startswith("b_guard_tower_") for v in salvos)),
                gun_hits=sum(v["hits"] for v in salvos), gun_hitpoints=sum(v["damage"] for v in salvos),
                gun_damage_received=sum(v["received"] for v in salvos),
                passages=sum(v["passage_ms"] is not None for v in salvos))


def tower_records(lines, seat, end):
    """Join orders to the real tower ID. A missing final reading is never proof of completion."""
    posts, deaths = {}, {}
    builds, calls = {}, set()
    forward = {}
    for ms, verb, d in pursuit.events(lines, seat, ("fort.face",)):
        forward[ms, d["site"]] = d
    for line in lines:
        if not any(tag in line for tag in (" next.cmd ", " cp unit.death ", " cp building.lost ", " fort.start ",
                                           " fort.post ", " fort.mend ")):
            continue
        event = play.pressure.EVENT.match(line)
        if not event or int(event[1]) >= end:
            continue
        ms, player, verb, msg = int(event[1]), int(event[2]), event[4], event[5]
        d = play.KV(msg)
        if player == seat and verb == "next.cmd" and d.get("result") == "ok":
            if msg.startswith("build "):
                builds[ms, d["first"]] = d["b"]
            if msg.startswith("repair "):
                calls.add((ms, d["a"], d["first"]))
                if d["a"] in posts:
                    post = posts[d["a"]]
                    post["repairs"] += 1
                    post["crew"].setdefault(d["first"], ms)
        elif player == seat and verb == "next.print" and msg.startswith("classic_lua fort.start "):
            unit = builds[ms, d["builder"]]
            if unit in posts:
                raise ValueError("reused tower id")
            choice = forward.get((ms, d["at"]), {})
            posts[unit] = dict(ms=ms, id=unit, at=d["at"], tower=d["class"], builder=d["builder"],
                               gate=choice.get("gate"), forward=int(bool(choice)), crew={d["builder"]:ms},
                               first_built=None, lost=None, built=None, kills=0, repairs=0, mends=0)
        elif player == seat and verb == "next.print" and msg.startswith("classic_lua fort.post "):
            p = posts.get(d["id"])
            if p and int(d["built"]) and p["first_built"] is None:
                p.update(first_built=ms, built=1)
        elif player == seat and verb == "next.print" and msg.startswith("classic_lua fort.mend "):
            if (ms, d["post"], d["worker"]) not in calls:
                raise ValueError("missing repair order")
            if d["post"] in posts:
                posts[d["post"]]["mends"] += 1
        elif player == seat and verb == "building.lost" and d["id"] in posts:
            p = posts[d["id"]]
            if p["lost"] or (p["first_built"] and not int(d["built"])):
                raise ValueError("inconsistent tower completion")
            p.update(lost=ms, built=int(d["built"]))
        elif verb == "unit.death":
            if player == seat and d["unit"] in play.pressure.CITIZENS:
                deaths[d["id"]] = ms
            if player != seat and d["killer"].startswith(f"{seat}:b_guard_tower_") and d["last"] in posts:
                posts[d["last"]]["kills"] += 1
    for post in posts.values():
        crew = post.pop("crew")
        post["workers"] = len(crew)
        post["crew_dead_2m"] = sum(t <= deaths.get(i, -1) < t+120000 for i, t in crew.items())
        yield post


def responses(lines, seat, label):
    previous = None
    receipts = set()
    if label in (FIRE, "fort.wing"):
        for line in lines:
            if f" p{seat} next next.cmd " in line:
                event = play.pressure.EVENT.match(line)
                d = play.KV(event[5])
                if d["result"] == "ok" and d["n"] == "1":
                    receipts.add((int(event[1]), event[5].split()[0], d["first"], d["a"]))
    for ms, tag, d in pursuit.events(lines, seat, label if isinstance(label, tuple) else (label,)):
        if tag == "fort.mix":
            guns, picks, maximum = int(d["guns"]), int(d["picks"]), int(d["limit"])
            if not (0 <= guns <= min(picks, maximum) and d["why"] in ("limit", "allocated")):
                raise ValueError("invalid ranged siege order count")
            if d["why"] == "allocated" and (int(d["ready"]) < 1 or not d["first"].startswith("gun_siege")):
                raise ValueError("invalid credit for an available gun")
        if tag == "fort.rescue":
            if (int(d["gun"]) <= 0 or int(d["target"]) <= 0 or d["gun"] == d["target"]
                    or hypot(*(a-b for a, b in zip(xy(d["at"]), xy(d["near"])))) > 9):
                raise ValueError("invalid siege rescue")
        if tag in ("fort.follow", "fort.wait") and d["group"] == d["battery"]:
            raise ValueError("cannot escort own group")
        if label == "fort.mend":
            hp, maximum = map(int, d["hp"].split("/"))
            if (not 0 < hp*10 < maximum*9 or d["job"] not in ("idle", "gather")
                    or hypot(*(a-b for a, b in zip(xy(d["from"]), xy(d["at"])))) > 12
                    or (previous is not None and ms-previous < 45000)):
                raise ValueError("bad repair choice")
            previous = ms
        if tag == "fort.wing":
            hp, maximum = map(int, d["hp"].split("/"))
            position, site, worker = map(xy, (d["at"], d["site"], d["from"]))
            if (not 0 < hp*5 < maximum*4 or not 0 <= ms-int(d["when"]) <= 180000
                    or not 3 < hypot(site[0]-position[0], site[1]-position[1]) <= 6
                    or hypot(site[0]-worker[0], site[1]-worker[1]) > 12
                    or (previous is not None and ms-previous < 600000)
                    or not any(r[:3] == (ms, "build", d["worker"]) for r in receipts)):
                raise ValueError("invalid reinforcement")
            previous = ms
        if tag == "fort.volley":
            if (int(d["guns"]) < 1 or int(d["escorts"]) < 3 or not 0 <= int(d.get("close", 0)) <= int(d["escorts"])
                    or int(d["range"]) <= int(d["reply"])+50
                    or d["task"] not in ("attack", "raid", "push") or int(d["gun"]) <= 0):
                raise ValueError("bad siege formation or range")
            if d["type"].startswith(("b_wall_", "b_gate_")):
                x, y = xy(d["origin"])
                a, b = xy(d["at"])
                u, v = xy(d["goal"])
                dx, dy, sx, sy = a-x, b-y, u-x, v-y
                length = sx*sx+sy*sy
                if not (0 < dx*sx+dy*sy <= length and (dx*sy-dy*sx)**2 <= 9*length):
                    raise ValueError("wall outside the assault corridor")
        if tag == "fort.continue":
            if int(d["group"]) < 1 or min(*xy(d["at"]), *xy(d["goal"])) < 0:
                raise ValueError("invalid assault objective")
        if tag == "fort.adjust":
            if (min(int(d[k]) for k in ("gun", "tower", "hp", "dist")) < 1
                    or d["gun"] == d["tower"] or min(xy(d["at"])) < 0
                    or int(d["range"]) <= int(d["reply"])):
                raise ValueError("invalid siege retreat")
        if tag == "fort.fire":
            x, y = xy(d["at"])
            a, b = xy(d["site"])
            if (int(d["escorts"]) < 3 or ((a-x)**2+(b-y)**2)*10000 > int(d["range"])**2
                    or d["task"] not in ("attack", "raid", "push")
                    or (ms, "attack", d["gun"], d["target"]) not in receipts):
                raise ValueError("shot without escort, range or accepted order")
            wall = d["type"].startswith("b_wall_")
            if wall or (d.get("gap") == "1" and d["type"].startswith("b_gate_")):
                dx, dy = a-x, b-y
                u, v = xy(d["goal"])
                sx, sy = u-x, v-y
                length = sx*sx+sy*sy
                width = 5 if wall and d.get("gap") == "1" else 2
                if not (u >= 0 and 0 < dx*sx+dy*sy <= length and (dx*sy-dy*sx)**2 <= width*width*length):
                    raise ValueError("wall away from the approach")
            elif not d["type"].startswith(("b_gate_", "b_guard_tower_", "b_priest_tower_")):
                raise ValueError("unexpected target")
        yield dict(ms=ms, label=tag, **d)


def swap_observers(game, previous):
    """The two zero-draw games differ only in who logs the surveys."""
    def stream(run):
        tags = tuple(f" p{run.seat} next next.print classic_lua {tag} " for tag in ("rng.copper", *OBSERVE))
        for event in audit.extension_rows.events(run.path):
            if not any(t in event for t in tags):
                yield event

    if (game.seat + previous.seat != 3 or previous.seed != game.seed
            or (game.path/"ticks").read_bytes() != (previous.path/"ticks").read_bytes()
            or any(x != y for x, y in zip_longest(stream(game), stream(previous)))):
        raise ValueError(f"reversed candidate did not reproduce {previous.path}")


def fort_losses(lines, seat, end):
    """Use the opponent's own casualty report. Ignore cancellations and losses to other causes."""
    enemy = 3-seat
    losses = Counter()
    faces = {(ms, d["site"]) for ms, _, d in pursuit.events(lines, enemy, ("fort.face",)) if ms < end}
    for line in lines:
        if f" p{enemy} cp building.lost " not in line:
            continue
        event = play.pressure.EVENT.match(line)
        if int(event[1]) >= end:
            continue
        d = play.KV(event[5])
        if int(d["last_owner"]) != seat:
            continue
        kind = next((k for k in ("gate", "wall", "guard_tower") if d["unit"].startswith("b_"+k+"_")), None)
        if kind:
            losses[kind if int(d["built"]) else "unfinished"] += 1
    return dict(enemy_proposals=len(faces), broken_walls=losses["wall"], broken_gates=losses["gate"],
                broken_towers=losses["guard_tower"], unfinished_works=losses["unfinished"])


def check_plan_only(game, base, first):
    """An altered wish list can change demand logs without placing any orders."""
    def stream(run):
        for line in audit.extension_rows.events(run.path):
            if (f" p{game.seat} next next.print classic_lua " in line
                    and int(line.split()[1]) >= first):
                continue
            yield line

    if (game.seat != base.seat or game.seed != base.seed
            or (game.path/"ticks").read_bytes() != (base.path/"ticks").read_bytes()
            or any(x != y for x, y in zip_longest(stream(game), stream(base)))):
        raise ValueError(f"simulation changed despite no orders for {game.path}")


def policies(arm, reverse, combined):
    observer = "fortwatch" if reverse else "home"
    base, change = FOLLOW.get(arm, (observer, None))
    if combined and change != ESCORT:
        raise ValueError("the combined test needs siege production and escort orders")
    return (observer if combined else base), change


def score(root, seeds, arm=None, offsets=(0,), reverse=None, combined=False):
    names = play.pressure.priority.units()
    table = play.pressure.priority.exchange.TREE.with_name("dbobjects.csv")
    objects = play.weapons.table(table)
    products = dict(games=[], gates=[], decisions=[], surveys=[], posts=[], actions=[])
    arms = {"home": (root, ()), "fortwatch": (root, FORT)}
    reference, change = policies(arm, reverse, combined)
    if reverse:
        if (change and change not in (BATTERY, ESCORT, "fort.mix")) or tuple(offsets) != (0,):
            raise ValueError("reverse only the ordinary draw of a siege pilot")
        del arms["home"]
    if change and not combined:
        arms[reference] = (root, ARMS[reference])
    if arm:
        arms[arm] = (root, ARMS[arm])
    for seed in seeds:
        group, _ = frontier.confirm.opening.load_openings(seed, arms, offsets)
        for offset in offsets:
            base, watch = group[reference][offset], group["fortwatch"][offset]
            if reverse:
                previous = audit.load(reverse, seed, "outerpost", FORT, 0, {}, keep_openings=True)
                swap_observers(watch, previous)
            else:
                audit.check_replay(watch, group["home"][offset].path, observation=OBSERVE)
            games = [base] + ([group[arm][offset]] if arm else [])
            if any(g.seconds != 9000 or g.seat != base.seat or g.draws != base.draws or g.roll_ms != base.roll_ms
                   for g in [*games, watch]):
                raise ValueError("wrong seat, Copper draw or duration")
            clock = min(max(g.game[2][g.seat]) for g in games)
            for g in games:
                data = audit.position(g, clock)
                lines = list(audit.LOG.path_lines((watch if g.arm == "home" else g).path/"game.log"))
                result, gates, orders, samples = inspect(lines, g.seat, data["sample_ms"], objects, names)
                if g.arm in ("readyfire", "readygun") and any(int(r["army"]) < 32 for r in orders):
                    raise ValueError("premature purchase before the escort was ready")
                result.update(fort_losses(lines, g.seat, data["sample_ms"]))
                actions = list(responses(lines, g.seat, change)) if change else []
                if (g.arm in ("home", "fortwatch") and orders) or (g is base and actions):
                    raise ValueError("observer gave orders")
                if g is not base:
                    triggers = actions if change else orders
                    if combined:
                        triggers = sorted(orders + actions, key=lambda r: r["ms"])
                    first = triggers[0]["ms"] if triggers else None
                    diff = audit.compare(g, base, earliest=first if first is not None else data["sample_ms"])
                    if first is not None and (not g.roll_ms or first < g.roll_ms):
                        raise ValueError("unexpected intervention before the draw")
                    if diff["order_ms"] is None and first is not None and change == "fort.mix":
                        check_plan_only(g, base, first)
                    elif diff["order_ms"] is None:
                        observed = (*change, "fort.gun") if arm == "gatewatch" else change
                        if combined:
                            observed = (*change, *OBSERVE, "fort.gun")
                        audit.check_replay(g, base.path, observation=observed or (*OBSERVE, "fort.face", "fort.battery", "fort.gun"))
                    elif first is None:
                        raise ValueError("unexpected change before the intervention")
                    data.update(diff, first_ms=first, active=sum(d["ms"] < data["sample_ms"] for d in triggers))
                products["games"].append(data | result)
                posts = tower_records(lines, g.seat, data["sample_ms"])
                for name, rows in (("gates", gates), ("decisions", orders), ("surveys", samples),
                                   ("posts", posts), ("actions", actions)):
                    products[name].extend(dict(seed=seed, seat=g.seat, policy=g.arm, offset=offset, **r) for r in rows)
    return products


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--arm", choices=ARMS)
    parser.add_argument("--combined", action="store_true",
                        help="test purchases and firing orders together against the original budget")
    parser.add_argument("--reverse", type=Path, help="match a forward-tower run against the opposite observer seat")
    parser.add_argument("--offsets", nargs="+", type=int, default=[0])
    args = parser.parse_args()
    if (len(set(args.seeds)) != len(args.seeds) or args.offsets[0] != 0 or
            args.offsets != sorted(set(args.offsets)) or args.offsets[-1] > 10):
        parser.error("use distinct seeds and ascending Copper offsets starting at zero")
    data = score(args.root, args.seeds, args.arm, args.offsets, args.reverse, args.combined)
    args.out.mkdir(exist_ok=True, parents=True)
    for name, rows in data.items():
        panel.write(args.out/(name+".csv"), rows, ["seed", "seat"])
    with (args.out/"plan").open("w") as f:
        base, _ = policies(args.arm, args.reverse, args.combined)
        for item in frontier.confirm.opening.unfinished(data["games"], False, base) if args.arm else ():
            print(*item, file=f)
    print(len(data["games"]), "games", len(data["decisions"]), "decisions")
