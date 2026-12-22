"""Measure observed AI location orders on real EE-SIM maps. See docs/path-bench.md."""
import argparse
import csv
from html import escape
import json
import math
import os
import re
from pathlib import Path
import statistics
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sim

MIN_TRIP = 3.0
ARRIVAL = 1.5
DOMAINS = ("land", "sea", "space")


def frames(path):
    ms, rows = None, {}
    with path.open() as f:
        for row in csv.reader(f):
            if row[0] == "@":
                if ms is not None:
                    yield ms, rows
                ms, rows = int(row[1]), {}
            else:
                rows[int(row[0])] = row[1:]
    if ms is None:
        raise ValueError(f"empty trace: {path}")
    yield ms, rows


def successor(row):
    """First sampled activity after the location order disappeared."""
    if len(row) < 8:
        return "Unknown"
    goal, active, command = map(int, row[3:6])
    kind = active or goal
    if kind in (2, 3):
        return "Attack"
    if kind == 6:
        return "Gather"
    if kind == 0 and command == 5000:
        return "Idle"
    return "Other"


class Trip:
    def __init__(self, ms, uid, row):
        x, y, _, tx, ty, domain, player, kind, group, *_ = row
        # Traces captured before the terrain columns were added remain readable.
        terrain, passable = map(int, row[12:14]) if len(row) >= 14 else (-1, -1)
        self.target = float(tx), float(ty)
        self.start = self.pos = float(x), float(y)
        self.start_ms = self.last = self.anchor_ms = ms
        self.anchor = self.pos
        self.distance = math.dist(self.start, self.target)
        self.remaining = self.distance
        self.travel = self.stall = self.blocked = self.requests = 0
        self.stop = {}
        self.ai_attack_ms = None
        self.next_activity = None
        self.next_fields = (None,) * 5
        self.route = self.route_details(row)
        self.peak_wait_rate = None
        self.last_collision = int(row[9])
        self.initial_requests = int(row[10])
        self.meta = dict(domain=domain, player=int(player), unit=uid, kind=int(kind),
                         grouped=int(group != "0"), start_ms=ms, x=float(x), y=float(y),
                         target_x=float(tx), target_y=float(ty), terrain=terrain, passable=passable)

    @staticmethod
    def route_details(row):
        if len(row) < 20:
            return {}
        return dict(stop_waypoint_x=float(row[14]), stop_waypoint_y=float(row[15]), stop_waypoints=int(row[16]),
                    stop_wait_ms=float(row[17]), stop_action=int(row[18]), stop_blocker=row[19])

    def observe(self, ms, row):
        if row[2] == "ended":
            self.next_activity = successor(row)
            if len(row) >= 8:
                self.next_fields = tuple(map(int, row[3:8]))
        pos = float(row[0]), float(row[1])
        self.travel += math.dist(self.pos, pos)
        self.pos = pos
        self.remaining = math.dist(pos, self.target)
        if math.dist(self.anchor, pos) >= 0.25:
            self.anchor_ms, self.anchor = ms, pos
        if len(row) >= 20 and (float(row[3]), float(row[4])) == self.target:
            # Compare consecutive samples of the same order only. A reset
            # between samples hides some elapsed time, so this is a lower bound.
            if ms > self.last and self.route:
                rate = (float(row[17]) - self.route["stop_wait_ms"]) / (ms - self.last)
                self.peak_wait_rate = max(self.peak_wait_rate or 0., rate)
            self.route = self.route_details(row)
            self.last_collision = int(row[9])
        elapsed = ms - self.anchor_ms
        if elapsed > self.stall:
            self.stall = elapsed
            # Terminal samples can belong to the next order. Keep the last
            # observed route for this order even if its final frame is missing.
            self.stop = dict(stop_start_ms=self.anchor_ms, stop_x=self.anchor[0], stop_y=self.anchor[1],
                             **self.route)
        self.last = ms

    def finish(self, status):
        seconds = (self.last - self.start_ms) / 1000
        columns = ("stop_start_ms", "stop_x", "stop_y", "stop_waypoint_x", "stop_waypoint_y",
                   "stop_waypoints", "stop_wait_ms", "stop_action", "stop_blocker")
        stop = {k: self.stop.get(k) if self.stall >= 5000 else None for k in columns}
        # The trace only gives the front waypoint. It is the endpoint only
        # when exactly one remains. A new order can arrive between samples.
        gap = offset = None
        if self.route.get("stop_waypoints") == 1:
            end = self.route["stop_waypoint_x"], self.route["stop_waypoint_y"]
            gap = math.dist(end, self.target)
            offset = math.dist(end, self.pos)
        fields = ("next_goal", "next_active_goal", "next_command", "next_physics", "next_group")
        return dict(**self.meta, status=status, seconds=seconds, distance=round(self.distance, 3),
                    remaining=round(self.remaining, 3), travel=round(self.travel, 3),
                    speed=round(self.travel / seconds, 3) if seconds else None,
                    progress_speed=round((self.distance - self.remaining) / seconds, 3) if seconds else None,
                    longest_stop_s=self.stall / 1000, collision_samples=self.blocked,
                    request_growth=max(0, self.requests - self.initial_requests), **stop,
                    peak_wait_rate=round(self.peak_wait_rate, 3) if self.peak_wait_rate is not None else None,
                    last_collision=self.last_collision, last_waypoints=self.route.get("stop_waypoints"),
                    last_waypoint_gap=round(gap, 3) if gap is not None else None,
                    last_waypoint_offset=round(offset, 3) if offset is not None else None,
                    short_endpoint=gap is not None and gap > ARRIVAL and offset <= ARRIVAL,
                    next_activity=self.next_activity, ai_attack_ms=self.ai_attack_ms, **dict(zip(fields, self.next_fields)))


