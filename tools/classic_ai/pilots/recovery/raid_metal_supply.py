"""Follow land raiders to contested metal and verify which side delivered afterward."""
import argparse
from collections import defaultdict
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march
import copper_miner_return as mines
import raid_engines

SPAN = 300_000


def near_patch(x, y, sites, radius):
    """Attribute each hit to at most one mine, even if two are close."""
    choices = (((x-px)**2 + (y-py)**2, patch) for patch, (_, px, py) in sites.items())
    return min((item for item in choices if item[0] <= radius**2), default=None)


def contacts(lines, seat, sites, end):
    """Follow the raid roster through upgrades. Only count hits during the sortie."""
    teams = defaultdict(dict)
    for time, _, roster in march.decisions(lines, seat, prefixes=("party.sent ",)):
        if time <= end:
            for uid in roster["members"].split(","):
                teams[time, roster["id"]][uid] = ""
    events = []
    for line in lines:
        if " combat hit " not in line or not (e := mines.raid_parties.worker_orders.EVENT.match(line)):
            continue
        if int(e[2]) != seat or int(e[1]) > end:
            continue
        h = mines.LOG.kv(e[5])
        if int(h["owner"]) != 3-seat:
            continue
        point = near_patch(int(h["x"]), int(h["y"]), sites, 6)
        if point:
            events.append((int(e[1]), h["source"], point[1], h["victim"]))
    for trip in mines.raid_parties.measure(lines, seat, end):
        at = trip["at_ms"]
        team = teams.pop((at, trip["group"]))
        if len(team) != trip["members"]:
            raise ValueError("missing raiders")
        _, ids = march.members_after_upgrades(lines, seat, trip["group"], at, team)
        visits = defaultdict(list)
        for ms, source, patch, victim in events:
            if at <= ms <= at+trip["duration_ms"] and source in ids:
                visits[patch].append((ms, victim))
        yield trip, visits
    if teams:
        raise ValueError("unmatched raid")


def amount(loads, patch, start, stop, *, new=False):
    return sum(p.amount for p in loads if p.patch == patch and start <= p.time < stop
               and (not new or p.ordered is not None and p.ordered >= start))


def outcome(reports, commands, ours, theirs, at, patch, end):
    """Separate denial, new assignments that paid and established production."""
    stop = min(end+1, at+2*SPAN)
    before = max(0, at-SPAN)
    samples = reports.get(patch, [])
    intact = [r for r in samples if 0 <= at-r["ms"] <= 60_000]
    later = [r for r in samples if at < r["ms"] < stop]
    free = [r["ms"] for r in later if r["status"] == "open"]
    orders = [(ms, worker) for worker, stream in commands.items() for ms, dest in stream
              if dest == patch and at <= ms < stop]
    ordered = set(orders)
    delivered = defaultdict(list)
    for item in ours:
        if (item.patch == patch and item.ordered is not None
                and at <= item.ordered <= item.time < stop):
            if (item.ordered, item.worker) not in ordered:
                raise ValueError("delivery without a matching order")
            delivered[item.worker].append(item.time)
    return dict(before_ms=at-before, after_ms=stop-at,
                status=intact[-1]["status"] if intact else "",
                workers=intact[-1]["workers"] if intact else None,
                reports=len(later), open_reports=len(free),
                first_open_ms=min(free)-at if free else None,
                first_order_ms=min(orders)[0]-at if orders else None,
                ordered=len({w for _, w in orders}), arrived=len(delivered),
                twice=sum(len(ts) >= 2 for ts in delivered.values()),
                first_delivery_ms=min(map(min, delivered.values()))-at if delivered else None,
                before_own=amount(ours, patch, before, at),
                before_foe=amount(theirs, patch, before, at),
                own_5=amount(ours, patch, at, min(stop, at+SPAN)),
                foe_5=amount(theirs, patch, at, min(stop, at+SPAN)),
                own_10=amount(ours, patch, min(stop, at+SPAN), stop),
                foe_10=amount(theirs, patch, min(stop, at+SPAN), stop),
                new_own=amount(ours, patch, at, stop, new=True))


def analyze(lines, seat, sites, end):
    reports, commands, ours = mines.ledger(lines, seat, end, sites)
    _, _, theirs = mines.ledger(lines, 3-seat, end, sites)
    visits, parties = [], []
    seen = {}
    for trip, events in contacts(lines, seat, sites, end):
        if trip["phase"] < 3:
            continue
        keys = ("at_ms", "group", "phase", "members", "hits", "citizens", "killed_value", "lost_value")
        parties.append({k: trip[k] for k in keys} | dict(patches=len(events)))
        for patch, hits in events.items():
            ms = hits[0][0]
            kind, x, y = sites[patch]
            joined = patch in seen and ms < seen[patch] + 2*SPAN
            if not joined:
                seen[patch] = ms
            visits.append(dict(at_ms=trip["at_ms"], group=trip["group"], patch=patch, kind=kind, x=x, y=y,
                               contact_ms=ms, hits=len(hits), victims=len({uid for _, uid in hits}),
                               overlapping=int(joined), **outcome(reports, commands, ours, theirs, ms, patch, end)))
    return parties, visits


def run(roots, scores, policy, observer=None):
    found, trips, events = set(), [], []
    for row in scores:
        if row["policy"] != policy:
            continue
        seed, seat = int(row["seed"]), int(row["seat"])
        if (seed, seat) in found or seat not in (1, 2) or int(row["offset"]) != 0:
            raise ValueError("expected unique unperturbed games")
        found.add((seed, seat))
        root = roots[seat-1]
        sites = mines.map_sites(root, [row])[row["seed"]]
        folder = mines.folder(root, row)
        report = json.loads((folder/"report.json").read_text())
        if report["exit_code"] or int(report["setup"]["seed"]) != seed:
            raise ValueError("expected a successful run of the requested seed")
        # Follow the raid to the end of its own game. A different policy
        # on this seed may end earlier and shorten a paired scorecard.
        lines = list(mines.LOG.path_lines(folder/"game.log"))
        end = int(report["game_ms"])
        parties, visits = analyze(lines, seat, sites, end)
        if observer:
            replay = mines.folder(root, row | {"policy": observer})
            extra = raid_engines.observe(folder, replay, seat, end)
            for trip in parties:
                trip.update(extra.pop((trip["at_ms"], trip["group"])))
            if extra:
                raise ValueError("unmatched siege observation")
        for data, result in ((parties, trips), (visits, events)):
            for item in data:
                result.append(dict(seed=seed, seat=seat, policy=policy, **item))
    if not found:
        raise ValueError("no selected games")
    return trips, events


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("roots", type=Path, nargs=2)
    cli.add_argument("scores", type=Path, nargs="+")
    cli.add_argument("--policy", default="safePlots")
    cli.add_argument("--observer", help="optional duplicate game with siege counts at departure and retreat")
    cli.add_argument("--trips", type=Path, required=True)
    cli.add_argument("--visits", type=Path, required=True)
    args = cli.parse_args()
    records = []
    for path in args.scores:
        with path.open() as f:
            records.extend(csv.DictReader(f))
    trips, visits = run(args.roots, records, args.policy, args.observer)
    mines.panel.write(args.trips, trips)
    mines.panel.write(args.visits, visits)
    print(len(trips), "raids", len(visits), "mine contacts")
