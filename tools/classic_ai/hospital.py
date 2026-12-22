"""Score a hospital pilot against matching seats in verified Copper controls."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re

EVENT = re.compile(r"debugstring EE-AI (\d+) p([23]) (.*)")
INCOME = re.compile(r"cp income got=([\d/-]+) gatherers=([\d/]+)")
WORKERS = re.compile(r"cp stats .* citizens=(\d+) idle=(\d+) ")
SKIP = re.compile(r"tower\.skip kind=\S+ site=([01]) ")
RECALL = re.compile(r"tower\.recall gather=(\d+) build=(\d+) other=(\d+)")
SPEND = re.compile(r"(\w+)=(-?\d+(?:/-?\d+){4})")
LOSSES = re.compile(r"cp losses citizens=(\d+) buildings=(\d+) .* citizens_by_distance=(\d+)/(\d+)/(\d+) "
                    r"citizens_by_killer=(\d+)/(\d+)/(\d+)")
COVER = re.compile(r"hospital\.cover group=\d+ troops=(\d+)")
POST = re.compile(r"hospital\.post group=\d+ troops=(\d+)")
DEATH = re.compile(r"cp unit\.death unit=(?:arch|inf|cav)\d")
UNATTRIBUTED_WORKER = re.compile(r"next next\.death unit=(?:citizen|boat) .* killer=-1:")
DELETE = re.compile(r"next next\.cmd delete n=(\d+) .* result=ok\b")
RETIRE = re.compile(r"next next\.print classic_lua army\.kill (?:(naval|space) )?citizens=(\d+)\b")
TOWER = re.compile(r"next next\.death unit=(citizen|boat) .* killer=([23]):\w+:t .* doing=(\w+)")
HIT = re.compile(r"combat hit source=(\d+) .* hp=(\d+)")
SEND = re.compile(r"hospital\.send id=(\d+) .* d2=(\d+)")
HEALTH = re.compile(r" hp=(\d+) max=(\d+) ")
FINISH = re.compile(r"hospital\.finish id=(\d+) reason=(\w+) near=(\d+) ms=(\d+) gain=(-?\d+)")


def inspect(lines, seat, until_ms=None):
    counts = Counter()
    pending, recovered, last_hit = {}, set(), {}
    retire_at, workers, deleted = None, 0, 0
    for line in lines:
        event = EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        at, msg = int(event[1]), event[3]
        if until_ms is not None and at > until_ms:
            continue
        # Deletion runs synchronously. Deaths precede the accepted command and
        # Classic then logs the reason. A missing killer alone proves nothing.
        if at != retire_at:
            retire_at, workers, deleted = at, 0, 0
        if UNATTRIBUTED_WORKER.match(msg):
            workers += 1
        elif command := DELETE.match(msg):
            deleted = min(workers, int(command[1]))
            workers = 0
        elif reason := RETIRE.match(msg):
            kind = "fleet" if reason[1] else "surplus"
            counts["worker_deletions_" + kind] += min(deleted, int(reason[2]))
            deleted = 0
        elif stats := WORKERS.match(msg):
            counts["citizen_samples"] += int(stats[1])
            counts["idle_samples"] += int(stats[2])
        elif skip := SKIP.search(msg):
            counts["site_skips" if skip[1] == "1" else "crossing_skips"] += 1
        elif "tower.note x=" in msg:
            counts["tower_notices"] += 1
        elif recall := RECALL.search(msg):
            for key, count in zip(("recall_gather", "recall_build", "recall_other"), recall.groups()):
                counts[key] += int(count)
        elif income := INCOME.match(msg):
            counts["income"] += sum(map(int, income[1].split("/")))
            counts["gatherer_samples"] += sum(map(int, income[2].split("/")))
            counts["samples"] += 1
        elif msg.startswith("cp spend "):
            for kind, costs in SPEND.findall(msg.partition(" |")[0]):
                counts["spent_" + kind] += sum(map(int, costs.split("/")))
        elif losses := LOSSES.match(msg):
            for key, count in zip(("lost_citizens", "lost_buildings", "near_town", "mid_town", "far_town",
                                   "by_player", "by_gaia", "unknown"), losses.groups()):
                counts[key] += int(count)
        elif tower := TOWER.match(msg):
            if int(tower[2]) != seat:
                counts["tower_" + tower[1]] += 1
                if tower[1] == "citizen":
                    counts["tower_task_" + tower[3]] += 1
        elif "hospital.screen worker=" in msg:
            counts["screen_samples"] += 1
        elif "hospital.press group=" in msg:
            counts["press_decisions"] += 1
        elif post := POST.search(msg):
            counts["intercepts"] += 1
            counts["guards"] += int(post[1])
        elif cover := COVER.search(msg):
            counts["fallbacks"] += 1
            counts["escorts"] += int(cover[1])
        elif DEATH.match(msg):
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
            hp = HEALTH.search(msg)
            bands = []
            if hp and int(hp[2]) > 0:
                current, maximum = map(int, hp.groups())
                bands.append("hp_le20" if current * 5 <= maximum else "hp_gt20")
                if current * 5 > maximum * 2:
                    bands.append("hp_gt40")
            pending[unit] = (int(send[2]) <= 20**2, bands)
            recovered.discard(unit)
            counts["sent"] += 1
            if unit in last_hit and at - last_hit[unit] <= 30000:
                counts["recent_hit"] += 1
        elif finish := FINISH.search(msg):
            unit = int(finish[1])
            short, bands = pending.pop(unit)
            for band in bands:
                counts[band + "_completed"] += 1
                counts[band + "_" + finish[2]] += 1
            if short:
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
    parser.add_argument("--seeds", type=int, nargs="+", help="report just these paired seeds")
    parser.add_argument("--common-time", action="store_true",
                        help="compare trace events through each matched pair's earlier end, omit final snapshots")
    args = parser.parse_args()
    controls = {r["seed"]: r for r in json.loads((args.verified / "results.json").read_text())}
    games = json.loads((args.candidate / "results.json").read_text())
    if sorted((g["seed"], g["candidate"]) for g in games) != [(s, p) for s in sorted(controls) for p in (2, 3)]:
        raise ValueError("expected both seats for each verified seed")
    if args.seeds and set(args.seeds) - controls.keys():
        parser.error("unknown seed")
    totals = [Counter(), Counter()]
    for game in games:
        seed, seat = game["seed"], game["candidate"]
        if args.seeds and seed not in args.seeds:
            continue
        control = controls[seed]
        if (not control["verified_ticks"] or control["sha256"] != game["sha256"]
                or control["start_ms"] != game["start_ms"]):
            raise ValueError(f"unverified checkpoint for {seed}")
        until = min(control["end_ms"], game["end_ms"]) if args.common_time else None
        for i, (row, path) in enumerate(((control, args.verified / str(seed)),
                                         (game, args.candidate / f"{seed}-p{seat}"))):
            with (path / "trace").open(errors="replace") as lines:
                sample = inspect(lines, seat, until)
            if until is not None:
                sample["seconds"] = (until - row["start_ms"]) / 1000
                totals[i].update(sample)
                print(path.name, seat, dict(sample))
                continue
            player = row["players"][str(seat)]
            report = json.loads((path / "report.json").read_text())
            final = next(p for p in report["players"] if p["index"] == seat)
            sample["stock"] = sum(final["resources"].values())
            sample["assets"] = final["value"]
            if sample["stock"] + sample["assets"] != player["economy"]:
                raise ValueError(f"wrong report for {path}")
            if any(sample[k] != player[k] for k in ("lost_citizens", "lost_buildings")):
                raise ValueError(f"loss totals disagree in {path}")
            for key in ("citizens", "army", "strength", "economy"):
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
