"""Reconcile a Classic direct anti-siege decision with its accepted attack order."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_orders

TAG = "classic_lua siege.respond "


def check(stamp, data, last):
    """Older reports counted the whole selection in sent, even units already attacking."""
    if not last or last[:2] != (stamp, "attack"):
        raise ValueError("missing anti-siege command")
    cmd = last[2]
    if cmd["result"] != "ok" or cmd["a"] != data["target"]:
        raise ValueError("wrong order for siege response")
    accepted = int(cmd["n"])
    selected = int(data.get("selected", data["sent"]))
    cavalry = int(data["cavalry"])
    continuing = eligible = None
    if not 0 < accepted <= selected or not 0 <= cavalry <= selected:
        raise ValueError("bad selection or admitted force")
    if "selected" in data or "eligible" in data or "continuing" in data:
        if not {"selected", "eligible", "continuing"}.issubset(data):
            raise ValueError("incomplete anti-siege receipt")
        continuing, eligible = int(data["continuing"]), int(data["eligible"])
        if int(data["sent"]) != accepted or not 0 <= continuing <= selected-accepted or selected > eligible:
            raise ValueError("counterattack disagrees with command receipt")
    return dict(ms=stamp, target=int(data["target"]), selected=selected, cavalry=cavalry,
                accepted=accepted, continuing=continuing, eligible=eligible, first=int(cmd["first"]))


def decisions(lines, seat):
    last = None
    for raw in lines:
        m = worker_orders.EVENT.match(raw.removeprefix("debugstring "))
        if not m or int(m[2]) != seat:
            continue
        stamp = int(m[1])
        fields = m[5].partition(" |")[0]
        if m[4] == "next.cmd":
            last = stamp, fields.partition(" ")[0], worker_orders.game_log.kv(fields)
        elif m[4] == "next.print" and fields.startswith(TAG):
            yield "respond", check(stamp, worker_orders.game_log.kv(fields), last)
            last = None
        elif m[4] == "next.print" and fields.startswith(("classic_lua siege.wait ", "classic_lua siege.wave ")):
            d = worker_orders.game_log.kv(fields)
            size, delay = int(d["pool"]), int(d["elapsed"])
            ready = int(d["ready"]) if "ready" in d else None
            target = int(d["target"])
            members = tuple(map(int, d["members"].split(","))) if "members" in d else ()
            if (size < 1 or target < 1 or not 0 <= delay <= stamp or
                    ready is not None and not 0 <= ready <= size):
                raise ValueError("invalid counterattack readiness")
            if members and (len(set(members)) != size or len(members) != size or min(members) <= 0):
                raise ValueError("invalid counterattack roster")
            yield fields.split()[1].split(".")[1], dict(ms=stamp, pool=size, elapsed=delay, ready=ready,
                                                        target=target, members=members)
            last = None


def orders(lines, seat):
    return (record for kind, record in decisions(lines, seat) if kind == "respond")


def counters(lines, seat):
    """Pair each release decision with its own receipt. Troops can already be in combat."""
    actions = {"respond": [], "wait": [], "wave": []}
    for kind, record in decisions(lines, seat):
        actions[kind].append(record)
    releases = {(r["ms"], r["target"]): r for r in actions["respond"]}
    if len(releases) != len(actions["respond"]):
        raise ValueError("duplicate counterattack")
    for wave in actions["wave"]:
        order = releases.get((wave["ms"], wave["target"]))
        if wave["members"] and order and (order["first"] not in wave["members"] or order["selected"] != wave["pool"]):
            raise ValueError("counterattack roster does not match command")
        wave["new"] = order["accepted"] if order else 0
    return actions


def timings(actions):
    waits, waves = actions["wait"], actions["wave"]
    return counts(actions["respond"]) | dict(
        waits=len(waits), solo_checks=sum(w["pool"] == 1 for w in waits),
        first_wait_ms=waits[0]["ms"] if waits else None,
        releases=len(waves), no_receipt=sum(w["new"] == 0 for w in waves),
        release_single=sum(w["new"] == 1 for w in waves),
        release_pair=sum(w["new"] == 2 for w in waves),
        release_trio=sum(w["new"] == 3 for w in waves),
        release_four=sum(w["new"] >= 4 for w in waves),
        first_release_ms=waves[0]["ms"] if waves else None,
        first_release=waves[0]["new"] if waves else 0,
        longest_ms=max((w["elapsed"] for w in waits + waves), default=0))


def first_charge(lines, seat, actions, stop):
    """Follow only the first named, released team for up to a minute, even if the target changes."""
    wave = next((w for w in actions["wave"] if w["members"] and w["new"]), None)
    if wave is None or wave["ms"] >= stop:
        return None
    start, target = wave["ms"], wave["target"]
    end = min(stop, start + 60000)
    team = set(wave["members"])
    dead, active, shooters = set(), set(), set()
    damage = threat = 0
    first = killed = None
    for raw in lines:
        m = worker_orders.EVENT.match(raw.removeprefix("debugstring "))
        if not m or not start <= int(m[1]) < end:
            continue
        ms, side = int(m[1]), int(m[2])
        if m[4] == "hit" and side == seat:
            d = worker_orders.game_log.kv(m[5].partition(" |")[0])
            uid = int(d["source"])
            if uid not in team or int(d["owner"]) == seat or ms == start:
                continue
            active.add(uid)
            if int(d["victim"]) == target:
                shooters.add(uid)
                damage += int(d["hp"])
                if first is None:
                    first = ms-start
            else:
                threat += int(d["hp"])
        elif m[4] == "unit.death":
            d = worker_orders.game_log.kv(m[5].partition(" |")[0])
            uid = int(d["id"])
            if uid in team:
                if side != seat or uid in dead:
                    raise ValueError("inconsistent counterattack casualty")
                dead.add(uid)
            elif uid == target:
                if side == seat or killed is not None:
                    raise ValueError("inconsistent siege casualty")
                killed = int(d["last"]) in team
    return dict(launch=start, tracked_ms=end-start, crew=len(team), ordered=wave["new"],
                losses=len(dead), hit_enemy=len(active), hit_gun=len(shooters), first_ms=first,
                gun_damage=damage, other_damage=threat, gun_lost=int(killed is not None), finished=int(bool(killed)))


def verify_trace(old, new, seat):
    """Require byte-identical replay after translating only the observed seat's new fields."""
    if (old/"ticks").read_bytes() != (new/"ticks").read_bytes():
        raise ValueError("counterattack instrumentation changed simulation ticks")
    before = (old/"game.log").read_bytes()
    after = (new/"game.log").read_bytes()
    records = list(orders(after.decode(errors="replace").splitlines(), seat))
    tag = re.escape(f" p{seat} next next.print {TAG}".encode())
    fields = tag + (rb"target=\d+ type=\S+ sent=\d+ cavalry=(\d+) selected=(\d+) continuing=\d+ eligible=\d+")
    def legacy(m):
        return m[0].partition(b" sent=")[0] + b" sent=" + m[2] + b" cavalry=" + m[1]
    restored, changes = re.subn(fields, legacy, after)
    if not records or changes != len(records) or before != restored:
        raise ValueError("counterattack trace missing or changed outside receipt")
    return counts(records)


def counts(records):
    """Count one new order separately from a one-fighter selection or a confirmed reinforcement."""
    singles = [r for r in records if r["accepted"] == 1]
    alone = [r["first"] for r in singles if r["selected"] == 1]
    return dict(responses=len(records), targets=len({r["target"] for r in records}),
                selected=sum(r["selected"] for r in records), selected_one=len(alone),
                unique_selected_one=len(set(alone)), joining=sum(bool(r["continuing"]) for r in singles),
                accepted=sum(r["accepted"] for r in records), single=len(singles),
                unique_single=len({r["first"] for r in singles}),
                first_ms=records[0]["ms"] if records else None,
                first_order=records[0]["accepted"] if records else 0)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("log", type=Path)
    p.add_argument("--seat", type=int, required=True)
    p.add_argument("--compare", type=Path, help="previous game.log with adjacent ticks to verify logging only")
    args = p.parse_args()
    if args.compare:
        if args.log.name != "game.log" or args.compare.name != "game.log":
            p.error("--compare requires two game.log paths")
        print(verify_trace(args.compare.parent, args.log.parent, args.seat))
    else:
        print(timings(counters(worker_orders.game_log.path_lines(args.log), args.seat)))