def attack_rosters(path):
    """Immediate Lua attack selections recorded by --ai-trace alongside a path trace."""
    attacks = {}
    trace = path.with_suffix(".trace")
    if trace.exists():
        with trace.open(encoding="utf8", errors="replace") as f:
            for line in f:
                match = re.search(r"EE-AI (\d+) p(\d+) next path\.attack ([\d,]+) \|", line)
                if match:
                    ms, player, members = match.groups()
                    for uid in members.split(","):
                        attacks.setdefault((int(player), int(uid)), []).append(int(ms))
    return attacks


def raw_trips(path):
    attacks = attack_rosters(path)
    active = {}
    for ms, rows in frames(path):
        for uid in sorted(active.keys() - rows.keys()):
            _, trip = active.pop(uid)
            if trip is not None:
                yield trip.finish("removed")
        for uid, row in rows.items():
            state = row[2]
            target = None if state in ("ended", "removed") else (float(row[3]), float(row[4]))
            # Keep a completed or very short order suppressed until the target changes.
            previous, trip = active.get(uid, (None, None))
            if trip is not None:
                if state == "ended":
                    times = attacks.get((trip.meta["player"], uid), ())
                    trip.ai_attack_ms = next((t for t in reversed(times) if trip.last < t <= ms), None)
                if state != "removed":
                    trip.observe(ms, row)
                if trip.remaining <= ARRIVAL:
                    yield trip.finish("arrived")
                    active[uid] = previous, None
                elif target != previous:
                    yield trip.finish(state if target is None else "retargeted")
            if target is None:
                active.pop(uid, None)
                continue
            if target != previous:
                trip = Trip(ms, uid, row)
                trip.meta["attack_roster_seen"] = bool(attacks)
                active[uid] = target, trip if trip.distance >= MIN_TRIP else None
            trip = active[uid][1]
            if trip is not None:
                trip.blocked += int(row[9] != "0")
                trip.requests = max(trip.requests, int(row[10]))
    for _, trip in active.values():
        if trip is not None:
            yield trip.finish("open")


