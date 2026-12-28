"""Follow ranged siege weapons from the request through a column's first ten minutes."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_engines

march = raid_engines.march
log = raid_engines.raid_parties.game_log


def timing(lines, seat):
    requests, releases, parties = {}, {}, {}
    for at, body, d in march.decisions(lines, seat, prefixes=("army.",)):
        if body.startswith("army.raid sent="):
            if at in parties:
                raise ValueError("ambiguous party at departure")
            parties[at] = int(d["sent"])
            continue
        if body.startswith("army.release "):
            table = releases
        elif body.startswith("army.attack id=") or {"id", "kind", "mission", "target", "size", "held", "slots"} <= d.keys():
            # A group raised for defense can be reassigned a territory
            # attack. Keep its actual origin and original waiting time.
            table = requests
            d = dict(d, origin=body.split()[0].removeprefix("army."))
        else:
            continue
        if d["id"] in table:
            raise ValueError("duplicate army request or early release")
        table[d["id"]] = at, d
    return requests, releases, parties


def columns(lines, seat, end, prices, *, armed_only=True, window_ms=600000, structures=False):
    """Separate companions at departure from nearby parties that may have a different target."""
    teams, _, _ = raid_engines.rosters(lines, seat)
    requests, releases, parties = timing(lines, seat)
    for (at, group), team in teams.items():
        guns = sum(name in march.GUNS for name in team.values())
        if armed_only and (not guns or "-" in team.values()):
            continue
        if "-" in team.values():
            raise ValueError("missing class on a scheduled departure")
        if group not in requests:
            raise ValueError("missing army request")
        start, order = requests[group]
        release, _ = releases.get(group, (None, None))
        if not 0 <= start <= at <= end or (release is not None and not start <= release <= at):
            raise ValueError("invalid muster time")
        nearest = min(parties, key=lambda t: (abs(t-at), t), default=None)
        # The reported end is inclusive. The measurement window is half open.
        stop = min(end+1, at+window_ms)
        result = march.fight(lines, seat, team, at, stop, prices, follow=True, structures=structures)
        yield dict(seat=seat, at_ms=at, group=group, origin=order["origin"], mission=int(order["mission"]),
                   requested=int(order["size"]),
                   wait_ms=at-start, early_ms=release, members=len(team), guns=guns, others=len(team)-guns,
                   raid_delta_ms=None if nearest is None else nearest-at, party=parties.get(nearest),
                   observed_ms=stop-at, **result)


def survey(roots, games):
    seen, prices = set(), march.escort.exchange.prices()
    for row in games:
        seed, seat = int(row["seed"]), int(row["seat"])
        if seat not in (1, 2) or seed in seen or int(row["offset"]) != 0:
            raise ValueError("supply each unperturbed opening once")
        seen.add(seed)
        folder = roots[seat-1]/"rnghome00"/str(seed)
        run = json.loads((folder/"report.json").read_text())
        if run["exit_code"] or int(run["setup"]["seed"]) != seed:
            raise ValueError("wrong seed or failed duel")
        lines = list(log.path_lines(folder/"game.log"))
        for player in (1, 2):
            for record in columns(lines, player, int(run["game_ms"]), prices):
                yield dict(seed=seed, opening_seat=seat, **record)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pairs", type=Path)
    parser.add_argument("roots", type=Path, nargs=2)
    args = parser.parse_args()
    with args.pairs.open() as stream:
        records = list(survey(args.roots, csv.DictReader(stream)))
    if not records:
        parser.error("no identifiable batteries")
    writer = csv.DictWriter(sys.stdout, fieldnames=list(records[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
