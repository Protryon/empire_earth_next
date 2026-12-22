"""Audit redirected cutters and compare the first batch in matched Classic starts."""
import argparse
import csv
from itertools import zip_longest
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths
import arrivals
import economy_windows
import granary_pairs
import game_log
import redirected_crews
import worker_orders


def home_site(fields):
    """The alternative tree and the completed drop must both be near the current town."""
    tx, ty = map(int, fields["home"].split(","))
    return min(tx, ty) >= 0 and all(arrival_paths.distance(fields["home"], fields[k]) <= 144
                                     for k in ("site", "localpos"))


def redirects(lines, seat, cutoff, *, local=False, bypass=False, home=False):
    """The trace describes a choice. A matching receipt tells us if the order took effect."""
    pending = None
    marker = "classic_lua crew.bypass " if bypass else "classic_lua crew.near "
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > cutoff:
            continue
        ms, verb, body = int(event[1]), event[4], event[5].partition(" | ")[0]
        if local and verb == "next.print" and body.startswith(marker):
            fields = game_log.kv(body)
            x, y = map(int, fields["at"].split(","))
            tx, ty = map(int, fields["dest"].split(","))
            u, v = map(int, fields["localpos"].split(","))
            if pending or fields["tree"] == fields["to"] or (x-tx)**2 + (y-ty)**2 <= 144 or (x-u)**2 + (y-v)**2 > 100:
                raise ValueError(f"invalid local tree or missing receipt at {ms}")
            if home and not home_site(fields):
                raise ValueError(f"tree or drop outside town at {ms}")
            pending = ms, int(fields["worker"]), int(fields["tree"]), int(fields["to"])
        elif not local and verb == "next.print" and body.startswith("classic_lua arrival.split "):
            fields = game_log.kv(body)
            if pending or not int(fields["before"]) >= 6 > int(fields["after"]) >= 0:
                raise ValueError(f"invalid crew counts or missing receipt at {ms}")
            if fields["from"] == fields["to"]:
                raise ValueError(f"unchanged tree at {ms}")
            pending = ms, int(fields["id"]), int(fields["from"]), int(fields["to"])
        elif pending and verb == "next.cmd":
            f = game_log.kv(body)
            if not body.startswith("gather ") or f["n"] != "1" or (ms, int(f["first"]), int(f["a"])) != (
                    pending[0], pending[1], pending[2 if bypass else 3]):
                raise ValueError(f"wrong gather receipt at {ms}")
            yield (*pending, f["result"] == "ok")
            pending = None
    if pending:
        raise ValueError(f"missing gather receipt at {pending[0]}")


def until_next(orders, worker, start, target, end):
    """End the job at the next accepted command, inclusive of the last observation otherwise."""
    matches = [i for i, r in enumerate(orders)
               if r["ms"] == start and r["action"] == "gather" and r["a"] == target]
    if len(matches) != 1:
        raise ValueError(f"unmatched first order for {worker} at {start}")
    i = matches[0] + 1
    return min(end + 1, orders[i]["ms"]) if i < len(orders) else end + 1


def first_loads(lines, seat, start, targets, *, cutoff=None):
    """Follow the first cutters for five minutes, with and without changes of orders."""
    if not targets or (cutoff is not None and start + 300_000 > cutoff):
        return dict(returned=None, wood_before_reassignment=None, new_order_2m=None,
                    wood_in_two_minutes=None, wood_in_five_minutes=None)
    end = start + 300_000
    loads = []

    def scan():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event or int(event[2]) != seat or int(event[1]) > end:
                continue
            yield line
            if event[4] == "deposit" and int(event[1]) > start:
                f = game_log.kv(event[5])
                if f["res"] == "3" and int(f["unit"]) in targets and int(f["amount"]) > 0:
                    loads.append((int(event[1]), int(f["unit"]), int(f["amount"])))

    data = worker_orders.order_summary(scan(), seat, history_for=targets, include_interruptions=True)
    if any(r["unidentified"] for r in data["interruptions"].values()):
        raise ValueError("worker recall without a roster")
    until = {w: until_next(data["histories"][w]["orders"], w, start, target, end) for w, target in targets.items()}
    paid = [(worker, amount) for ms, worker, amount in loads if ms < until[worker]]
    return dict(returned=len({w for w, _ in paid}), wood_before_reassignment=sum(n for _, n in paid),
                new_order_2m=sum(t <= start + 120_000 for t in until.values()),
                wood_in_two_minutes=sum(n for t, _, n in loads if t <= start + 120_000),
                wood_in_five_minutes=sum(n for _, _, n in loads))


