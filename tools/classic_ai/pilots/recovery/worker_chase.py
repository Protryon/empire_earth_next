"""Trace the same citizen defenders through a raid or a paired pursuit decision."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel
import metal_crews

orders = metal_crews.worker_orders


def commands(lines, seat, end):
    """Only admit verifiable groups. Keep the time limit exclusive."""
    parts = []
    for line in lines:
        event = orders.EVENT.match(line)
        if not event:
            continue
        ms = int(event[1])
        # The final sample can fall between the two players' updates.
        # Either player's timestamp establishes the simulation clock.
        if ms >= end:
            if parts:
                raise ValueError("missing group receipt")
            return
        if int(event[2]) != seat:
            continue
        verb, body = event[4], event[5].partition(" | ")[0]
        if verb not in ("next.members", "next.cmd", "next.print", "next.death", "hit", "deposit"):
            continue
        data = orders.game_log.kv(body)
        if verb == "next.members":
            ids = tuple(int(v) for v in data["units"].split(","))
            parts.append((ms, body.split()[0], data["ids"], ids))
        elif verb == "next.cmd":
            action = body.split()[0]
            members = orders.selection(parts, ms, action, data) if parts else []
            parts.clear()
            if data.get("result") == "ok" and action in orders.COMMANDS:
                # Soldier-only groups omit next.members. A first ID by
                # itself never establishes the composition of a group.
                if int(data["n"]) == 1:
                    members = [int(data["first"])]
                yield ms, action, data, members
        elif verb == "next.print" and body.startswith("classic_lua militia fight "):
            yield ms, "fight", data, []
        elif verb == "next.death" and data.get("unit") == "citizen" and not orders.game_log.off_map_citizen(body):
            yield ms, "death", data, [int(data["id"])]
        elif verb == "hit" and int(data["owner"]) > 0 and int(data["owner"]) != seat:
            yield ms, "hit", data, [int(data["source"])]
        elif verb == "deposit":
            yield ms, "deposit", data, [int(data["unit"])]
    raise ValueError("log ends before the observation window")


def outcomes(events, crew, start, windows):
    """Keep tracking the original IDs across new orders and further releases."""
    damage, deaths, loads = [], {}, []
    retasked, gathering, recalled = {}, {}, {}
    for t, verb, data, team in events:
        if t < start:
            continue
        if verb == "deposit":
            loads.append((t, team[0], int(data["amount"])))
        for uid in crew.intersection(team):
            if verb == "death":
                if uid in deaths:
                    raise ValueError("duplicate casualty")
                deaths[uid] = t, data
            elif verb == "hit":
                damage.append((t, uid, int(data["hp"])))
            elif verb == "attack" and t > start:
                recalled.setdefault(uid, t)
            elif verb == "gather":
                gathering.setdefault(uid, t)
            elif verb in ("move", "stop"):
                retasked.setdefault(uid, t)

    for window in windows:
        stop = start + window*1000
        dead = [d for t, d in deaths.values() if t < stop]
        hits = [(u, v) for t, u, v in damage if t < stop]
        moving = sum(t < stop for t in retasked.values())
        yield dict(seconds=window, crew=len(crew), attacked_again=sum(t < stop for t in recalled.values()),
                   moved_or_stopped=moving, new_gather_order=sum(t < stop for t in gathering.values()),
                   dealt_by=len({u for u, _ in hits}), damage=sum(v for _, v in hits), deaths=len(dead),
                   deaths_far=sum(int(d["d"]) > 15 for d in dead),
                   deaths_at_tower=sum(":b_guard_tower_" in d["killer"] for d in dead),
                   deaths_fighting=sum(d["doing"] == "fight" for d in dead),
                   farthest_death=max((int(d["d"]) for d in dead), default=None),
                   crew_deposited=sum(v for t, u, v in loads if t < stop and u in crew),
                   all_deposited=sum(v for t, _, v in loads if t < stop))


def follow(lines, seat, start, seconds):
    """The first order can split across targets. Ignore later groups when defining the cohort."""
    events = commands(lines, seat, start + seconds*1000)
    crew, targets = set(), set()
    pending, raiders = None, None
    for t, verb, data, team in events:
        if t < start:
            continue
        if t != start:
            break
        if verb == "fight":
            if pending is not None or int(data["soldiers"]) or int(data["citizens"]) <= 0:
                raise ValueError("expected one citizen-only militia order")
            pending = int(data["citizens"])
            raiders = int(data["raiders"])
        elif pending:
            if verb != "attack" or not team or len(team) > pending or crew.intersection(team):
                raise ValueError("unverified first selection")
            crew.update(team)
            pending -= len(team)
            targets.add(int(data["a"]))
            if not pending:
                break
    if not crew or pending:
        raise ValueError("missing or incomplete citizen attack")
    windows = sorted({n for n in (30, 60, 90, 120, 180, 300, seconds) if n <= seconds})
    result = []
    for row in outcomes(events, crew, start, windows):
        # Ordinary playtests do not have the benchmark deposit stream.
        del row["crew_deposited"], row["all_deposited"]
        result.append(dict(seat=seat, attack_ms=start, raiders=raiders, targets=len(targets)) | row)
    return result


def first_stop(lines, seat, start):
    """Verify that a pursuit stop was the first differing decision in the panel."""
    detail = orders.order_summary(lines, seat, include_pursuits=True)
    stops = [r for r in detail["pursuits"] if r["ms"] == start and r["code"] == "ok"]
    if len(stops) != 1 or not stops[0]["workers"]:
        raise ValueError("missing first pursuit stop")
    stop, = stops
    crew = {u["worker"] for u in stop["workers"]}
    if len(crew) != stop["stopped"] or any(not u["previous"] or u["previous"]["action"] != "attack"
                                          for u in stop["workers"]):
        raise ValueError("expected an active attack by each worker")
    return crew, {u["previous"]["a"] for u in stop["workers"]}, stop.get("first", {}).get("at")


def threat(lines, seat, start, windows, crew, targets, site):
    """Do the original targets later deal damage to anyone else at the site?"""
    hits, dead = [], {}
    for t, verb, body in metal_crews.events(lines, 3-seat, start+max(windows)*1000):
        if t < start or verb not in ("hit", "unit.death", "next.death"):
            continue
        data = orders.game_log.kv(body)
        if verb == "hit":
            uid = int(data["source"])
            if uid in targets and int(data["owner"]) == seat:
                other = int(data["victim"]) not in crew
                near = (int(data["x"])-site[0])**2 + (int(data["y"])-site[1])**2 <= 225
                hits.append((t, uid, int(data["hp"]), other, near))
        elif (uid := int(data["id"])) in targets:
            if uid in dead:
                raise ValueError("duplicate raider loss")
            dead[uid] = t
    for window in windows:
        stop = start + window*1000
        active = [(u, hp, other, near) for t, u, hp, other, near in hits if t < stop]
        yield dict(targets=len(targets), targets_dead=sum(t < stop for t in dead.values()),
                   targets_fought=len({u for u, *_ in active}),
                   targets_hit_others=len({u for u, _, other, _ in active if other}),
                   target_damage=sum(hp for _, hp, _, _ in active),
                   others_damage=sum(hp for _, hp, other, _ in active if other),
                   site_damage=sum(hp for _, hp, _, near in active if near))


def matched(banks, games):
    seen = set()
    for a, b in zip(games[::2], games[1::2], strict=True):
        coords = ("seed", "seat", "offset")
        key = tuple(int(a[k]) for k in coords)
        if (key in seen or key[1] not in (1, 2) or a["order_ms"] or a["policy"] == b["policy"]
                or any(a[k] != b[k] for k in (*coords, "sample_ms"))):
            raise ValueError("mismatched pursuit games")
        seen.add(key)
        if not b["order_ms"]:
            continue
        start = int(b["order_ms"])
        if start+900_000 > int(b["sample_ms"]):
            raise ValueError("short follow-up")
        paths = [copper_panel.folder_for(banks[0], row, banks[1]) / "game.log" for row in (a, b)]
        crew, targets, site = first_stop(orders.game_log.path_lines(paths[1]), key[1], start)
        if not site or len(site) != 2:
            raise ValueError("missing first site")
        windows = (60, 300, 900)
        for row, path in zip((a, b), paths):
            events = commands(orders.game_log.path_lines(path), key[1], start+900_000)
            enemy = threat(orders.game_log.path_lines(path), key[1], start, windows, crew, targets, site)
            for stats, danger in zip(outcomes(events, crew, start, windows), enemy, strict=True):
                if stats["seconds"] == 900 and not stats["all_deposited"]:
                    raise ValueError("missing deposit stream")
                yield dict(zip(coords, key)) | dict(policy=row["policy"], order_ms=start) | stats | danger


def common_start(rows):
    """Check that all four policies share the same history up to the first stop."""
    if len(rows) != 4 or len({r["sample_ms"] for r in rows}) != 1:
        raise ValueError("unmatched game clocks")
    if rows[0]["order_ms"] is not None:
        raise ValueError("reference changed")
    start = rows[1]["order_ms"]
    if start is None or start+900_000 > rows[0]["sample_ms"]:
        raise ValueError("missing or late first stop")
    for row in rows[1:]:
        at = row["order_ms"]
        if at is None or at < start or any(row[k] is not None and row[k] < at
                                          for k in ("tick_ms", "opponent_ms")):
            raise ValueError("unmatched opening before release")
    return start


def limits(banks, games):
    """Use the same IDs and start clock even when a later policy stops a different group."""
    audit = copper_panel.audit
    arms = ("logRiders", "tenChase", "earlyChase", "longChase")
    coords, known = set(), {1: {}, 2: {}}
    for item in games:
        seed, seat, offset = (int(item[k]) for k in ("seed", "seat", "offset"))
        if seat not in known or offset or (seed, seat) in coords:
            raise ValueError("duplicate or invalid game")
        coords.add((seed, seat))
        runs = [audit.load(banks[seat-1], seed, arm, ("militia.lua",), 0, known[seat],
                           keep_openings=True, from_start=True) for arm in arms]
        if any(g.seat != seat or g.seconds != 9000 for g in runs):
            raise ValueError("wrong seat or time limit")
        scripts = [audit.verified_modules(g.path/"scripts", seat) for g in runs]
        if len({s["militia.lua"] for s in scripts}) != len(runs):
            raise ValueError("expected different pursuit policies")
        end = min(max(g.game[2][g.seat]) for g in runs)
        rows = [audit.position(g, end) | audit.compare(g, runs[0], earliest=0) for g in runs]
        start = common_start(rows)
        paths = [g.path/"game.log" for g in runs]
        groups = [first_stop(orders.game_log.path_lines(p), seat, row["order_ms"])
                  for p, row in zip(paths[1:], rows[1:])]
        crew, targets, site = groups[0]
        if not site or len(site) != 2:
            raise ValueError("missing initial site")
        for path, row in zip(paths, rows):
            horizon = (60, 300, 900)
            events = commands(orders.game_log.path_lines(path), seat, start+900_000)
            enemy = threat(orders.game_log.path_lines(path), seat, start, horizon, crew, targets, site)
            common = {k: row[k] for k in ("seed", "seat", "offset", "policy", "order_ms", "sample_ms",
                                          "end_ms", "result", "workers", "army", "land_combat_deaths",
                                          "deposited", "deposited_gold", "deposited_iron", "bronze_ms",
                                          "enemy_land_combat_deaths", "enemy_deposited", "military_exchange",
                                          "deposit_net_advantage")}
            for stats, danger in zip(outcomes(events, crew, start, horizon), enemy, strict=True):
                if stats["seconds"] == 900 and not stats["all_deposited"]:
                    raise ValueError("missing deposit stream")
                yield common | dict(start_ms=start) | stats | danger


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="command", required=True)
    single = sub.add_parser("playtest")
    single.add_argument("log", type=Path)
    single.add_argument("output", type=Path)
    single.add_argument("--seat", type=int, required=True)
    single.add_argument("--attack-ms", type=int, required=True)
    single.add_argument("--seconds", type=int, default=300, choices=(120, 180, 300, 600))
    for name in ("matched", "limits"):
        panel = sub.add_parser(name)
        panel.add_argument("banks", type=Path, nargs=2)
        panel.add_argument("games", type=Path)
        panel.add_argument("output", type=Path)
    a = p.parse_args()
    if a.command == "playtest":
        rows = follow(orders.game_log.path_lines(a.log), a.seat, a.attack_ms, a.seconds)
    else:
        with a.games.open() as f:
            score = limits if a.command == "limits" else matched
            rows = list(score(a.banks, list(csv.DictReader(f))))
    copper_panel.write(a.output, rows)
