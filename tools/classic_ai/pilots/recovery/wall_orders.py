"""Measure Classic wall repair dispatches, delayed repairs and covering towers."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import territory_rows
import window_pairs
import worker_orders


def casualties(lines, seat):
    return worker_orders.order_summary(lines, seat, per_death=True, include_evacuations=True).get("casualties", [])


def before_contact(death):
    if death["before_recall"]:
        return death["before_recall"], death["site_before_recall"]
    return death["before_contact"], death["site"]


def previous_job(deaths):
    costs = Counter()
    walls = Counter()
    for death in deaths:
        if death["ms"] < 3_600_000:
            continue
        costs["deaths"] += 1
        order, site = before_contact(death)
        if not order or order["action"] != "repair":
            continue
        costs["repair"] += 1
        if not site or "unit" not in site:
            costs["unknown"] += 1
        elif site["unit"].startswith(("b_wall_", "b_gate_")):
            walls[site["id"]] += 1
            costs["wall"] += 1
            age = site.get("previous_hit_age_ms")
            costs["recent"] += age is not None and 0 <= age <= 31_000
    return dict(**{k: costs[k] for k in ("deaths", "repair", "unknown", "wall", "recent")},
                busiest=walls.most_common(1)[0][0] if walls else None, peak=max(walls.values(), default=0))


def crossed(d, x, y):
    start = tuple(map(int, d["from"].split(",")))
    bx, by = map(int, d["at"].split(","))
    dx, dy = bx-start[0], by-start[1]
    length = dx*dx + dy*dy
    along = (x-start[0])*dx + (y-start[1])*dy
    cross = (x-start[0])*dy - (y-start[1])*dx
    return (0 < along < length and cross*cross <= 36*length and (x-bx)**2 + (y-by)**2 > 36)


def dispatch(lines, seat, end):
    pending, accepted, held = {}, {}, []
    zones, switches, warned = [], 0, 0
    towers, lost, fired = {}, {}, Counter()
    last = None
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua militia.zone "):
            x, y = map(int, game_log.kv(body)["at"].split(","))
            zones.append((ms, x, y))
        elif verb == "next.print" and body.startswith("classic_lua repair.road "):
            warned += 1
            switches += int(game_log.kv(body)["other"]) > 0
        elif verb == "next.print" and body.startswith("classic_lua repair.wall "):
            d = game_log.kv(body)
            key = ms, int(d["worker"]), int(d["id"])
            zones = [(t, x, y) for t, x, y in zones if 0 <= ms-t < 30_000]
            d["crossing"] = any(crossed(d, x, y) for _, x, y in zones)
            if d["wait"] == "1":
                held.append(key)
            elif key in pending:
                raise ValueError(f"repeated wall dispatch {key}")
            else:
                pending[key] = d
        elif verb == "next.cmd":
            last = None
            if body.startswith("repair "):
                d = game_log.kv(body)
                key = ms, int(d.get("first", -1)), int(d["a"])
                request = pending.pop(key, None)
                if request and d["n"] == "1" and d["result"] == "ok":
                    accepted[key] = request
            elif body.startswith("build "):
                last = ms, game_log.kv(body)
        elif verb == "next.print" and body.startswith(("classic_lua repair.guard ", "classic_lua gate.guard ")):
            d = game_log.kv(body)
            if d["result"] != "ok":
                continue
            tower = int(d["tower"])
            if (not last or last[0] != ms or last[1]["result"] != "ok" or int(last[1]["b"]) != tower
                    or last[1]["first"] != d["worker"] or tower <= 0 or tower in towers):
                raise ValueError(f"covering tower without a matching site at {ms}")
            towers[tower] = ms
            last = None
        elif verb == "building.lost":
            d = game_log.kv(body)
            lost[int(d["id"])] = ms, int(d["built"])
        elif verb == "hit" and towers:
            d = game_log.kv(body)
            source = int(d["source"])
            if source in towers and int(d["owner"]) == 3-seat:
                fired[source] += 1
    if pending:
        raise ValueError("missing wall repair receipt")
    return accepted, held, lost, dict(warnings=warned, swaps=switches, towers=len(towers), unfinished=sum(
        i in lost and not lost[i][1] for i in towers), firing=len(fired), hits=sum(fired.values()))


def trip_metrics(lines, seat, end, first):
    """Follow the same contested wall in the control and the trial, including the first missed job."""
    accepted, held, lost, towers = dispatch(lines, seat, end)
    linked = Counter()
    crossing_deaths = 0
    for death in casualties(lines, seat):
        if death["ms"] > end:
            continue
        order, _ = before_contact(death)
        if not order or order["action"] != "repair":
            continue
        key = order["ms"], death["worker"], order["a"]
        if key in accepted:
            linked[key[2]] += 1
            crossing_deaths += accepted[key]["crossing"]
    ms, target = (first[0][0], first[0][2]) if first else (None, None)
    return dict(orders=len(accepted),
                workers=len({key[1] for key in accepted}), under_fire=sum(int(d["fire"]) > 0 for d in accepted.values()),
                waits=len(held), deaths=sum(linked.values()), crossing=sum(d["crossing"] for d in accepted.values()),
                crossing_deaths=crossing_deaths, first_ms=ms, wall=target,
                wall_orders=sum(key[2] == target for key in accepted), wall_deaths=linked[target],
                lost_ms=lost.get(target, (None,))[0], **towers)


def measure(folder):
    cfg, seed, _, end = arrivals.source(folder)
    seat = cfg["candidate_seat"]
    plain = folder.parent.name == "breachwatch"
    if plain or folder.parent.name == "gatecover":
        source = territory_rows.control_folder(cfg)
        ticks = (folder / "ticks").read_bytes()
        if not ticks or not (source / "ticks").read_bytes().startswith(ticks):
            raise ValueError(f"observer or gate intervention changed the game on {seed}")
    watch = folder.parent.parent / "breachwatch" / folder.name
    reference = folder.parent.parent / "breachfire" / folder.name
    if folder.parent.name != "gatecover":
        if not plain:
            window_pairs.check(watch, folder, ["civ.lua"])
        if arrivals.source(reference)[3] != end:
            raise ValueError(f"unequal repair windows on {seed}")
        first = dispatch(game_log.path_lines(reference / "game.log"), seat, end)[1]
    else:
        first = []
    lines = list(game_log.path_lines(folder / "game.log"))
    return dict(seed=seed, seat=seat, policy=folder.parent.name, end_ms=end, **trip_metrics(lines, seat, end, first))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    group = p.add_mutually_exclusive_group(required=True)
    group.add_argument("--controls", type=Path, nargs="+")
    group.add_argument("--saved", type=Path, nargs="+")
    args = p.parse_args()
    if args.controls:
        rows = [dict(seed=int(d.name), seat=seat,
                     **previous_job(casualties(game_log.path_lines(d / "game.log"), seat)))
                for d in args.controls for seat in (1, 2)]
    else:
        rows = [measure(d) for d in args.saved]
    if not rows or len(rows) != len({(r["seed"], r["seat"], r.get("policy")) for r in rows}):
        p.error("missing or repeated comparison")
    window_pairs.write(sys.stdout, rows)