def first_crew(lines, seat, start, targets, cutoff):
    """Compare the same workers after reassignment and the rest of the town over that interval."""
    if not targets:
        return dict(follow_ms=None, first_minute_lost=None, group_lost=None, group_paid=None, group_deposit=None,
                    town_combat=None, home_combat=None, moving_combat=None, town_deposit=None, town_wood=None)
    stop = min(cutoff, start + 300_000)
    town = dict(town_combat=0, home_combat=0, moving_combat=0, town_deposit=0, town_wood=0)

    def window():
        for line in lines:
            if " next.death " not in line and " deposit " not in line:
                continue
            e = worker_orders.EVENT.match(line)
            if not e or int(e[2]) != seat or not start < int(e[1]) <= stop:
                continue
            yield line
            if e[4] == "deposit":
                fields = game_log.kv(e[5])
                amount = int(fields["amount"])
                town["town_deposit"] += amount
                if fields["res"] == "3":
                    town["town_wood"] += amount
            elif (e[4] == "next.death" and e[5].startswith("unit=citizen ") and not game_log.off_map_citizen(e[5])
                  and f" killer={3 - seat}:" in e[5]):
                town["town_combat"] += 1
                town["home_combat"] += game_log.death_location(e[5])["band"] == "land_combat_0_12"
                town["moving_combat"] += game_log.kv(e[5])["now"] == "move"

    crew = redirected_crews.follow(window(), seat, start, stop, targets)
    return dict(follow_ms=stop - start, **crew, **town)


def follow_cutters(lines, seat, cutoff, accepted, *, bypass, minutes=2):
    """Give each worker a complete window after its first qualifying order, once per game."""
    interval = minutes * 60_000
    start, deposits, losses = {}, [], {}
    for t, worker, old, new, _ in accepted:
        if t + interval <= cutoff:
            start.setdefault(worker, (t, old if bypass else new))

    def read():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event or int(event[1]) > cutoff:
                continue
            yield line
            if int(event[2]) != seat:
                continue
            t, verb, body = int(event[1]), event[4], event[5]
            if verb == "deposit":
                d = game_log.kv(body)
                worker = int(d["unit"])
                if worker in start and d["res"] == "3" and int(d["amount"]) > 0:
                    deposits.append((t, worker, int(d["amount"])))
            elif verb == "next.death" and body.startswith("unit=citizen "):
                worker = int(game_log.kv(body)["id"])
                if worker in start and not game_log.off_map_citizen(body):
                    losses[worker] = t

    audit = worker_orders.order_summary(read(), seat, history_for=start, include_interruptions=True)
    if any(r["unidentified"] for r in audit["interruptions"].values()):
        raise ValueError("worker recall without a roster")
    hits = deaths = changed = 0
    until = {}
    for worker, (t, target) in start.items():
        h = audit["histories"][worker]
        end = t + interval
        hits += any(t < x <= end for x in h["hits"])
        deaths += t < losses.get(worker, 0) <= end
        until[worker] = until_next(h["orders"], worker, t, target, end)
        changed += until[worker] <= end
    loads = [(w, a) for t, w, a in deposits if start[w][0] < t < until[w]]
    counts = dict(followed=len(start), returned=len({w for w, _ in loads}), wood=sum(a for _, a in loads),
                  reassigned=changed, hit=hits, lost=deaths)
    return {f"{key}_{minutes}m": value for key, value in counts.items()}