def mark_churn(rows):
    """Trips in one match, in observation order for each unit."""
    previous_attack = {}
    for row in rows:
        key = row["unit"], row["player"], row["domain"]
        previous = previous_attack.pop(key, None)
        gap = None
        if row["status"] == "ended" and row["next_activity"] == "Attack":
            if previous is not None:
                gap = row["start_ms"] - previous
            previous_attack[key] = row["start_ms"] + round(1000 * row["seconds"])
        yield dict(row, previous_attack_gap_ms=gap, repeat_attack=gap is not None and 0 <= gap <= 10000)


def trips(path):
    return mark_churn(raw_trips(path))


def metrics(rows):
    counts = Counter(r["status"] for r in rows)
    arrived = [r for r in rows if r["status"] == "arrived"]
    n = len(arrived) + counts["ended"]
    ended = Counter(r["next_activity"] for r in rows if r["status"] == "ended")
    idle = ended["Idle"]
    nav = len(arrived) + idle
    idle_rows = [r for r in rows if r["status"] == "ended" and r["next_activity"] == "Idle"]
    roster_matches = None
    if rows and all(r.get("attack_roster_seen") for r in (idle_rows or rows)):
        roster_matches = sum(r.get("ai_attack_ms") is not None for r in idle_rows)
    short = sum(r["status"] == "ended" and r["seconds"] <= 2 for r in rows)
    duration = sum(r["seconds"] for r in rows)
    net = sum(r["distance"] - r["remaining"] for r in rows)

    def median(key):
        return round(statistics.median(r[key] for r in arrived), 3) if arrived else None
    return dict(orders=len(rows), **{k: counts[k] for k in ("arrived", "ended", "retargeted", "removed", "open")},
                completion_pct=round(100 * len(arrived) / n, 2) if n else None,
                navigation_pct=round(100 * len(arrived) / nav, 2) if nav else None,
                idle_with_attack_order=roster_matches,
                idle=idle, idle_stopped_5s=sum(r["status"] == "ended" and r["next_activity"] == "Idle"
                                               and r["longest_stop_s"] >= 5 for r in rows),
                attack_switches=ended["Attack"],
                attack_pct=round(100 * ended["Attack"] / n, 2) if n else None,
                repeat_attacks=sum(r["repeat_attack"] for r in rows),
                observed_arrival_pct=round(100 * len(arrived) / len(rows), 2) if rows else None,
                median_tiles_s=median("speed"), median_progress_tiles_s=median("progress_speed"),
                all_progress_tiles_s=round(net / duration, 3) if duration else None,
                median_seconds=median("seconds"), ended_within_2s=short, stopped_5s=sum(r["longest_stop_s"] >= 5 for r in rows),
                wait_2x=sum((r["peak_wait_rate"] or 0) >= 2 for r in rows))


def table(path, rows):
    with path.open("w", newline="") as f:
        if rows:
            writer = csv.DictWriter(f, fieldnames=list(rows[0]))
            writer.writeheader()
            writer.writerows(rows)


def run_slot(args, out, slot, games):
    stage = sim.prepare(args.data, f"path-bench-{slot}")
    results = []
    for index, name, seed in games:
        stem = f"run-{index}"
        trace = out / (stem + ".csv")
        report = out / (stem + ".json")
        cfg = stage / "config.yaml"
        cfg.unlink(missing_ok=True)
        trace.unlink(missing_ok=True)
        trace.with_suffix(".trace").unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        opts = ["--seed", str(seed), "--ai", "2", "--map-type", name, "--game-seconds",
                str(args.seconds), "--engine", args.engine, "--report", str(report), "--quiet"]
        if args.ai_trace:
            opts.extend(["--ai-trace", "--trace", str(out / (stem + ".trace"))])
        for control in args.lobby:
            opts.extend(["--lobby", control])
        print(f"{name} seed {seed}", flush=True)
        with (out / (stem + ".log")).open("w") as log:
            subprocess.run(sim.command(args.exe.resolve(), stage, opts, cfg), check=True,
                           env=dict(os.environ, EE_PATH_TRACE=str(trace)), stdout=log, stderr=subprocess.STDOUT)
        data = json.loads(report.read_text())
        if data["exit_code"] or not trace.is_file():
            raise RuntimeError(f"missing path trace or failed game, see {stem}.log")
        actual = next(c["line"] for c in data["setup"]["lobby"] if c["control"] == 179)
        if actual != name or data["setup"]["seed"] != seed:
            raise RuntimeError(f"unexpected map or seed in {report}")
        results.append(dict(map=name, seed=seed, stem=stem, game_ms=data["game_ms"]))
    return results


