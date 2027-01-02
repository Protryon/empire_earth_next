"""Report each Classic army crossing in one or more simulator or playtest game logs."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))

from artillery import GUNS


def rows(lines):
    """Read orders and actual arrivals separately. Follow equipment changes by ID."""
    seed = ""
    end = 0
    pending, march, links = {}, {}, {}
    equipment = {}
    trips, deaths, hits = [], [], []
    visits, seen = Counter(), set()

    def root(uid):
        while uid in links:
            uid = links[uid]
        return uid

    for raw in lines:
        if not raw.startswith(("EE-AI ", "EE-GAME ")):
            continue
        _, ms, player, msg = raw.split(None, 3)
        ms = int(ms)
        msg = msg.strip().partition(" |")[0].removeprefix("next next.print classic_lua ")
        if not msg.startswith(("start ", "sample ", "army.cross ", "army.march ", "army.swap ",
                               "embark.", "cp unit.death ", "cp building.lost ")):
            continue
        if msg.startswith("sample "):
            end = max(end, ms)
            continue
        f = dict(item.split("=", 1) for item in msg.split() if "=" in item)
        if msg.startswith("start "):
            if trips:
                raise ValueError("pass each game as a separate log")
            seed = f.get("seed", "")
            continue
        if msg.startswith("cp "):
            if "id" in f and msg.startswith("cp unit.death "):
                killer = f.get("killer", "").split(":")
                deaths.append((ms, player, f["id"], f.get("unit", "-"),
                               killer[1] if len(killer) > 1 else "-"))
            if f.get("last", "0") != "0" and f.get("built", "1") == "1":
                hits.append((ms, player, f["last"], msg.startswith("cp building.lost ")))
            continue
        if "id" not in f:
            continue
        key = player, f["id"]
        if msg.startswith("army.swap "):
            # Old orders can still identify a replacement by the first ID.
            old, new = root(f["old"]), root(f["new"])
            if old != new:
                links[new] = old
            equipment[player, old] = f.get("type")
            continue
        if msg.startswith("army.march "):
            if f["at"] == "1":
                march[key] = []
            for member in f["ids"].split(","):
                uid, _, name = member.partition(":")
                march.setdefault(key, []).append(uid)
                if name:
                    equipment[player, root(uid)] = name
            continue
        if msg.startswith("army.cross ") and " start " in msg:
            if key in pending:
                pending[key]["result"] = "superseded"
            trip = dict(seed=seed, player=player, group=key[1], start_ms=ms, objective=f["to"],
                        start_units=int(f["units"]), joined=0, guns_added=0, last_survey="", sea_threat="", air_threat="",
                        patrols=0, alternate=0, salvo_reports=0, board_ms="", ships=0, helicopters=0, sea_units=0,
                        air_units=0, recall="", result="open", end_ms="", landed=0, ids=[],
                        guns_landed="", untyped="", visit="", new_arrivals="")
            pending[key] = trip
            trips.append(trip)
            continue
        trip = pending.get(key)
        if trip is None:
            continue
        if msg.startswith("embark.survey "):
            trip.update(last_survey=f["route"], sea_threat=f["sea"], air_threat=f["air"])
        elif msg.startswith("embark.join "):
            if "added" in f:
                trip["joined"] += int(f["added"])
            else:
                # Older logs give the new group size, which can shrink
                # if some of the original members have died.
                trip["joined"] = max(trip["joined"], int(f["n"]) - trip["start_units"])
            source = pending.pop((player, f["from"]), None)
            if source:
                source.update(result="joined", end_ms=ms)
        elif msg.startswith("embark.guns "):
            trip["guns_added"] += int(f["added"])
        elif msg.startswith("embark.patrol "):
            trip["patrols"] += 1
        elif msg.startswith("embark.alternate "):
            trip["alternate"] += 1
        elif msg.startswith("embark.salvo ") and f["code"] == "ok":
            trip["salvo_reports"] += 1
        elif msg.startswith("embark.air "):
            trip.update(board_ms=ms, helicopters=int(f["craft"]), air_units=int(f["n"]))
        elif msg.startswith("embark.roster "):
            if len(trip["ids"])+1 != int(f["at"]):
                raise ValueError(f"missing or repeated roster chunk at {ms}")
            trip["ids"].extend(f["ids"].split(","))
        elif msg.startswith("embark.recall ") or " back why=" in msg:
            trip["recall"] = f["why"]
        elif msg.startswith("army.cross "):
            if " board " in msg:
                trip.update(board_ms=ms, ships=int(f["ships"]), sea_units=int(f["units"]))
            elif " landed " in msg:
                trip.update(end_ms=ms, result="landed", landed=int(f["n"]))
                # One group can reboard and unload at the same objective
                # hundreds of times. Count visits even on old logs, but
                # only identify new arrivals from an explicit roster.
                destination = player, trip["group"], trip["objective"]
                visits[destination] += 1
                trip["visit"] = visits[destination]
                if trip["ids"]:
                    arrivals = {(player, root(uid)) for uid in trip["ids"]}
                    trip["new_arrivals"] = len(arrivals - seen)
                    seen.update(arrivals)
                if not trip["ids"] and not trip["joined"] and not trip["guns_added"] and not int(f.get("screen", 0)):
                    ids = march.get(key, [])
                    if len(ids) == trip["landed"] == trip["start_units"]:
                        trip["march"] = ids
                # A march includes reserves that might never board. Capture
                # the actual party here, before another upgrade or trip.
                ids = trip["ids"] or trip.get("march", [])
                if ids:
                    names = [equipment.get((player, root(uid))) for uid in ids]
                    trip["guns_landed"] = sum(name in GUNS for name in names)
                    trip["untyped"] = names.count(None)
            elif " returned " in msg:
                trip.update(end_ms=ms, result="returned")
            elif "end" in f:
                trip.update(end_ms=ms, result=f["end"])
            if trip["end_ms"] != "":
                del pending[key]

    for trip in trips:
        roster = trip.pop("ids")
        # A live playtest may end between a roster chunk and the
        # confirmation of arrival. Count neither until both appear.
        if trip["result"] != "landed":
            roster = []
        members = {root(uid) for uid in roster or trip.pop("march", [])}
        routes = {(True, True): "mixed", (True, False): "sea", (False, True): "air"}
        trip["route"] = routes.get((bool(trip["ships"]), bool(trip["helicopters"])), "")
        trip["roster"] = ""
        if roster and len(members) != trip["landed"]:
            raise ValueError(f"invalid arrivals for {trip['player']} group {trip['group']}")
        if members:
            trip["roster"] = "arrived" if roster else "march"
        landed = trip["end_ms"]
        # A log may end soon after the last landing. Keep the confirmed
        # losses even then. Leave the fixed windows blank when truncated.
        casualties = {}
        if members:
            for t, p, u, name, killer in deaths:
                if p == trip["player"] and landed <= t <= landed + 300000 and root(u) in members:
                    casualties.setdefault(root(u), (t - landed, name, killer))
        trip["observed_lost"] = len(casualties) if members else ""
        trip["wiped_ms"] = (max(v[0] for v in casualties.values())
                            if members and len(casualties) == len(members) else "")
        for column, i in (("casualties", 1), ("killers", 2)):
            tally = Counter(v[i] for v in casualties.values())
            trip[column] = " ".join(f"{n}*{name}" for name, n in tally.most_common())
        for seconds in (60, 300):
            field = f"lost_{seconds}"
            trip[field] = ""
            if members and end >= landed + seconds*1000:
                trip[field] = sum(v[0] <= seconds*1000 for v in casualties.values())
        trip["units_300"], trip["buildings_300"] = "", ""
        trip["tower_losses_300"] = ""
        if trip["lost_300"] != "":
            trip["tower_losses_300"] = sum(killer.startswith("b_guard_tower_")
                                           for _, _, killer in casualties.values())
            by_group = [building for t,p,u,building in hits if p != trip["player"]
                        and landed <= t <= landed+300000 and root(u) in members]
            trip["buildings_300"] = sum(by_group)
            trip["units_300"] = len(by_group) - sum(by_group)
        yield trip


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path, nargs="+")
    args = parser.parse_args()
    writer = None
    for log in args.logs:
        with log.open(encoding="utf-8", errors="replace") as stream:
            for trip in rows(stream):
                if writer is None:
                    writer = csv.DictWriter(sys.stdout, fieldnames=list(trip), lineterminator="\n")
                    writer.writeheader()
                writer.writerow(trip)


if __name__ == "__main__":
    main()
