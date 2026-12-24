"""Measure human wall placement, AI tower deaths and siege receipts from a normal game log."""
import argparse
from collections import Counter, defaultdict
from math import hypot
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_weapon_targets as weapons
import playtest_pressure as pressure
import raid_parties

TARGET = re.compile(r"\btarget=(\d+):([\w-]+):p(\d+)@(\d+),(\d+)")
ORDER = re.compile(r"EE-GAME (\d+) p(\d+) order verb=(\w+) ")
KV = pressure.game_log.kv


def relation(xy, segment, home):
    """Distance to a finite segment, then signed depth normal to it. Positive is away from home."""
    (x, y), (a, b) = xy, segment
    dx, dy = b[0]-a[0], b[1]-a[1]
    length = hypot(dx, dy)
    if not length:
        raise ValueError("zero-length wall")
    u, v = x-a[0], y-a[1]
    pos = (u*dx+v*dy)/(length*length)
    clamped = min(1, max(0, pos))
    d = hypot(u-dx*clamped, v-dy*clamped)
    cross = (home[0]-a[0])*dy - (home[1]-a[1])*dx
    depth = (u*dy-v*dx)/length * (-1 if cross > 0 else 1) if cross else None
    return dict(distance=round(d, 3), depth=None if depth is None else round(depth, 3),
                along=round(pos, 4))


def nearest(xy, now, walls, home):
    choices = [(relation(xy, segment, home), ms) for ms, segment in walls if ms <= now]
    if not choices:
        return dict(wall_ms=None, distance=None, depth=None, along=None)
    fields, at = min(choices, key=lambda c:(c[0]["distance"], -c[1]))
    return dict(wall_ms=at, **fields)


def orders(lines, seat):
    home = None
    posts, walls, actions = {}, [], []
    for line in lines:
        e = ORDER.match(line)
        if not e or int(e[2]) != seat:
            continue
        at, verb = int(e[1]), e[3]
        target = TARGET.search(line)
        if target and int(target[3]) == seat:
            xy = int(target[4]), int(target[5])
            if target[2] == "b_capitol" and home is None:
                home = xy
            if target[2].startswith("b_guard_tower_"):
                unit = target[1]
                if posts.setdefault(unit, xy) != xy:
                    raise ValueError("moving tower ID")
                if verb == "repair":
                    actions.append((at, verb, xy, unit))
        points = [tuple(map(int, xy)) for xy in re.findall(r"\bat=(\d+),(\d+)", line)]
        if verb == "wall" and len(points) == 2 and points[0] != points[1]:
            walls.append((at, tuple(points)))
        if (verb == "gate" or (verb == "build" and "class=b_guard_tower_" in line)) and points:
            actions.append((at, verb, points[0], None))
    if not home:
        raise ValueError("the player's Capitol is missing from the orders")
    details = [dict(ms=t, verb=v, x=xy[0], y=xy[1], id=u) | nearest(xy, t, walls, home)
               for t, v, xy, u in actions]
    return home, posts, walls, details


class WorkerHits:
    """Worker deaths give the killer class. The preceding hit gives the ID."""

    def __init__(self):
        self.tick = None
        self.hits = {}

    def hit(self, ms, data):
        if self.tick != ms:
            self.hits.clear()
            self.tick = ms
        self.hits[int(data["owner"]), data["victim"]] = data["source"], (data.get("x"), data.get("y"))

    def source(self, ms, victim_seat, data):
        if self.tick == ms and "id" in data:
            pair = raid_parties.final_hit(self.hits, victim_seat, data)
            if pair:
                return pair[0]
        return None


