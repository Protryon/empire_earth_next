"""Check actual home entries after the first changed Classic retreat and later raids."""
import argparse
from collections import Counter
from pathlib import Path
from statistics import median
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import copper_sorties as attacks

OBSERVER = {"home": "journey", "slip": "return"}
LIMIT = 300_000


def observations(lines, seat, end):
    """Keep the original IDs. The Lua host forwards upgrades beyond this observation period."""
    flights = {}
    for line in lines:
        if f" p{seat} next next.print classic_lua retreat.observe " not in line:
            continue
        _, time, _, rest = line.split(maxsplit=3)
        time = int(time)
        if time > end:
            continue
        d = panel.audit.LOG.kv(rest.partition(" | ")[0])
        group, sent, start, unit, radius = (int(d[k]) for k in ("group", "sent", "start", "unit", "radius"))
        result = d["result"]
        if not (0 < sent <= start <= time and radius > 0 and len(d["home"].split(",")) == 2):
            raise ValueError("invalid withdrawal time or destination")
        key = (start, group, sent)
        home = (d["home"], radius)
        old, roster = flights.setdefault(key, (home, {}))
        if home != old:
            raise ValueError("changed retreat destination")
        if time == start:
            if unit in roster or result not in ("already", "start", "missing"):
                raise ValueError("invalid initial member")
            roster[unit] = ("absent" if result == "missing" else result, 0)
        else:
            if unit not in roster or roster[unit][0] != "start":
                raise ValueError("member missing from initial party or already resolved")
            if result not in ("entered", "missing", "outside") or (time-start > LIMIT) != (result == "outside"):
                raise ValueError("invalid outcome or follow-up time")
            roster[unit] = result, time-start
    return flights


def describe(start, end, roster):
    """A release, a disappearance and a home entry are three distinct events."""
    kinds = Counter(outcome for outcome, _ in roster.values())
    times = [ms for outcome, ms in roster.values() if outcome == "entered"]
    if kinds["start"] and end - start > LIMIT + 30_000:
        raise ValueError("incomplete follow-up despite another 30 seconds on the clock")
    return dict(roster=len(roster), already=kinds["already"], absent=kinds["absent"],
                started=len(roster)-kinds["already"]-kinds["absent"],
                entered=len(times), by_minute=sum(t <= 60000 for t in times),
                median_ms=median(times) if times else None, missing=kinds["missing"],
                outside=kinds["outside"], unfinished=kinds["start"])


def first_party(trial, flights, parties):
    """A route refresh can differ later even when both initial waypoints match."""
    at = int(trial["order_ms"])
    current = [key for key in flights if key[0] == at]
    if not current:
        # A move can be absent on one side, exposing an unrelated next
        # command. Require a named mover on at least one side and an
        # active withdrawing roster containing that unit on both sides.
        movers = set()
        for cmd in (trial["original"], trial["changed"]):
            if cmd.startswith("move "):
                d = panel.audit.LOG.kv(cmd)
                if d.get("result") == "ok":
                    movers.add(int(d["first"]))
        for key, (_, roster) in flights.items():
            start, _, sent = key
            p = parties.get(key)
            mover = any(roster[unit][0] != "absent" and
                        not (roster[unit][0] == "missing" and start+roster[unit][1] <= at)
                        for unit in movers.intersection(roster))
            if p and start < at < sent+p["duration_ms"] and mover:
                current.append(key)
    if len(current) != 1:
        raise ValueError(f"expected one withdrawing roster at {at}")
    return current[0]


def analyze(bank, monitored, games):
    pairs = {}
    for r in games:
        if r["policy"] not in OBSERVER:
            continue
        key = tuple(int(r[k]) for k in ("seed", "seat", "offset"))
        group = pairs.setdefault(key, {})
        if r["policy"] in group:
            raise ValueError("duplicate game")
        group[r["policy"]] = r
    for (seed, seat, offset), pair in sorted(pairs.items()):
        if pair.keys() != OBSERVER.keys() or pair["home"]["sample_ms"] != pair["slip"]["sample_ms"]:
            raise ValueError("incomplete matched pair")
        trial = pair["slip"]
        stop = int(trial["sample_ms"])
        if not trial["order_ms"] or int(trial["order_ms"]) >= stop:
            continue
        at = int(trial["order_ms"])
        initial = None
        for policy, alias in OBSERVER.items():
            original = bank/f"rng{policy}{offset:02d}"/str(seed)
            observed = monitored/f"rng{alias}{offset:02d}"/str(seed)
            panel.audit.check_replay(SimpleNamespace(seat=seat, path=observed), original,
                                     observation="retreat.observe")
            flights = observations(panel.audit.LOG.path_lines(observed/"game.log"), seat, stop)
            parties = {}
            for p in attacks.parties(panel.audit.LOG.path_lines(original/"game.log"), seat, stop, False):
                if p["flee_ms"] != "":
                    k = (p["at_ms"] + p["flee_ms"], int(p["group"]), p["at_ms"])
                    parties[k] = p
            key = first_party(trial, flights, parties)
            home, roster = flights[key]
            snapshot = (key, home, {unit: kind if kind in ("absent", "already") else "start"
                                   for unit, (kind, _) in roster.items()})
            if initial is not None and initial != snapshot:
                raise ValueError(f"different starting soldiers or destinations at {original}")
            initial = snapshot
            if any(k not in flights for k in parties if k[0] >= key[0]):
                raise ValueError(f"missing observer for a recorded withdrawal in {original}")
            for k, ((target, radius), soldiers) in flights.items():
                start, group, sent = k
                if start < key[0]:
                    continue
                # A Stone party can receive a retreat after Copper without
                # a Copper roster. Its arrival evidence is still valid.
                p = parties.get(k)
                if p is None and sent >= int(trial["roll_ms"]):
                    raise ValueError(f"unmatched raid after Copper in {original}")
                yield dict(seed=seed, seat=seat, offset=offset, sample_ms=stop, policy=policy,
                           first=int(k == key), change_ms=at, group=group, sent_ms=sent, start_ms=start,
                           target=target, radius=radius, **describe(start, stop, soldiers),
                           released_alive=p["released_alive"] if p else None,
                           lost_value=p["after_lost_value"] if p else None,
                           lost_10s=p["lost_10s"] if p else None,
                           before_citizens=p["citizens"]-p["after_citizens"] if p else None,
                           before_metal=p["metal_at_work_or_recent"]-p["after_metal"] if p else None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("observed", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    games = panel.stats.read([args.folder/"games.csv"])
    report = list(analyze(args.bank, args.observed, games))
    panel.write(args.folder/"arrivals.csv", report)
