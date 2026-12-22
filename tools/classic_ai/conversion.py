"""Audit leads and what Classic did with them. Offline only, both seats' data is privileged."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper
import operations

ACTIVITY = re.compile(r"debugstring EE-AI (\d+) p([23]) next next.print (?:classic_lua )?army\.(.*)")
WORKERS = re.compile(r"debugstring EE-AI (\d+) p([23]) next next.view .*? cit=(\d+) idle=\d+ boats=(\d+) ")
FIELDS = ("citizens", "army", "strength", "victory_units", "buildings", "towers", "epoch")


def players(sample):
    sides = {p["index"]: p for p in sample["players"] if not p["human"]}
    if sides.keys() != {2, 3}:
        raise ValueError("need two Classic seats")
    return sides


def economy(side):
    return side["value"] + sum(side["resources"].values())


def leading(sample):
    sides = players(sample)
    for seat, a in sides.items():
        b = sides[5 - seat]
        if (a["citizens"] > b["citizens"] and a["strength"] > 2 * b["strength"]
                and 2 * economy(a) > 3 * economy(b)):
            return seat
    return None


def window(samples, minute):
    """Ignore the burst of catch-up samples after a load. Require every real minute."""
    times = range((minute - 10) * 60000, minute * 60000 + 1, 60000)
    at = {}
    for s in samples:
        ms = s["game_ms"]
        t = ms // 60000 * 60000
        if t in times and ms - t < 1000:
            at.setdefault(t, s)
    if len(at) != len(times):
        raise ValueError(f"missing minute samples from {minute - 10} to {minute}")
    return [at[t] for t in times]


def worker_samples(stream, times):
    """The report combines fishing boats and citizens. Lua samples them separately every 30 s."""
    samples = {t: {} for t in times}
    for line in stream:
        if " next next.view " not in line:
            continue
        match = WORKERS.match(line)
        if match:
            ms, seat, land, boats = map(int, match.groups())
            for t in samples:
                if 0 <= t - ms <= 32000:
                    samples[t][seat] = dict(view_ms=ms, land_workers=land, fishing_boats=boats)
    return samples


def activity(stream, seat, start, end):
    result = dict(plans=0, raids=0, looks=0, ahead=0, pushes=0, no_targets=0, quick_stops=0,
                  bled=0, repeated_target=0)
    last = None
    for line in stream:
        if "army." not in line:
            continue
        event = ACTIVITY.match(line)
        if not event or int(event[2]) != seat or not start < int(event[1]) <= end:
            continue
        msg = event[3]
        if operations.PLAN.search(line):
            result["plans"] += 1
        elif msg.startswith("raid sent="):
            result["raids"] += 1
        elif msg.startswith("push look "):
            result["looks"] += 1
            result["ahead"] += " ahead" in msg
        elif msg.startswith("push sent="):
            result["pushes"] += 1
            place = re.search(r"enemy=(\d+) at=(-?\d+,-?\d+)", msg)
            if place:
                result["repeated_target"] += last == place.groups()
                last = place.groups()
        elif msg.startswith("push back why=bled "):
            result["bled"] += 1
        elif msg.startswith("push done ") and "why=nowhere" in msg:
            result["no_targets"] += 1
            duration = int(msg.split("ms=")[1].split()[0])
            result["quick_stops"] += duration <= 10000
    return result


def audit(folder, minute):
    report = json.loads((folder / "report.json").read_text())
    setup = report["setup"]
    if (report["exit_code"] or setup["engine"] != copper.ENGINES or setup["seed"] != int(folder.name)
            or setup["game_seconds"] <= minute * 60):
        raise ValueError(f"unexpected simulation in {folder}")
    winner = copper.duel.classic_review.decisive_winner(report)
    end = report["game_ms"]
    row = dict(seed=setup["seed"], minute=minute, end_ms=end, winner=winner, leader=None)
    if end < minute * 60000:
        return dict(row, result="ended")
    observations = window(report["samples"], minute)
    leaders = {leading(s) for s in observations}
    if len(leaders) != 1 or None in leaders:
        return dict(row, result="no_sustained_lead")
    seat = row["leader"] = leaders.pop()
    row["result"] = ("cap" if winner is None else "won" if winner == seat else "lost")
    start = observations[-1]["game_ms"]
    with (folder / "trace").open(errors="replace") as stream:
        workers = worker_samples(stream, [start, end])
    for name, sides, t in (("start", players(observations[-1]), start), ("end", players(report), end)):
        for prefix, player in (("own", seat), ("enemy", 5 - seat)):
            p = sides[player]
            for key, value in workers[t].get(player, {}).items():
                row[f"{prefix}_{name}_{key}"] = value
            row[f"{prefix}_{name}_economy"] = economy(p)
            for field in FIELDS:
                row[f"{prefix}_{name}_{field}"] = p[field]
    with (folder / "trace").open(errors="replace") as stream:
        row.update(activity(stream, seat, observations[-1]["game_ms"], end))
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("controls", type=Path, nargs="+", help="verified directories with a report and trace per seed")
    parser.add_argument("--minute", type=int, default=120)
    args = parser.parse_args()
    if args.minute < 10:
        parser.error("need a ten-minute observation window")
    rows = [audit(p, args.minute) for folder in args.controls for p in folder.iterdir() if p.name.isdigit()]
    if not rows or len({row["seed"] for row in rows}) != len(rows):
        parser.error("need distinct, completed control games")
    writer = csv.DictWriter(sys.stdout, fieldnames=list(dict.fromkeys(k for row in rows for k in row)))
    writer.writeheader()
    writer.writerows(sorted(rows, key=lambda r: r["seed"]))
    print(dict(Counter(row["result"] for row in rows)), file=sys.stderr)


if __name__ == "__main__":
    main()