def local_trees(watch, change):
    """Follow identical IDs for the first decision, then count eligible workers on each side."""
    pair = list(arrivals.matched(watch, change, observer="control", label="sidelog"))
    case, _ = pair[1]
    seat, cutoff = case["seat"], case["end_ms"]
    choices = [list(redirects(game_log.path_lines(folder / "game.log"), seat, cutoff, local=True, bypass=i == 0))
               for i, (_, folder) in enumerate(pair)]
    accepted = [r for r in choices[1] if r[4]]
    start = accepted[0][0] if accepted else None
    if next((r for r in choices[0] if r[4]), None) != next(iter(accepted), None):
        raise ValueError("first eligible order differs between policies")
    batch = [r for r in accepted if r[0] == start]
    if len({r[1] for r in batch}) != len(batch):
        raise ValueError("repeated worker in the first batch")
    if start is not None and start + 300_000 > cutoff:
        raise ValueError("missing five minutes of follow-up for the first batch")
    for i, (info, folder) in enumerate(pair):
        log = folder / "game.log"
        targets = {r[1]: r[2 + i] for r in batch}
        loads = first_loads(game_log.path_lines(log), seat, start, targets)
        moves = choices[i]
        accepted = [r for r in moves if r[4]]
        cutters = {r[1] for r in accepted}
        outcomes_2m = follow_cutters(game_log.path_lines(log), seat, cutoff, accepted, bypass=i == 0)
        outcomes_5m = follow_cutters(game_log.path_lines(log), seat, cutoff, accepted, bypass=i == 0, minutes=5)
        recruits = [r for r in arrival_paths.paths(game_log.path_lines(log), seat, info["start_ms"], cutoff)
                    if r["worker"] in cutters and any(w == r["worker"] and r["born_ms"] <= t < r["stop_ms"]
                                                     for t, w, *_ in accepted)]
        outcomes = {key: sum(r["outcome"] == key for r in recruits) for key in ("delivered", "lost", "off_map", "pending")}
        yield dict(**info, first_redirect_ms=start, first_batch=len(batch), **loads, requests=len(moves),
                   accepted=len(accepted), cutters=len(cutters), before_first=len(recruits), **outcomes,
                   **outcomes_2m, **outcomes_5m)


def check_first_command(before, after, seat, redirect, tick):
    """Path and unit hashes may agree for several samples after a changed destination."""
    def commands(lines):
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if event and event[4] == "next.cmd":
                yield int(event[1]), int(event[2]), event[5].partition(" | ")[0]

    first = next(((a, b) for a, b in zip_longest(commands(before), commands(after)) if a != b), None)
    if not first and not redirect and not tick:
        return
    if not first or not all(first) or not redirect or not tick or int(tick) < redirect[0]:
        raise ValueError("first changed tree, command and tick disagree")
    ms, worker, old, new, _ = redirect
    for (t, p, body), target in zip(first, (old, new), strict=True):
        d = game_log.kv(body)
        if (t != ms or p != seat or not body.startswith("gather ") or d["result"] != "ok"
                or d["n"] != "1" or int(d["first"]) != worker or int(d["a"]) != target):
            raise ValueError(f"unexpected first command change at {t}")


def zone_checks(lines, seat, cutoff):
    """Independently project the center of each recent alert onto the ordinary walk."""
    zones = []
    for line in lines:
        if "militia.zone " not in line and "crew.near " not in line:
            continue
        e = worker_orders.EVENT.match(line)
        if not e or e[4] != "next.print" or int(e[2]) != seat or int(e[1]) > cutoff:
            continue
        t, body = int(e[1]), e[5].partition(" | ")[0]
        zones = [z for z in zones if 0 <= t-z[0] <= 30_000]
        fields = game_log.kv(body)
        x, y = map(int, fields["at"].split(","))
        if body.startswith("classic_lua militia.zone "):
            zones.append((t, x, y, int(fields["flee"])))
        elif body.startswith("classic_lua crew.near "):
            a, b = map(int, fields["dest"].split(","))
            dx, dy = a-x, b-y
            length2 = dx*dx + dy*dy
            matches = []
            for _, u, v, radius in zones:
                along = ((u-x)*dx + (v-y)*dy) / length2
                p = max(0, min(1, along))
                distance = hypot(x + p*dx - u, y + p*dy - v)
                matches.append((distance - radius, distance, radius))
            margin, distance, radius = min(matches, default=(float("inf"), None, None))
            yield dict(inside=margin <= 1e-9, distance=round(distance, 3) if radius else None, radius=radius)