def fortifications(lines, human):
    home, posts, walls, details = orders(lines, human)
    for t, ((x, y), (u, v)) in walls:
        yield "walls", dict(ms=t, x=x, y=y, end_x=u, end_y=v, home_x=home[0], home_y=home[1])
    for row in details:
        yield "orders", row
    groups, hits = {}, WorkerHits()
    for line in lines:
        event = pressure.EVENT.match(line)
        if not event:
            continue
        ms, seat, verb, msg = int(event[1]), int(event[2]), event[4], event[5].partition(" |")[0]
        if seat == human:
            if event[3] == "combat" and verb == "hit":
                hits.hit(ms, KV(msg))
            continue
        if verb == "next.print":
            d = KV(msg)
            if msg.startswith("classic_lua party.sent "):
                if seat not in groups:
                    groups[seat] = raid_parties.Party(ms, d, "")
                groups[seat].add(ms, d)
            if seat not in groups:
                continue
            raid = groups[seat]
            if msg.startswith("classic_lua army.raid sent="):
                raid.launch(ms, d)
                raid.enemy = int(d["enemy"])
            elif msg.startswith("classic_lua party.swap ") and d["id"] == raid.group:
                if d["old"] in raid.members:
                    raid.members.remove(d["old"])
                    raid.members.add(d["new"])
            elif msg.startswith("classic_lua army.raid done ") or (
                    msg.startswith("group gone ") and d["id"] == raid.group):
                del groups[seat]
        if (event[3], verb) not in (("cp", "unit.death"), ("next", "next.death")):
            continue
        d = KV(msg)
        if not d["killer"].startswith(f"{human}:b_guard_tower_") or pressure.game_log.off_map_citizen(msg):
            continue
        xy = int(d["x"]), int(d["y"])
        unit = hits.source(ms, seat, d) if verb == "next.death" else d["last"]
        known = nearest(posts[unit], ms, walls, home) if unit in posts else {}
        raid = groups.get(seat)
        member = raid if raid and d["id"] in raid.members and raid.sent is not None else None
        yield "deaths", dict(ms=ms, seat=seat, unit=d["unit"], victim=d["id"], x=xy[0], y=xy[1],
                             raid=member.group if member else None, enemy=member.enemy if member else None,
                             tower=unit, tower_x=posts[unit][0] if unit in posts else None,
                             tower_y=posts[unit][1] if unit in posts else None,
                             tower_depth=known.get("depth"), tower_distance=known.get("distance"),
                             **nearest(xy, ms, walls, home))


def volleys(lines, *, before=None):
    """Follow the named gun and target. Count only their hits on each other.

    The first gun is the only one identified on a multi-gun order. Do not
    attribute the rest of the battery's damage to it. A visible opening
    and a kill receipt are independent observations.
    """
    rows, parties, guns = [], {}, {}

    def stop(row, ms, reason):
        if row is None or row["stop_ms"] is not None:
            return
        row.update(stop_ms=ms, stop=reason)
        guns.pop((row["seat"], row["gun"]))

    for line in lines:
        event = pressure.EVENT.match(line)
        if not event:
            continue
        ms, seat, tag = int(event[1]), int(event[2]), event[4]
        if before is not None and ms >= before:
            continue
        body = event[5].partition(" |")[0]
        if tag == "next.print":
            if body.startswith("group gone "):
                stop(parties.pop((seat, KV(body)["id"]), None), ms, "gone")
            if not body.startswith("classic_lua fort."):
                continue
            verb, data = body.split()[1], KV(body)
            if verb == "fort.adjust":
                row = guns.get((seat, data["gun"]))
                if row and row["target"] == data["tower"]:
                    row["withdrawals"] += 1
                continue
            if verb not in ("fort.volley", "fort.passage"):
                continue
            key = seat, data["group"]
            prev = parties.get(key)
            if verb == "fort.passage":
                if prev and prev["target"] == data["target"]:
                    prev["passage_ms"] = ms
                    stop(prev, ms, "passage")
                continue
            stop(prev, ms, "new_order")
            gun = seat, data["gun"]
            stop(guns.get(gun), ms, "reassigned")
            row = dict(ms=ms, seat=seat, **data, first_hit_ms=None, hits=0, damage=0,
                       incoming=0, received=0, withdrawals=0, passage_ms=None,
                       stop_ms=None, stop=None, last_owner=None, last=None)
            rows.append(row)
            parties[key] = guns[gun] = row
        elif guns and tag == "hit" and event[3] == "combat":
            info = KV(body)
            src, dst = info["source"], info["victim"]
            row = guns.get((seat, src))
            if row and row["target"] == dst:
                if not row["hits"]:
                    row["first_hit_ms"] = ms
                row["hits"] += 1
                row["damage"] += int(info["hp"])
            row = guns.get((int(info["owner"]), dst))
            if row and row["target"] == src:
                row["incoming"] += 1
                row["received"] += int(info["hp"])
        elif guns and tag in ("unit.death", "building.lost") and event[3] == "cp":
            info = KV(body)
            if tag == "unit.death":
                stop(guns.get((seat, info["id"])), ms, "gun_lost")
            else:
                for row in list(guns.values()):
                    if row["target"] == info["id"] and row["seat"] != seat:
                        row.update(last_owner=info.get("last_owner"), last=info.get("last"))
                        stop(row, ms, "target_lost")
    return rows


