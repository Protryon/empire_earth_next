"""Trace land attack plans through release, first issued roster, and the first return home."""
import argparse
import bisect
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_payments as pay

stops = pay.stops
march = pay.guns.march


def plans(decisions, teams, samples, end):
    """The three minute release clears missing units. An issued roster confirms departure."""
    rows = {}
    for at, body, d in decisions:
        if at >= end:
            continue
        event = body.split()[0]
        if event == "army.attack" and body.endswith(" none"):
            continue
        group = int(d["id"])
        if event == "army.attack":
            if d["mission"] != "2" or body.endswith((" navy", " sub", " spaceship", " space", " air")):
                continue
            if group in rows or int(d["size"]) != int(d["held"]) + int(d["slots"]):
                raise ValueError("invalid land attack request")
            i = bisect.bisect_right(samples, at, key=lambda v: v[0])
            sampled, epoch, army = samples[i-1] if i else (None, None, None)
            rows[group] = dict(group=group, plan_ms=at, end_ms=end, follow_11=int(at + 660000 <= end),
                               sample_ms=sampled, epoch=epoch, army=army, size=int(d["size"]),
                               held=int(d["held"]), slots=int(d["slots"]))
        elif group in rows:
            row = rows[group]
            if event == "army.release":
                row.update(release_ms=at, filled=int(d["filled"]), cancelled=int(d["cancelled"]))
            elif event == "army.recall":
                row.setdefault("recall_ms", at)
            elif event == "army.returned":
                row.setdefault("returned_ms", at)
    for (at, group), team in sorted(teams.items()):
        if at >= end or group not in rows:
            continue
        row = rows[group]
        if at < row["plan_ms"]:
            raise ValueError("issued roster precedes plan")
        if "sent" in row:
            continue
        names = list(team.values())
        row.update(march_ms=at, wait_ms=at-row["plan_ms"], sent=len(names),
                   guns=sum(n in march.GUNS for n in names),
                   melee=sum(n in pay.ROYAL for n in names),
                   line=sum(n in pay.LINE for n in names))
    return rows.values()


def measure(path, seat, end):
    lines = list(stops.game_log.path_lines(path))
    samples = [(int(m[1]), int(m[3]), int(stops.game_log.kv(line)["army"])) for line in lines
               if (m := pay.SAMPLE.match(line)) and int(m[2]) == seat]
    prefixes = ("army.attack ", "army.release ", "army.recall ", "army.returned ")
    return plans(march.decisions(lines, seat, prefixes=prefixes), pay.guns.batteries.teams(lines, seat),
                 samples, end)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("panels", type=Path, nargs="+")
    p.add_argument("--policies", nargs="+", help="select individual seats for a descriptive survey")
    args = p.parse_args()
    rows, seen = [], set()
    for panel in args.panels:
        with panel.open() as f:
            for row in stops.town.town_traffic.paired(list(csv.DictReader(f))):
                if args.policies and row["policy"] not in args.policies:
                    continue
                key = (row["seed"], row["seat"], row["policy"])
                if key in seen:
                    raise ValueError("repeated game")
                seen.add(key)
                path = args.root / key[0] / f"{key[1]}-{key[2]}" / "game.log"
                for plan in measure(path, int(key[1]), int(row["sample_ms"])):
                    rows.append(dict(seed=key[0], seat=key[1], policy=key[2], **plan))
    if not rows:
        p.error("no observed land attacks")
    with args.output.open("x", newline="") as f:
        w = csv.DictWriter(f, fieldnames=dict.fromkeys(k for row in rows for k in row), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
