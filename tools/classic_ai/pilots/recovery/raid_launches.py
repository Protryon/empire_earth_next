"""Link passive launch decisions to Classic raid rosters on identical saved games."""
import argparse
from collections import defaultdict
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_parties
import game_log
import territory_rows
import worker_orders


def launches(lines, seat, end):
    offers = {}
    groups, fled = defaultdict(set), {}

    def observe():
        for line in lines:
            if "guard.launch " in line or "party.sent " in line or "group flee " in line:
                m = worker_orders.EVENT.match(line)
                if m and int(m[2]) == seat and int(m[1]) <= end and m[4] == "next.print":
                    ms, body = int(m[1]), m[5].removeprefix("classic_lua ")
                    d = game_log.kv(body)
                    if body.startswith("guard.launch "):
                        if ms in offers:
                            raise ValueError(f"duplicate decision at {ms}")
                        offers[ms] = d
                    elif body.startswith("party.sent "):
                        groups[ms].update(d["members"].split(","))
                    elif body.startswith("group flee "):
                        fled.setdefault(d["id"], (int(d["enemy"]), int(d["own"])))
            yield line

    old = None
    for party in raid_parties.measure(observe(), seat, end):
        ms = party["at_ms"]
        d = offers.pop(ms, None)
        if not d or int(d["n"]) != party["sent"] or party["members"] != len(groups[ms]):
            raise ValueError(f"raid disagrees with decision at {ms}")
        n, pool, hit, threat, army = (int(d[k]) for k in ("n", "pool", "hit", "threat", "army"))
        if (n != min(40, pool - 2) or pool < 16 or not 0 <= threat <= army
                or (threat and threat == army) or (hit and not 0 <= ms - hit < 60000)):
            raise ValueError(f"unexpected raid conditions at {ms}")
        reserve = max(2, (pool * threat + army - 1) // army) if threat else 2
        possible = min(n, pool - reserve)
        gap = overlap = enemy = own = None
        if old:
            gap = ms - old["at_ms"] - old["duration_ms"]
            overlap = len(groups[ms] & groups[old["at_ms"]])
            enemy, own = fled.get(str(old["group"]), (None, None))
        yield dict(**party, pool=pool, state=d["state"], hit_age_ms=ms - hit if hit else None,
                   threat=threat, army=army, with_reserve=possible if possible >= 7 else 0,
                   previous=old["why"] if old else "", gap_ms=gap, same_ids=overlap,
                   previous_enemy=enemy, previous_own=own)
        old = party
    if offers:
        raise ValueError("launch without a roster")


def verified_trial(path):
    config = json.loads((path / "config.json").read_text())
    seat = config["candidate_seat"]
    control = territory_rows.control_folder(config)
    trace = (path / "ticks").read_bytes()
    if not trace or not (control / "ticks").read_bytes().startswith(trace):
        raise ValueError(f"observer changed the simulation in {path}")
    with (path / "positions.csv").open(newline="") as stream:
        base, trial = csv.DictReader(stream)
    if any(base[k] != trial[k] for k in ("seed", "first_sample_ms", "last_sample_ms")):
        raise ValueError(f"wrong seat history in {path}")
    end = int(trial["last_sample_ms"])
    for raid in launches(game_log.path_lines(path / "game.log"), seat, end):
        yield dict(seed=trial["seed"], seat=seat, through_ms=end, **raid)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("watch", nargs="+", type=Path, help="passive raid trials from local_trial.py")
    args = parser.parse_args()
    rows = [row for path in args.watch for row in verified_trial(path)]
    if not rows or len({(row["seed"], row["seat"], row["at_ms"]) for row in rows}) != len(rows):
        parser.error("missing or duplicated raids")
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
