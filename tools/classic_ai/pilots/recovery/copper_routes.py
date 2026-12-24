"""Follow a local metal survey through its next recorded command and nearby mine reports."""
import argparse
import math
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


def lengths(trips, sites, roll, end):
    """Use straight-line distances. A later order does not prove the scout arrived."""
    until = min(end, roll + 1_800_000)
    totals = dict(orders=len(trips), distance=0, later_command=0, delay_ms=0,
                  first_leg=None, longest=None)
    details = []
    for trip in trips:
        span = math.hypot(trip["tx"]-trip["x"], trip["ty"]-trip["y"])
        if totals["first_leg"] is None:
            totals["first_leg"] = round(span, 3)
        totals["longest"] = max(totals["longest"] or 0, round(span, 3))
        totals["distance"] += span
        delay = None
        if trip.get("next_ms") is not None:
            delay = trip["next_ms"]-trip["start_ms"]
            if delay < 0:
                raise ValueError("command before trip")
            totals["later_command"] += 1
            totals["delay_ms"] += delay
        details.append(dict(trip, distance=round(span, 3), delay_ms=delay))
    totals["distance"] = round(totals["distance"], 3)
    for metal in ("iron", "gold"):
        nearby = [site for site in sites if site["kind"] == metal and site["first_ms"] < until]
        staffed = [s["full_ms"] for s in nearby if s["full_ms"] and s["full_ms"] < until]
        totals[metal+"_near"] = len(nearby)
        totals[metal+"_full"] = len(staffed)
        totals[metal+"_first_full_ms"] = min(staffed, default=None)
    return totals, details


def survey_audit(root, games, output, *, jobs_only=False):
    """Require every arm at the same horizon, including games that never divert a scout."""
    modules = {"home": (), "third": ("explore.lua",), "arc": ("explore.lua",),
               "quarry": ("explore.lua", "resource.lua")}
    if jobs_only:
        del modules["arc"]
    trials, seen = set(), {}
    summary, trips_table, patches = [], [], []
    for row in panel.stats.read([games]):
        n, i, seat, end = (int(row[k]) for k in ("seed", "offset", "seat", "sample_ms"))
        name = row["policy"]
        if name not in modules or (n, i, name) in trials:
            raise ValueError("invalid or duplicate metal trial")
        trials.add((n, i, name))
        run = panel.audit.load(root, n, name, modules[name], i, seen, keep_openings=True)
        if (run.seat != seat or end != run.game[2][seat][end//30_000]["ms"]
                or str(run.roll_ms or "") != row["roll_ms"]):
            raise ValueError("different seat, sample or Copper transition")
        panel.audit.same(seen, (n, "comparison"), end, run.path)
        log = list(panel.audit.LOG.path_lines(run.path/"game.log"))
        data = list(trips(log, seat, end, observed=False))
        if len(data) != int(row.get("surveys") or 0) or (data and not run.roll_ms):
            raise ValueError("inconsistent number of trips")
        links = list(new_mines(log, seat, data, end))
        sums, details = lengths(data, links, run.roll_ms or end, end)
        key = dict(seed=n, seat=seat, offset=i, policy=name, sample_ms=end)
        summary.append(key | sums)
        trips_table.extend(key | t for t in details)
        patches.extend(key | site for site in links)
    pairs = {(seed, offset) for seed, offset, name in trials}
    if not pairs or any((n, i, a) not in trials for n, i in pairs for a in modules):
        raise ValueError("incomplete metal trials")
    output.mkdir(exist_ok=True, parents=True)
    panel.write(output/"distances.csv", summary)
    panel.write(output/"orders.csv", trips_table, ["seed", "seat", "offset", "policy", "start_ms"])
    panel.write(output/"sites.csv", patches, ["seed", "seat", "offset", "policy", "patch"])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("games", type=Path)
    p.add_argument("target", type=Path)
    survey = p.add_mutually_exclusive_group()
    survey.add_argument("--metals", action="store_true", help="compare the three mine surveys to the control")
    survey.add_argument("--jobs", action="store_true", help="require only the original and job-aware surveys")
    p.add_argument("--watch", type=int, nargs=2, metavar=("SEED", "OFFSET"), action="append", default=[])
    args = p.parse_args()
    if args.metals or args.jobs:
        if args.watch:
            p.error("do not combine the route comparison and army observer")
        survey_audit(args.root, args.games, args.target, jobs_only=args.jobs)
        sys.exit(0)
    rows = panel.stats.read([args.games])
    trips_table, sites = analyze(args.root, rows, {tuple(pair) for pair in args.watch})
    args.target.mkdir(exist_ok=True, parents=True)
    panel.write(args.target/"orders.csv", trips_table)
    panel.write(args.target/"sites.csv", sites, ["seed", "seat", "offset", "patch"])