def compare(control, candidate, prices, *, label="splitwood"):
    folders = control, candidate
    modules = ("econ.lua", "resource.lua") if label == "firstwood" else ("econ.lua",)
    rows = [r for r, _ in granary_pairs.compare(*folders, prices, label, modules)]
    old, new = rows
    seat = new["seat"]
    start, stop = int(old["first_sample_ms"]), int(old["last_sample_ms"])
    logs = [p / "game.log" for p in folders]
    local = label != "splitwood"
    moves = list(redirects(game_log.path_lines(logs[1]), seat, stop, local=local, home=label == "homewood"))
    accepted = [r for r in moves if r[4]]
    if next(redirects(game_log.path_lines(logs[0]), seat, stop, local=local), None):
        raise ValueError(f"unexpected redirect in {control}")
    ms = accepted[0][0] if accepted else None
    if local:
        check_first_command(game_log.path_lines(logs[0]), game_log.path_lines(logs[1]), seat,
                            accepted[0] if accepted else None, new["first_changed_tick_ms"])
        zones = list(zone_checks(game_log.path_lines(logs[1]), seat, stop))
        if len(zones) != len(moves) or (label in ("zonewood", "homewood") and not all(z["inside"] for z in zones)):
            raise ValueError(f"unexpected diversion outside the withdrawal zone in {candidate}")
    if label == "firstwood" and len({r[1] for r in accepted}) != len(accepted):
        raise ValueError(f"repeated initial order in {candidate}")
    if ms is None and new["first_changed_tick_ms"] is not None:
        raise ValueError(f"simulation changed without an accepted redirect in {candidate}")
    if moves and (not new["copper_ms"] or int(new["copper_ms"]) > moves[0][0]):
        raise ValueError(f"redirect before Copper in {candidate}")
    if not local and ms is not None and ms > stop - 300_000:
        raise ValueError(f"invalid starting age or incomplete follow-up for {candidate}")
    batch = [r for r in accepted if r[0] == ms]
    if len({r[1] for r in batch}) != len(batch):
        raise ValueError(f"duplicate first order in {candidate}")
    for i, (row, log) in enumerate(zip(rows, logs, strict=True)):
        result = {key: row[key] for key in ("seed", "seat", "policy", "first_changed_tick_ms")}
        result.update(first_redirect_ms=ms, first_batch=len(batch), requests=len(moves) if i else 0,
                      accepted=len(accepted) if i else 0, cutters=len({r[1] for r in accepted}) if i else 0)
        targets = {r[1]: r[2 + i] for r in batch}
        result.update(first_loads(game_log.path_lines(log), seat, ms, targets, cutoff=stop))
        # Use the same start and cutoff as the paired scores, including early losses.
        _, _, sides, _ = economy_windows.local_duel.read(log)
        samples = sides[seat]
        a, b = (next(k for k, s in samples.items() if s["ms"] == t) for t in (start, stop))
        if (samples[a]["ms"], samples[b]["ms"]) != (int(row["first_sample_ms"]), int(row["last_sample_ms"])):
            raise ValueError("different observation periods")
        minutes = economy_windows.activity(samples, a, b, "gather_wood")
        used = row["wood"] + samples[a]["stock_wood"] - samples[b]["stock_wood"]
        result.update(cutoff_ms=stop, cutter_minutes=minutes, delivered_wood=row["deposited_wood"],
                      net_wood_use=used, stock_wood=samples[b]["stock_wood"])
        if local:
            result.update(first_crew(game_log.path_lines(log), seat, ms, targets, stop))
            result.update(arrival_paths.before_delivery(game_log.path_lines(log), row))
            first = zones[0] if zones else {}
            result.update(first_distance=first.get("distance"), first_radius=first.get("radius"),
                          outside=sum(not z["inside"] for z in zones) if i else 0)
        yield result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", required=True, type=Path, action="append", nargs=2, metavar=("OLD", "NEW"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--local", action="store_true", help="compare sidemark and sidelog in verified replays")
    parser.set_defaults(label="splitwood")
    mode.add_argument("--nearby", action="store_const", dest="label", const="sidewood",
                      help="compare sidewood in games from Prehistoric")
    mode.add_argument("--initial", action="store_const", dest="label", const="firstwood",
                      help="compare firstwood in games from Prehistoric")
    mode.add_argument("--zone", action="store_const", dest="label", const="zonewood",
                      help="compare zonewood in games from Prehistoric")
    mode.add_argument("--home", action="store_const", dest="label", const="homewood",
                      help="compare homewood in games from Prehistoric")
    args = parser.parse_args()
    if args.local:
        rows = [row for old, new in args.pair for row in local_trees(old, new)]
    else:
        prices = granary_pairs.bank.exchange.prices()
        rows = [row for old, new in args.pair for row in compare(old, new, prices, label=args.label)]
    if len({(row["seed"], row["seat"], row["policy"]) for row in rows}) != len(rows):
        parser.error("duplicate comparison")
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
