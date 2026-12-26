"""Measure the cover a siege group actually took from town and track those members."""
import argparse
from bisect import bisect_right
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_batteries as batteries

march = batteries.march
audit = march.cf.audit


def deployments(lines, seat):
    """Keep calls, roster sizes and losses separate. An unfilled order is not an escort."""
    log = [s for s in lines if "classic_lua army." in s]
    calls, losses = {}, {}
    for when, msg, f in march.decisions(log, seat):
        if msg.startswith("army.attack id=") and f.get("mission") == "2" and not msg.endswith((" navy", " air")):
            group = int(f["id"])
            if group in calls:
                raise ValueError("duplicate territory attack")
            calls[group] = when, int(f["target"]), int(f["size"])
        elif msg.startswith("army.roster "):
            lost = int(f["lost"])
            if losses.setdefault((when, int(f["id"])), lost) != lost or lost < 0:
                raise ValueError("different losses in roster chunks")
    for (when, group), team in batteries.teams(log, seat).items():
        if group not in calls:
            continue
        call, target, wanted = calls[group]
        if call > when or target != 3-seat:
            raise ValueError("expected an earlier request against this opponent")
        guns = sum(name in march.GUNS for name in team.values())
        cover = len(team) - guns
        yield dict(group=group, requested_ms=call, requested=wanted, march_ms=when,
                   lost_before=losses[when, group], units=len(team), guns=guns, others=cover,
                   thin=int(guns > 0 and cover < max(5, 3*guns))), team


def rows(lines, seat, end, prices, horizons=(300, 900)):
    for group, team in deployments(lines, seat):
        if not group["guns"]:
            continue
        start = group["march_ms"]
        for seconds in horizons:
            if seconds <= 0:
                raise ValueError("expected a positive follow-up period")
            stop = start+1000*seconds
            if stop > end:
                continue
            # Follow soldiers after reassignment, including class changes.
            score = march.fight(lines, seat, team, start, stop, prices, follow=True, structures=True)
            yield dict(seat=seat, **group, seconds=seconds, **score,
                       party=" ".join(team.values()))


def era(history, seat, when):
    """Use recorded epoch transitions. This is a post-game split only."""
    times = history[str(seat)]
    if not times or times[0] > when or times != sorted(times):
        raise ValueError("invalid epoch times for this departure")
    return bisect_right(times, when)-1


def games(roots, seeds, seconds=12000):
    """Read the reference seat and its opponent once per map."""
    seen = {1: {}, 2: {}}
    prices = march.escort.exchange.prices()
    if len(set(seeds)) != len(seeds):
        raise ValueError("duplicate seed")
    for seed in seeds:
        seat = 1 + seed % 2
        game = audit.load(roots[seat-1], seed, "home", (), 0, seen[seat], keep_openings=True)
        if game.seat != seat or game.seconds != seconds:
            raise ValueError("unexpected control seat or duration")
        report = json.loads((game.path/"report.json").read_text())
        lines = list(audit.LOG.path_lines(game.path/"game.log"))
        for player in (1, 2):
            for row in rows(lines, player, int(report["game_ms"]), prices):
                own = era(report["epoch_ms"], player, row["march_ms"])
                enemy = era(report["epoch_ms"], 3-player, row["march_ms"])
                yield dict(seed=seed, epoch=own, enemy_epoch=enemy, **row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs=2, help="control directories for seats one and two")
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--seconds", type=int, default=12000)
    args = parser.parse_args()
    result = list(games(args.root, args.seeds, args.seconds))
    if not result:
        parser.error("no complete siege marches")
    out = csv.DictWriter(sys.stdout, list(result[0]), lineterminator="\n")
    out.writeheader()
    out.writerows(result)


if __name__ == "__main__":
    main()
