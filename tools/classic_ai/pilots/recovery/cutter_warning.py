"""Measure how much warning cutters had without moving them or changing a tick."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as cover

game_log = cover.stone_profile.local_duel.game_log


def signals(lines, seat, end):
    """The observer reports just the first eligible crew on each scan."""
    sightings = []
    killed = {}
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.death" and body.startswith(("unit=citizen ", "unit=female_citizen ")):
            r = cover.kv(body)
            if (not game_log.off_map_citizen(" " + body + " ") and int(r["x"]) >= 0
                    and int(r["y"]) >= 0 and r["killer"].startswith(f"{3 - seat}:")):
                uid = int(r["id"])
                if uid in killed:
                    raise ValueError(f"repeated death at {ms}")
                killed[uid] = ms
        elif verb == "next.print" and body.startswith("classic_lua cutters.watch "):
            r = cover.kv(body)
            ids = tuple(map(int, r["ids"].split(",")))
            ready, foes = int(r["ready"]), int(r["foes"])
            if (len(set(ids)) != len(ids) or len(ids) != int(r["n"]) or not 1 <= len(ids) <= 6
                    or foes < 8 or not 0 <= ready <= foes or "d2" not in r
                    or (sightings and ms <= sightings[-1][0])):
                raise ValueError(f"invalid observation at {ms}")
            sightings.append((ms, ready, foes, r["state"], ids))
    return sightings, killed


def evaluate(sightings, killed, end, minimum=0, force=8):
    """Use a full minute of follow-up and a separate cooldown per tested rule."""
    previous = {}
    deaths = set()
    early = warnings = attacking = moving = attack_dead = move_dead = 0
    for ms, ready, foes, state, ids in sightings:
        if ready < minimum or foes < force or ms + 60000 > end:
            continue
        for uid in ids:
            if killed.get(uid, ms) < ms:
                raise ValueError(f"observed a dead worker at {ms}")
            if ms < previous.get(uid, -60000) + 60000:
                continue
            warnings += 1
            previous[uid] = ms
            attacking += state == "attack"
            moving += state == "move"
            if uid in killed and killed[uid] <= ms + 60000 and uid not in deaths:
                deaths.add(uid)
                early += killed[uid] >= ms + 6000
                attack_dead += state == "attack"
                move_dead += state == "move"
    return dict(warnings=warnings, workers=len(previous), deaths=len(deaths), six_seconds=early,
                attacking=attacking, attacking_deaths=attack_dead, moving=moving, moving_deaths=move_dead)


def measure(root, seed, seat, observer, control):
    path = root / str(seed) / f"{seat}-{observer}"
    ticks = (path / "ticks").read_bytes()
    if not ticks or ticks != (path.with_name(f"{seat}-{control}") / "ticks").read_bytes():
        raise ValueError(f"{seed}/{seat} observer changed the game or ticks missing")
    samples = ticks.decode().splitlines()
    end = int(cover.kv(samples[-1])["ms"])
    scans, deaths = signals(game_log.path_lines(path / "game.log"), seat, end)
    for minimum, force in ((0, 8), (2, 8), (4, 8), (6, 8), (8, 8), (4, 18)):
        yield dict(seed=seed, seat=seat, ticks=len(samples), end_ms=end, scans=len(scans),
                   ready=minimum, foes=force, **evaluate(scans, deaths, end, minimum, force))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("pairs", nargs="+", help="seed/seat")
    parser.add_argument("--observer", default="landwatch")
    parser.add_argument("--control", default="mintfull")
    args = parser.parse_args()
    pairs = [tuple(map(int, pair.split("/"))) for pair in args.pairs]
    if len(pairs) != len(set(pairs)) or any(seat not in (1, 2) for _, seat in pairs):
        parser.error("expected distinct seed/seat pairs from duels")
    rows = [row for seed, seat in pairs
            for row in measure(args.runs, seed, seat, args.observer, args.control)]
    with args.output.open("x", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
