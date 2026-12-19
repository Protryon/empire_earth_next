"""Follow Classic land attack plans in the ordinary 30-second group samples."""
import argparse
import json
from pathlib import Path
import re
import statistics

PLAN = re.compile(r"army.attack id=(\d+) kind=\d+ mission=2 target=\d+ size=\d+ held=(\d+) slots=(\d+).* carriers=\d+ \|")
GROUP = re.compile(r"group id=(\d+) task=(\w+) state=(\w+) units=(\d+) str=\d+ x=(-?\d+) y=(-?\d+) tx=(-?\d+) ty=(-?\d+)")
RELEASE = re.compile(r"army.release id=(\d+) filled=(\d+) cancelled=(\d+)")


def inspect(lines, end_ms):
    plans = {}
    for line in lines:
        event = re.match(r"debugstring EE-AI (\d+) p([23]) next next.print (.*)", line)
        if not event:
            continue
        at, player, msg = int(event[1]), int(event[2]), event[3]
        start = PLAN.search(msg)
        if start:
            group, held, slots = map(int, start.groups())
            plans[player, group] = dict(player=player, group=group, created=at, held=held, slots=slots,
                                        mature=end_ms - at >= 660000, peak=held, attack_ms=None,
                                        fighting=False, near_goal=False, released=False)
            continue
        release = RELEASE.search(msg)
        if release:
            plan = plans.get((player, int(release[1])))
            if plan:
                plan.update(released=True, filled=int(release[2]), cancelled=int(release[3]))
            continue
        sample = GROUP.match(msg)
        if not sample:
            continue
        plan = plans.get((player, int(sample[1])))
        if plan is None:
            continue
        plan["peak"] = max(plan["peak"], int(sample[4]))
        if sample[2] != "attack" or int(sample[4]) == 0:
            continue
        if plan["attack_ms"] is None:
            plan["attack_ms"] = at - plan["created"]
            plan["first_force"] = int(sample[4])
        plan["fighting"] |= sample[3] == "fighting"
        x, y, tx, ty = map(int, sample.groups()[4:])
        plan["near_goal"] |= min(x, y, tx, ty) >= 0 and (x - tx)**2 + (y - ty)**2 <= 64
    return list(plans.values())


def summarize(rows):
    eligible = [r for r in rows if r["mature"]]
    assigned = [r for r in eligible if r["attack_ms"] is not None]
    return dict(plans=len(rows), releases=sum(r["released"] for r in rows),
                mature=len(eligible), assigned=len(assigned), fighting=sum(r["fighting"] for r in assigned),
                near_goal=sum(r["near_goal"] for r in assigned),
                median_wait_s=statistics.median(r["attack_ms"] for r in assigned)/1000 if assigned else None,
                median_force=statistics.median(r["first_force"] for r in assigned) if assigned else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="verified or experiment directory")
    folder = parser.parse_args().folder
    records = []
    for game in json.loads((folder / "results.json").read_text()):
        seat = game["candidate"]
        name = str(game["seed"]) + (f"-p{seat}" if seat else "")
        with (folder / name / "trace").open(errors="replace") as trace:
            for row in inspect(trace, game["end_ms"]):
                side = "control" if not seat else "candidate" if seat == row["player"] else "incumbent"
                records.append(dict(game=name, side=side, **row))
    (folder / "operations.json").write_text(json.dumps(records, indent=2) + "\n")
    for side in sorted({r["side"] for r in records}):
        print(side, summarize([r for r in records if r["side"] == side]))


if __name__ == "__main__":
    main()
