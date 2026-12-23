"""Follow a local metal survey through its next recorded command and nearby mine reports."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import copper_scouts as scouts
from copper_orders import supply

PROBE = re.compile(r"next next\.print classic_lua scout\.army (begin|end)=(\d+) ")
SURVEY = re.compile(r"next next\.print classic_lua scout\.survey id=(\d+) class=(\w+) "
                    r"from=(\d+),(\d+) to=(\d+),(\d+) ")
GOAL = re.compile(r"next next\.cmd move n=1 a=(\d+) b=(\d+) ")


def trips(lines, seat, end, *, observed):
    """Use the active command ID, since a unit may have upgraded after its draft."""
    orders = []
    starts = []
    bracket = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next " not in line:
            continue
        _, ms, who, body = line.split(" ", 3)
        ms = int(ms)
        if who != f"p{seat}" or ms > end:
            continue
        if "classic_lua scout.army " in body:
            m = PROBE.match(body)
            if not m or not observed:
                raise ValueError("unexpected group receipt")
            pair = ms, int(m[2])
            if m[1] == "begin":
                if bracket:
                    raise ValueError("nested group receipt")
                bracket = pair
            else:
                if pair != bracket:
                    raise ValueError("missing matching group receipt")
                bracket = None
        elif "classic_lua scout.survey " in body:
            m = SURVEY.match(body)
            if not m or not orders:
                raise ValueError("missing survey order")
            prev = orders[-1]
            x, y, tx, ty = map(int, m.groups()[2:])
            if (prev["ms"], prev["dest"]) != (ms, (tx, ty)) or prev["inside"]:
                raise ValueError("missing successful solo survey movement")
            starts.append((len(orders), dict(start_ms=ms, scout=int(m[1]), unit=m[2], active_id=prev["unit"],
                                             x=x, y=y, tx=tx, ty=ty)))
        elif (m := scouts.ORDER.match(body)) and m[1] != "stance":
            goal = GOAL.match(body)
            orders.append(dict(ms=ms, verb=m[1], n=int(m[2]), unit=int(m[3]), inside=bracket,
                               dest=tuple(map(int, goal.groups())) if goal else None))
    if bracket:
        raise ValueError("unclosed group receipt")
    for ix, r in starts:
        nxt = next((o for o in orders[ix:] if o["unit"] == r["active_id"]), None)
        if nxt:
            trace = nxt["inside"]
            if trace and trace[0] != nxt["ms"]:
                raise ValueError("late command in group bracket")
            r.update(next_ms=nxt["ms"], verb=nxt["verb"], n=nxt["n"],
                     to_x=nxt["dest"][0] if nxt["dest"] else None, to_y=nxt["dest"][1] if nxt["dest"] else None,
                     to_start=int(nxt["dest"] == (r["x"], r["y"])),
                     army_order=int(trace == (nxt["ms"], r["scout"])) if observed else None)
        yield r


def new_mines(lines, seat, trips, end):
    """Associate a newly reported patch with a nearby destination. Other units can also reveal it."""
    sites = {}
    for report in supply.mines(supply.records(lines, seat, stop=end)):
        key = report["kind"], report["patch"]
        entry = sites.setdefault(key, dict(first=report, staffed=None))
        if report["status"] == "full" and entry["staffed"] is None:
            entry["staffed"] = report["ms"]
    for (kind, site), info in sites.items():
        r = info["first"]
        candidates = []
        for journey in trips:
            if 0 <= r["ms"] - journey["start_ms"] < 180_000:
                distance = (r["x"]-journey["tx"])**2 + (r["y"]-journey["ty"])**2
                if distance <= 8**2:
                    candidates.append((distance, -journey["start_ms"]))
        if candidates:
            distance, minus = min(candidates)
            yield dict(kind=kind, patch=site, x=r["x"], y=r["y"], start_ms=-minus, range2=distance,
                       first_ms=r["ms"], first_status=r["status"], full_ms=info["staffed"])


def analyze(folder, rows, cases):
    seen = {}
    routes, mines = [], []
    remaining = set(cases)
    for row in rows:
        if row["policy"] != "third" or not int(row.get("surveys") or 0):
            continue
        n, i, seat, end = (int(row[k]) for k in ("seed", "offset", "seat", "sample_ms"))
        game = panel.audit.load(folder, n, "third", ("explore.lua",), i, seen)
        watched = (n, i) in cases
        if watched:
            remaining.remove((n, i))
            replay = panel.audit.load(folder, n, "retrieval", ("explore.lua", "army.lua"), i, seen)
            panel.audit.check_replay(replay, game.path, observation="scout.army")
            game = replay
        if seat != game.seat or end not in {s["ms"] for s in game.game[2][seat].values()}:
            raise ValueError("wrong seat or clock")
        lines = list(panel.audit.LOG.path_lines(game.path/"game.log"))
        info = dict(seed=n, seat=seat, offset=i, sample_ms=end, observed=int(watched))
        data = list(trips(lines, seat, end, observed=watched))
        if len(data) != int(row["surveys"]):
            raise ValueError("survey count does not match")
        routes.extend(info | item for item in data)
        mines.extend(info | item for item in new_mines(lines, seat, data, end))
    if remaining:
        raise ValueError("missing an observed survey")
    return routes, mines


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("games", type=Path)
    p.add_argument("target", type=Path)
    p.add_argument("--watch", type=int, nargs=2, metavar=("SEED", "OFFSET"), action="append", default=[])
    args = p.parse_args()
    rows = panel.stats.read([args.games])
    trips_table, sites = analyze(args.root, rows, {tuple(pair) for pair in args.watch})
    args.target.mkdir(exist_ok=True, parents=True)
    panel.write(args.target/"orders.csv", trips_table)
    panel.write(args.target/"sites.csv", sites, ["seed", "seat", "offset", "patch"])