def gun_losses(lines):
    """Keep the last blow separate from known tower damage to a lost weapon ID.

    A raid's roster can change at upgrade. Follow the group, but never
    attribute an old unit's damage to its replacement. An absent timestamp
    means the corresponding event was not observed for this ID.
    """
    deaths, towers = {}, set()
    for line in lines:
        if " cp unit.death " not in line and " cp building.lost " not in line and " fort.volley " not in line:
            continue
        event = pressure.EVENT.match(line)
        if not event:
            continue
        info = KV(event[5].partition(" |")[0])
        if event[4] == "building.lost" and info["unit"].startswith("b_guard_tower_"):
            towers.add(info["id"])
        if event[4] == "next.print" and info.get("type", "").startswith("b_guard_tower_"):
            towers.add(info["target"])
        if event[4] != "unit.death":
            continue
        killer = info["killer"]
        if ":b_guard_tower_" in killer and info.get("last"):
            towers.add(info["last"])
        if not info["unit"].startswith("gun_siege") or "id" not in info:
            continue
        key = int(event[2]), info["id"]
        if key in deaths:
            raise ValueError("duplicate weapon loss")
        deaths[key] = dict(seat=key[0], gun=key[1], unit=info["unit"], loss_ms=int(event[1]),
                           goal=info.get("goal"), killer=killer, last=info.get("last"),
                           hits=0, damage=0, last_hit_ms=None, received=0, from_towers=0, from_killer=0,
                           responded_ms=None, volley_ms=None, escorts=None, rescue_ms=None,
                           group=None, role=None, back_ms=None)
    if not deaths:
        return []
    retreats = {}
    for line in lines:
        event = pressure.EVENT.match(line)
        if not event:
            continue
        ms, seat, tag = int(event[1]), int(event[2]), event[4]
        if tag == "hit" and event[3] == "combat":
            d = KV(event[5])
            hp = int(d["hp"])
            row = deaths.get((seat, d["source"]))
            if row and ms <= row["loss_ms"]:
                row.update(hits=row["hits"]+1, damage=row["damage"]+hp, last_hit_ms=ms)
            row = deaths.get((int(d["owner"]), d["victim"]))
            if row and ms <= row["loss_ms"]:
                row["received"] += hp
                if d["source"] in towers:
                    row["from_towers"] += hp
                if d["source"] == row["last"]:
                    row["from_killer"] += hp
        if tag != "next.print":
            continue
        body = event[5].removeprefix("classic_lua ")
        if not body.startswith(("group flee ", "group.roster ", "party.sent ", "party.swap ",
                                "push.sent ", "push.swap ", "fort.volley ", "fort.rescue ", "siege.respond ")):
            continue
        d = KV(body)
        if body.startswith("group flee "):
            retreats[seat, d["id"]] = ms
        elif body.startswith("siege.respond "):
            for row in deaths.values():
                if row["seat"] != seat and row["gun"] == d["target"] and ms <= row["loss_ms"]:
                    row["responded_ms"] = ms
        elif body.startswith("fort."):
            row = deaths.get((seat, d["gun"]))
            if row and ms <= row["loss_ms"]:
                if body.startswith("fort.rescue "):
                    row["rescue_ms"] = ms
                else:
                    row.update(volley_ms=ms, escorts=int(d["escorts"]), group=d["group"], role=d["task"])
        else:
            roster = d.get("members") or d.get("units") or d["new"]
            for uid in roster.split(","):
                row = deaths.get((seat, uid))
                if row and ms <= row["loss_ms"]:
                    row.update(group=d["id"], role={"party": "raid", "push": "push", "group": "attack"}[body.split(".")[0]])
    for row in deaths.values():
        back = retreats.get((row["seat"], row["group"]))
        if back is not None and back <= row["loss_ms"]:
            row["back_ms"] = back
    return list(deaths.values())


