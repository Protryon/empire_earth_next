"""Check which siege weapons actually joined a raid and hit an opponent before release."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_army_march import GUNS
import raid_parties as parties
import town_traffic


def check(orders, request, sent, members):
    """The proposed replacement must appear in the stated slot of the final roster."""
    total = int(sent["guns"])
    n = int(sent["sent"])
    if len(members) != n or not 0 <= total <= n:
        raise ValueError("incomplete raid or impossible gun count")
    if request is None:
        if orders:
            raise ValueError("transfer with no escort request")
    elif (int(request["n"]) != n or int(request["add"]) != len(orders)
          or int(request["guns"]) + len(orders) != total or total > int(request["want"])):
        raise ValueError("escort request differs from departure")
    seen, replaced = set(), set()
    for d in orders:
        slot, gun = int(d["slot"]), d["gun"]
        if (not 1 <= slot <= n or members[slot-1] != gun or gun in seen
                or d["out"] in members or d["out"] in replaced or d["type"] not in GUNS
                or (d["role"] == "free") != (int(d["from"]) == -1)):
            raise ValueError("invalid transferred gun")
        seen.add(gun)
        replaced.add(d["out"])
    return dict(guns=total, requested=request is not None, added=len(orders),
                from_guard=sum(d["role"] == "army" and d["task"] == "defend"
                               and d.get("phase") != "wait" for d in orders),
                from_wait=sum(d["role"] == "army" and d.get("phase") == "wait" for d in orders),
                from_pool=sum(d["role"] == "pool" for d in orders),
                from_free=sum(d["role"] == "free" for d in orders),
                sources=" ".join(d["from"] for d in orders),
                weapons=" ".join(d["gun"] for d in orders),
                recalled="", fired=0, extra_hits=0, extra_buildings=0, extra_towers=0)


def observe(lines, seat, end, launches):
    """Use the same event order and exact lifetime as the party cost report."""
    stamp = request = group = active = None
    members, orders, guns = [], [], {}
    fired = set()
    for line in lines:
        yield line
        m = parties.worker_orders.EVENT.match(line)
        if not m or int(m[1]) > end:
            continue
        ms = int(m[1])
        if int(m[2]) != seat:
            if active and int(m[2]) == 3 - seat and m[4] == "building.lost":
                d = parties.game_log.kv(m[5])
                if d.get("last") in guns and d["last_owner"] == str(seat) and d["built"] == "1":
                    active["extra_buildings"] += 1
                    active["extra_towers"] += d["unit"].startswith("b_guard_tower_")
            continue
        if m[3] == "combat" and m[4] == "hit" and active:
            d = parties.game_log.kv(m[5])
            if int(d["owner"]) == 3 - seat and d["source"] in guns:
                fired.add(guns[d["source"]])
                active["fired"] = len(fired)
                active["extra_hits"] += 1
            continue
        if m[4] != "next.print":
            continue
        body = m[5].partition(" |")[0].removeprefix("classic_lua ")
        if not body.startswith(("strategy.transfer ", "strategy.escort ", "party.", "army.raid ",
                                "group gone ", "dispatch.release ")):
            continue
        d = parties.game_log.kv(body)
        if body.startswith(("strategy.transfer ", "strategy.escort ", "party.sent ")):
            if active or stamp not in (None, ms):
                raise ValueError("overlapping or late raid orders")
            stamp = ms
            if body.startswith("party.sent "):
                group = d["id"]
                members.extend(d["members"].split(","))
            elif body.startswith("strategy.transfer "):
                orders.append(d)
            else:
                if request:
                    raise ValueError("duplicate escort request")
                request = d
        elif body.startswith("army.raid sent=") and stamp is not None:
            if stamp != ms or group is None or ms in launches:
                raise ValueError("unmatched raid launch")
            active = launches[ms] = check(orders, request, d, members)
            guns = {d["gun"]: d["gun"] for d in orders}
            fired.clear()
            stamp, request, members, orders = None, None, [], []
        elif body.startswith("army.raid done ") or (body.startswith("group gone ") and d.get("id") == group):
            active = group = None
        elif active and d.get("id") == group:
            if body.startswith("dispatch.release "):
                active["recalled"] = d["why"]
            elif body.startswith("party.swap ") and d["old"] in guns:
                guns[d["new"]] = guns.pop(d["old"])
    if stamp is not None:
        raise ValueError("missing departure")


def measure(lines, seat, end):
    launches = {}
    observed = observe(lines, seat, end, launches)
    for trip in parties.measure(observed, seat, end, participation=True):
        extra = launches.pop(trip["at_ms"])
        yield trip | extra
    if launches:
        raise ValueError("unmatched transfer record")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("panel", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    rows = []
    with args.panel.open() as stream:
        for r in town_traffic.paired(list(csv.DictReader(stream))):
            game = {k: r[k] for k in ("seed", "seat", "policy", "sample_ms")}
            log = args.root / r["seed"] / f"{r['seat']}-{r['policy']}" / "game.log"
            for trip in measure(parties.game_log.path_lines(log), int(r["seat"]), int(r["sample_ms"])):
                rows.append(game | trip)
    if not rows:
        raise ValueError("no raids with complete rosters")
    with args.output.open("x", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