def displaced_ships(previous, frame):
    """Screen new fleet orders, including the short legs suppressed by trips()."""
    ships = {}
    berths = {}
    for uid, row in frame.items():
        if len(row) < 9 or row[5] not in ("sea", "space") or row[8] == "0":
            continue
        group = tuple(row[5:9])  # domain, player, type, active group
        origin = math.floor(float(row[0])), math.floor(float(row[1]))
        target = math.floor(float(row[3])), math.floor(float(row[4]))
        ships[uid] = group, origin, target
        berths.setdefault((group, target), []).append(uid)
    for uid, (group, origin, target) in ships.items():
        if origin == target or (uid in previous and previous[uid][2] == frame[uid][2]):
            continue
        for peer in berths.get((group, origin), ()):
            other = ships[peer][1]
            longest = max(math.dist(origin, target), math.dist(other, origin))
            alternate = math.dist(other, target)
            if alternate < longest:
                prior = previous.get(peer, ())
                interrupted = len(prior) >= 9 and tuple(math.floor(float(x)) for x in prior[3:5]) == target
                yield dict(domain=group[0], player=group[1], kind=group[2], unit=uid, peer=peer,
                           x=origin[0], y=origin[1], target_x=target[0], target_y=target[1],
                           longest=round(longest, 3), alternate=round(alternate, 3), peer_on_route=int(interrupted))
                break


