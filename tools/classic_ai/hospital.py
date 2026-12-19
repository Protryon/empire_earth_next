"""Score a hospital pilot against matching seats in verified Copper controls."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re

EVENT = re.compile(r"debugstring EE-AI (\d+) p([23]) (.*)")
DEATH = re.compile(r"cp unit\.death unit=(?:arch|inf|cav)\d")
HIT = re.compile(r"combat hit source=(\d+) .* hp=(\d+)")
SEND = re.compile(r"hospital\.send id=(\d+) .* d2=(\d+)")
FINISH = re.compile(r"hospital\.finish id=(\d+) reason=(\w+) near=(\d+) ms=(\d+) gain=(-?\d+)")


def inspect(lines, seat):
    counts = Counter()
    pending, recovered, last_hit = {}, set(), {}
    for line in lines:
        event = EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        at, msg = int(event[1]), event[3]
        if DEATH.match(msg):
            counts["land_deaths"] += 1
        elif hit := HIT.match(msg):
            unit, damage = map(int, hit.groups())
            counts["damage"] += damage
            if damage > 0:
                last_hit[unit] = at
                if unit in recovered:
                    recovered.remove(unit)
                    counts["hit_again"] += 1
        elif send := SEND.search(msg):
            unit = int(send[1])
            if unit in pending:
                raise ValueError(f"duplicate retreat for {unit}")
            pending[unit] = int(send[2]) <= 20**2
            recovered.discard(unit)
            counts["sent"] += 1
            if unit in last_hit and at - last_hit[unit] <= 30000:
                counts["recent_hit"] += 1
        elif finish := FINISH.search(msg):
            unit = int(finish[1])
            if pending.pop(unit):
                counts["short_completed"] += 1
                counts["short_healed"] += int(finish[2] == "healed")
            if finish[2] == "timeout" and int(finish[5]) > 0:
                counts["partial"] += 1
            if finish[2] == "dead" and int(finish[4]) <= 5000:
                counts["dead_in_5s"] += 1
            counts[finish[2]] += 1
            counts["near"] += int(finish[3])
            if finish[2] == "healed":
                recovered.add(unit)
                counts["healed_near"] += int(finish[3])
                counts["hp_gained"] += int(finish[5])
    counts["pending"] = len(pending)
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verified", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    controls = {r["seed"]: r for r in json.loads((args.verified / "results.json").read_text())}
    games = json.loads((args.candidate / "results.json").read_text())
    if sorted((g["seed"], g["candidate"]) for g in games) != [(s, p) for s in sorted(controls) for p in (2, 3)]:
        raise ValueError("expected both seats for each verified seed")
    totals = [Counter(), Counter()]
    for game in games:
        seed, seat = game["seed"], game["candidate"]
        control = controls[seed]
        if not control["verified_ticks"] or control["sha256"] != game["sha256"]:
            raise ValueError(f"unverified checkpoint for {seed}")
        for i, (row, path) in enumerate(((control, args.verified / str(seed)),
                                         (game, args.candidate / f"{seed}-p{seat}"))):
            with (path / "trace").open(errors="replace") as lines:
                sample = inspect(lines, seat)
            player = row["players"][str(seat)]
            for key in ("army", "strength", "economy", "lost_citizens", "lost_buildings"):
                sample[key] = player[key]
            sample["bronze"] = int(player["bronze_ms"] is not None)
            sample[player["result"]] += 1
            sample["seconds"] = (row["end_ms"] - row["start_ms"]) / 1000
            totals[i].update(sample)
            print(path.name, seat, dict(sample))
    for label, total in zip(("control", "candidate"), totals):
        print(label, json.dumps(total, sort_keys=True))


if __name__ == "__main__":
    main()