def siege(lines, names, objects):
    """Classify orders by the data files. A build receipt does not imply completion."""
    by_class = {o["row"]:k for k, o in objects.items()}
    producers = {}
    for line in lines:
        event = pressure.EVENT.match(line)
        if not event:
            continue
        ms, seat, verb, msg = int(event[1]), int(event[2]), event[4], event[5].partition(" |")[0]
        if verb == "building.lost" and "unit=b_siege_factory " in msg:
            d = KV(msg)
            site = producers.get((seat, d["id"]))
            if site:
                site.update(lost=ms, built=int(d["built"]))
        if verb != "next.cmd" or not msg.startswith(("build ", "train ")):
            continue
        d = KV(msg)
        if d["result"] != "ok":
            continue
        if msg.startswith("build "):
            if by_class.get(d["a"]) == "b_siege_factory":
                producers[seat, d["b"]] = dict(ms=ms, seat=seat, site=d["b"], built=None, lost=None,
                                                training=0, first=None)
            continue
        count = int(d["b"])
        producer = producers.get((seat, d["first"]))
        if producer:
            producer["training"] += count
            producer["first"] = producer["first"] or ms
        name = names[d["a"]]
        kind = int(objects[name]["mAIKind"] or 0)
        if kind == 20 or name.startswith(("gun_spear", "gun_cannon", "inf10_trench_mortar")) or producer:
            yield "units", dict(ms=ms, seat=seat, unit=name, kind=kind, n=count, site=d["first"])
    for row in producers.values():
        yield "factories", row


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("log", type=Path)
    cli.add_argument("out", type=Path)
    seats = cli.add_mutually_exclusive_group()
    seats.add_argument("--player", type=int, default=1)
    seats.add_argument("--self-play", action="store_true", help="no human construction or repair orders")
    args = cli.parse_args()
    source = list(weapons.panel.audit.LOG.path_lines(args.log))
    groups = defaultdict(list)
    if not args.self_play:
        for label, r in fortifications(source, args.player):
            groups[label].append(r)
    table = weapons.table(pressure.priority.exchange.TREE.with_name("dbobjects.csv"))
    for label, r in siege(source, pressure.priority.units(), table):
        groups[label].append(r)
    salvos = volleys(source)
    if salvos:
        groups["volleys"] = salvos
    losses = gun_losses(source)
    if losses:
        groups["gun_losses"] = losses
    args.out.mkdir(exist_ok=True, parents=True)
    for label, rows in groups.items():
        weapons.panel.write(args.out/(label+".csv"), rows)
        print(label, len(rows))
    if not args.self_play:
        print("deaths by opponent", dict(Counter(d["seat"] for d in groups["deaths"])))
