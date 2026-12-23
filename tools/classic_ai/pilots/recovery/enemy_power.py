"""Verify Classic town attack observers and summarize decisions about enemy strength."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
from army_prices import resources
import game_log
import metal_crews
import sim_oracle
import territory_rows


def sight(records):
    """Count strength and threshold changes separately. A test can repeat during one fight."""
    totals = {}
    for ms, report in records:
        kind = report["role"]
        if kind not in ("launch", "battle"):
            raise ValueError(f"unexpected decision at {ms}")
        own, old, revised, seen, diff = (int(report[k]) for k in ("own", "estimate", "observed", "seen", "diff"))
        towers = int(report.get("changed_towers", 0))
        if min(own, old, revised) < 0 or not 0 <= towers <= diff <= seen or not diff and old != revised:
            raise ValueError(f"inconsistent sighting at {ms}")
        if kind == "launch":
            # Twice the whole estimate is needed before reserving troops for home.
            thresholds = (lambda foe: own >= foe * 2,)
        else:
            # Second and later losing samples and the attrition check are conditional.
            thresholds = (lambda foe: foe * 2 > own * 3, lambda foe: foe * 2 >= own)
        primary = thresholds[0](old) != thresholds[0](revised)
        secondary = len(thresholds) > 1 and thresholds[1](old) != thresholds[1](revised)
        if kind not in totals:
            totals[kind] = Counter()
        changes = totals[kind]
        changes.update(dict(checks=1, visible=seen, differing_attack=diff,
                            changed_towers=towers, changed=int(old != revised),
                            high=int(old > revised), low=int(old < revised), old_sum=old, new_sum=revised,
                            threshold=int(primary), half=int(secondary)))
        if (primary or secondary) and "first_ms" not in changes:
            changes["first_ms"] = ms
    for kind, counts in totals.items():
        yield dict(role=kind, first_ms=counts.get("first_ms"), **{k: v for k, v in counts.items() if k != "first_ms"})


def weapons(records):
    """List individual differences before any rounding, town defenses or sighting floor."""
    seen = set()
    for ms, d in records:
        unit, hp, ours, theirs = (int(d[k]) for k in ("id", "hp", "ours", "theirs"))
        if min(hp, ours, theirs) < 0 or ours == theirs or (ms, unit) in seen:
            raise ValueError(f"inconsistent attack on unit {unit} at {ms}")
        seen.add((ms, unit))
        yield dict(ms=ms, **d, difference=hp * (ours - theirs))


def edge(records):
    """Count the force that could march right now, excluding any home reserve."""
    for ms, d in records:
        n, power, army, risk, base, cover, raid, hammers, engines, ranged = (
            int(d[k]) for k in ("n", "power", "army", "risk", "hp_atk", "cover", "raid", "samson", "engines", "ranged"))
        if (not 20 <= n <= 48 or not 0 <= ranged <= engines <= n or not 0 <= hammers <= n
                or min(power, army, cover, base) < 0 or risk < base or raid not in (0, 1)
                or (not cover and risk != base) or int(d["lead"]) < 2):
            raise ValueError(f"inconsistent tower check at {ms}")
        solo = not raid and not cover and power >= 2 * (army + risk)
        strong = not raid and cover <= 2 and power >= 3 * (army + risk)
        yield dict(ms=ms, **d, solo=int(solo), strong=int(strong))


def stock(records):
    for ms, d in records:
        units, nearby, busy, ranged, samson, shops, idle, waiting = (
            int(d[k]) for k in ("units", "nearby", "fighting", "ranged", "samson", "factories", "idle", "waiting"))
        if (min(units, nearby, busy, ranged, samson, shops, idle, waiting) < 0
                or max(nearby, busy, ranged) > units or idle > shops):
            raise ValueError(f"inconsistent inventory at {ms}")
        yield dict(ms=ms, **d)


def prices(records):
    """Check stock and reserve arithmetic without assuming a training order."""
    for ms, d in records:
        cost, stock, reserve = (resources(d[k]) for k in ("price", "stock", "reserve"))
        share, idle, shops = (int(d[k]) for k in ("share", "idle", "shops"))
        if not 0 <= share <= 1000 or not 0 <= idle <= shops or not any(cost):
            raise ValueError(f"inconsistent siege offer at {ms}")
        enough = all(money >= pay for money, pay in zip(stock, cost))
        safe = all(pay == 0 or money - pay >= need * share // 1000
                   for money, pay, need in zip(stock, cost, reserve))
        yield dict(ms=ms, **d, enough=int(enough), preserves=int(safe))


MODES = {"sight": ("push.sight", sight), "weapons": ("push.weapon", weapons), "prices": ("siege.price", prices),
         "edge": ("push.edge", edge), "stock": ("siege.stock", stock)}


def observe(folder, mode):
    config, seed, start, end = arrivals.source(folder)
    seat = config["candidate_seat"]
    original = territory_rows.control_folder(config)
    before = sim_oracle.tick_lines(original / "ticks")
    replay = sim_oracle.tick_lines(folder / "ticks")
    if (len(before) != config["checkpoint"]["ticks"] or not replay or replay != before[:len(replay)]
            or int(replay[-1][1]["ms"]) < end - 1000 or sim_oracle.tick_gap(folder / "ticks", replay)):
        raise ValueError(f"changed or incomplete observer on {seed}")
    name, reader = MODES[mode]
    events = metal_crews.events(game_log.path_lines(folder / "game.log"), seat, end)
    samples = ((ms, game_log.kv(line)) for ms, verb, line in events
               if ms >= start and verb == "next.print" and line.startswith(f"classic_lua {name} "))
    rows = list(reader(samples))
    if not rows:
        raise ValueError(f"no {mode} observation on {seed}")
    for row in rows:
        yield dict(seed=seed, seat=seat, start_ms=start, end_ms=end, matched_ticks=len(replay), **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=MODES)
    parser.add_argument("games", type=Path, nargs="+")
    args = parser.parse_args()
    if len({f.resolve() for f in args.games}) != len(args.games):
        parser.error("duplicate game")
    rows = [row for game in args.games for row in observe(game, args.mode)]
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