def write_report(out, runs, summary, terrain, suspects, endings, types):
    """Small offline review sheet. Use the CSV for all flagged cases."""
    tracks = {}
    displaced = []
    for run in runs:
        previous = {}
        for ms, frame in frames(out / (run["stem"] + ".csv")):
            for event in displaced_ships(previous, frame):
                displaced.append(dict(map=run["map"], seed=run["seed"], ms=ms, **event))
            previous = frame
            for uid, row in frame.items():
                key = run["map"], run["seed"], uid
                tracks.setdefault(key, []).append((ms, float(row[0]), float(row[1])))
    table(out / "berths.csv", displaced)
    html = ["""<!doctype html><meta charset="utf-8"><title>Movement by seed</title>
<style>
body{max-width:1080px;margin:3rem auto;padding:0 1rem;color:#15283a;background:#fbfaf7;font:16px system-ui}
table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}th,td{padding:7px;text-align:right;
border-bottom:1px solid #ccd6da}td:first-child,th:first-child{text-align:left}th{color:#436275}
.all{background:#def0ec;font-weight:bold}section{display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:1rem}
article{border:1px solid #ccd6da;background:white;padding:1rem}svg{width:100%;background:#f2f6f8}small{color:#436275}
</style><h1>Movement by seed</h1>
<p>Completion counts arrivals within 1.5 tiles divided by arrivals plus orders that ended short.
Wait &ge;2x counts orders whose collision timer advanced at least twice as fast as game time between samples.
Speed is median tiles per game second on arrivals. Progress is net approach per unit-second across all orders.</p>
<h2>Target terrain</h2>
<p>Allowed checks only the terrain mask. Other obstacles or disconnected water can still prevent arrival.
Retargeted, removed and unfinished orders are excluded from completion.</p>"""]
    for items, keys, labels in [
        (terrain, ("domain", "passable"), ("Domain", "Allowed")),
        (summary, ("map", "seed", "domain"), ("Map", "Seed", "Domain")),
    ]:
        if items is summary:
            html.append("<h2>All destinations</h2>")
        html.append("<table><tr>" + "".join(f"<th>{label}</th>" for label in labels))
        html.append("""<th>Orders</th><th>Arrived</th><th>Short</th><th>Retargeted</th>
<th>Complete %</th><th>Speed</th><th>Progress</th><th>Stops &ge;5s</th><th>Wait &ge;2x</th></tr>""")
        for row in items:
            html.append('<tr class="all">' if row.get("map") == "ALL" else "<tr>")
            for key in (*keys, "orders", "arrived", "ended", "retargeted", "completion_pct",
                        "median_tiles_s", "all_progress_tiles_s", "stopped_5s", "wait_2x"):
                value = row[key]
                if key == "passable":
                    value = {1: "Yes", 0: "No", -1: "Unknown"}[value]
                html.append("<td>" + (escape(str(value)) if value is not None else "&mdash;") + "</td>")
            html.append("</tr>")
        html.append("</table>")
    html.append("<h2>Movement and combat</h2><p>Navigation compares arrivals with arrivals plus idle endings. "
                "The idle total includes units given immediate AI attack orders between the final two samples. "
                "The adjacent column counts those units when attack rosters are available with --ai-trace. "
                "Attack % uses the same denominator as completion. "
                "A repeat is another move ending in attack that began within 10 seconds of the previous "
                "move ending in attack for that unit. These are candidates for review, not confirmed AI mistakes. "
                "See churn.csv for individual orders and by_type.csv for player and unit type totals.</p>")
    html.append("<table><tr><th>Map</th><th>Seed</th><th>Domain</th><th>Navigation %</th><th>Idle</th>"
                "<th>Idle with attack order</th><th>Idle after stop &ge;5s</th><th>Attack</th><th>Attack %</th><th>Repeats</th></tr>")
    for row in summary:
        html.append('<tr class="all">' if row["map"] == "ALL" else "<tr>")
        for key in ("map", "seed", "domain", "navigation_pct", "idle", "idle_with_attack_order", "idle_stopped_5s",
                    "attack_switches", "attack_pct", "repeat_attacks"):
            html.append("<td>" + (escape(str(row[key])) if row[key] is not None else "&mdash;") + "</td>")
        html.append("</tr>")
    html.append("</table>")
    repeats = sorted((r for r in types if r["repeat_attacks"]), key=lambda r: -r["repeat_attacks"])
    if repeats:
        html.append("<h3>Most repeated move-to-attack switches</h3><table><tr><th>Map</th><th>Seed</th>"
                    "<th>Domain</th><th>Player</th><th>Unit type</th><th>Orders</th>"
                    "<th>Attack</th><th>Repeats</th></tr>")
        for row in repeats[:12]:
            keys = ("map", "seed", "domain", "player", "kind", "orders", "attack_switches", "repeat_attacks")
            html.append("<tr>" + "".join(f"<td>{escape(str(row[k]))}</td>" for k in keys) + "</tr>")
        html.append("</table>")
    html.append("<h2>Orders that ended short</h2><p>First activity sampled after the location order ended. "
                "An idle unit may have completed a fallback path or received a stop command. "
                "Short endpoint counts units near the last remaining waypoint when that waypoint was "
                "outside the arrival radius. All these orders still count toward the original completion metric.</p>")
    html.append("<table><tr><th>Domain</th><th>Next activity</th><th>Orders</th>"
                "<th>Under 3 tiles left</th><th>Stops &ge;5s</th><th>Short endpoint</th></tr>")
    for r in endings:
        html.append("<tr>" + "".join(f"<td>{escape(str(v))}</td>" for v in r.values()) + "</tr>")
    html.append("</table>")
    on_route = sum(event["peer_on_route"] for event in displaced)
    html.append(f"<h2>Fleet assignments</h2><p>{len(displaced)} new orders moved a ship away from "
                "a teammate's assigned tile when swapping berths would shorten the longer straight-line trip. "
                f"In {on_route} cases the teammate already had the departing ship's new destination at the previous sample. "
                "See berths.csv for candidates. Sampled positions cannot establish passability or queue state.</p>")
    html.append("<h2>Flagged routes</h2><p>Up to 12 per domain, longest stops first. "
                "Blue marks the start, green the sampled track, and orange the target. A red ring marks the longest stop of at least five seconds. Each plot scales independently.</p>")
    for domain in DOMAINS:
        if not any(r["domain"] == domain for r in suspects):
            continue
        html.append(f"<h3>{domain.title()}</h3><section>")
        for r in [x for x in suspects if x["domain"] == domain][:12]:
            key = r["map"], r["seed"], r["unit"]
            start = r["start_ms"]
            points = [(x, y) for ms, x, y in tracks[key] if start <= ms <= start + round(1000 * r["seconds"])]
            tx, ty = r["target_x"], r["target_y"]
            xs, ys = zip(*points, (tx, ty))
            scale = min(270 / max(1, max(xs) - min(xs)), 142 / max(1, max(ys) - min(ys)))
            cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2

            def xy(x, y):
                return 150 + scale * (x - cx), 85 - scale * (y - cy)

            line = " ".join("%.2f,%.2f" % xy(x, y) for x, y in points)
            permission = {1: "allowed", 0: "blocked", -1: "unknown"}[r["passable"]]
            html.append(f"""<article><b>{escape(key[0])} &middot; Seed {key[1]} &middot; {r['status']}</b>
<br>Target terrain {permission}<br><small>Unit {key[2]} &middot; Type {r['kind']} &middot; Start {start / 1000:g}s</small>
<svg viewBox="0 0 300 170"><polyline points="{line}" fill="none" stroke="#008675" stroke-width="2"/>""")
            for point, color in [(points[0], "#2563eb"), ((tx, ty), "#ef7822")]:
                x, y = xy(*point)
                html.append(f'<circle cx="{x}" cy="{y}" r="4" fill="{color}"/>')
            details = ""
            if r["stop_start_ms"] is not None:
                x, y = xy(r["stop_x"], r["stop_y"])
                html.append(f'<circle cx="{x}" cy="{y}" r="7" fill="none" stroke="#bd2846" stroke-width="2"/>')
                details = f"<br><small>Stopped at {r['stop_start_ms'] / 1000:g}s"
                if r["stop_waypoints"]:
                    details += f" &middot; Next waypoint ({r['stop_waypoint_x']:.1f}, {r['stop_waypoint_y']:.1f})"
                elif r["stop_waypoints"] == 0:
                    details += " &middot; No waypoint"
                details += f"<br>{r['collision_samples']} collision samples &middot; {r['request_growth']} extra requests on trip</small>"
            html.append(f"</svg>Longest stop {r['longest_stop_s']}s &middot; {r['remaining']:.1f} tiles left{details}</article>")
        html.append("</section>")
    (out / "report.html").write_text("".join(html), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=sim.DEFAULT_EXE)
    parser.add_argument("--data", default="open")
    parser.add_argument("--seeds", nargs="+", type=int, default=[2, 3, 7])
    parser.add_argument("--maps", nargs="+", default=["Small Islands", "Continental"])
    parser.add_argument("--seconds", type=int, default=600)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--engine", default="classic")
    parser.add_argument("--ai-trace", action="store_true", help="save AI decisions and combat for militia analysis")
    parser.add_argument("--lobby", action="append", help="lobby control=value (repeatable, replaces WW2/Deathmatch defaults)")
    parser.add_argument("--standard", action="store_true", help="use standard game lobby defaults")
    parser.add_argument("--out", type=Path, default=sim.ROOT / "build/path-bench")
    parser.add_argument("--analyze", action="store_true", help="reuse the raw traces in --out")
    args = parser.parse_args()
    if args.lobby is None:
        args.lobby = [] if args.standard else ["183=#10", "181=#4"]
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if not args.analyze:
        if args.jobs < 1 or args.seconds < 1:
            parser.error("--jobs and --seconds must be positive")
        games = [(name, seed) for seed in args.seeds for name in args.maps]
        indexed = [(i, name, seed) for i, (name, seed) in enumerate(games)]
        (out / "runs.json").unlink(missing_ok=True)
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            slots = [pool.submit(run_slot, args, out, i, indexed[i::args.jobs])
                     for i in range(min(args.jobs, len(games)))]
            runs = [run for job in slots for run in job.result()]
        runs.sort(key=lambda r: int(r["stem"].split("-")[1]))
        (out / "runs.json").write_text(json.dumps(runs, indent=2))
    runs = json.loads((out / "runs.json").read_text())
    all_rows, summary, allowed_rows = [], [], []
    for run in runs:
        key = dict(map=run["map"], seed=run["seed"])
        rows = [dict(**key, **r) for r in trips(out / (run["stem"] + ".csv"))]
        all_rows.extend(rows)
        for domain in DOMAINS:
            subset = [r for r in rows if r["domain"] == domain]
            if domain == "space" and not subset:
                continue
            summary.append(dict(**key, domain=domain, **metrics(subset)))
            allowed_rows.append(dict(**key, domain=domain, **metrics([r for r in subset if r["passable"] == 1])))
    for domain in DOMAINS:
        total = metrics([r for r in all_rows if r["domain"] == domain])
        if domain == "space" and not total["orders"]:
            continue
        print(domain, total)
        summary.append(dict(map="ALL", seed="ALL", domain=domain, **total))
    terrain = []
    for domain in DOMAINS:
        for allowed in (1, 0, -1):
            subset = [r for r in all_rows if r["domain"] == domain and r["passable"] == allowed]
            if subset:
                terrain.append(dict(domain=domain, passable=allowed, **metrics(subset)))
    table(out / "terrain.csv", terrain)
    table(out / "allowed.csv", allowed_rows)
    table(out / "trips.csv", all_rows)
    table(out / "summary.csv", summary)
    table(out / "churn.csv", [r for r in all_rows if r["repeat_attack"]])
    by_type = {}
    keys = ("map", "seed", "domain", "player", "kind")
    for r in all_rows:
        by_type.setdefault(tuple(r[k] for k in keys), []).append(r)
    types = [dict(zip(keys, key), **metrics(rows)) for key, rows in sorted(by_type.items())]
    table(out / "by_type.csv", types)
    suspects = [r for r in all_rows if r["longest_stop_s"] >= 5 or
                (r["status"] == "ended" and (r["remaining"] >= 3 or r["next_activity"] == "Idle")) or
                (r["travel"] > 2 * r["distance"] and r["travel"] >= 10)]
    suspects.sort(key=lambda r: (-r["longest_stop_s"], -r["remaining"]))
    table(out / "screen.csv", suspects)
    groups = {}
    for r in all_rows:
        if r["status"] == "ended":
            groups.setdefault((r["domain"], r["next_activity"]), []).append(r)
    endings = [dict(domain=domain, next_activity=activity, orders=len(rows),
                    under_3_tiles=sum(r["remaining"] < 3 for r in rows),
                    stopped_5s=sum(r["longest_stop_s"] >= 5 for r in rows),
                    short_endpoint=sum(r["short_endpoint"] for r in rows))
               for (domain, activity), rows in sorted(groups.items())]
    table(out / "endings.csv", endings)
    write_report(out, runs, summary, terrain, suspects, endings, types)
    print(out / "report.html")


if __name__ == "__main__":
    main()
