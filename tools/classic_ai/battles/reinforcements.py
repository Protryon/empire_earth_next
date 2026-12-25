"""Score matched direct counterattacks. Treat accepted orders and observed hits separately."""
import argparse
import csv
from dataclasses import replace
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scenarios as s
import score
import counter_orders


PANELS = {"trickle": 180, "bronze": 180, "mixed": 195, "town": 210, "stable": 240, "short": 225}


def schedule(panel):
    """Rebuild the small discovery panels and the complete two-seat checks."""
    if panel in ("bronze", "town", "stable"):
        suite, seed = {"bronze": ("reinforcements", 1843), "town": ("town-relief", 1867),
                       "stable": ("stable", 1879)}[panel]
        return [replace(b, seat=seat, response=policy) for b in s.cases(suite, seed)
                for policy in ("hunt", "trial") for seat in (1, 2)]
    if panel == "trickle":
        games = [b for b in s.cases("reinforcements", 1843) if b.arrivals]
    elif panel == "mixed":
        # Pilot order alternated early and late batches on different seats.
        source = list(s.cases("mixed-relief", 1867))
        games = [source[i+j+k] for i in range(0, 36, 12) for j in range(6) for k in (0, 6)]
    elif panel == "short":
        games = [b for b in s.cases("mixed-relief", 1867) if len(b.attack) < 30]
        games += [b for b in s.cases("stable", 1879) if b.arrivals and len(b.attack) < 30]
    else:
        raise ValueError("unknown counterattack panel")
    return [replace(b, seat=1+i%2, response=policy) for i,b in enumerate(games) for policy in ("hunt", "trial")]


def contact(lines, defense, end):
    """A wait covers its next 3 s decision interval. Never extend one across lost contact."""
    actions = counter_orders.counters(lines, defense)
    timings = counter_orders.timings(actions)
    troops, buildings, guns = set(), set(), set()
    arrivals, hits, falls = [], [], []
    for raw in lines:
        m = counter_orders.worker_orders.EVENT.match(raw.removeprefix("debugstring "))
        if not m:
            continue
        t, seat = int(m[1]), int(m[2])
        body = m[5].partition(" |")[0]
        if m[4] == "next.print" and body.startswith("battle.unit "):
            data = score.fields(body)
            uid = int(data["id"])
            if seat == defense:
                (buildings if data["type"] in s.BUILDINGS else troops).add(uid)
                if "due" in data:
                    arrivals.append(t)
            elif data["type"] in s.GUNS:
                guns.add(uid)
        elif t <= end and m[4] == "hit" and seat == defense:
            data = score.fields(body)
            if int(data["source"]) in troops and int(data["victim"]) in guns:
                hits.append((t, int(data["source"])))
        elif t <= end and m[4] in ("unit.death", "building.lost") and seat == defense:
            uid = int(score.fields(body)["id"])
            if uid in troops or uid in buildings:
                falls.append((t, uid))
    for records in actions.values():
        score.require(all(r["target"] in guns for r in records), "response outside attacking battery")
    waiting = [w["ms"] for w in actions["wait"]]
    during = [uid for t, uid in falls if any(0 < t-stamp <= 3000 for stamp in waiting)]
    first = min((t for t, uid in hits), default=None)
    return timings | dict(arrived=len(arrivals), first_backup_ms=min(arrivals, default=None),
                          mobile_contact_ms=first, mobile_hitters=len({uid for t, uid in hits}),
                          early_hitters=len({uid for t, uid in hits if t < first+10000}),
                          waiting_guards=sum(i in troops for i in during),
                          waiting_buildings=sum(i in buildings for i in during))


def paired(root):
    games = [s.Battle.read(case) for case in json.loads((root / "cases.json").read_text())]
    rows = score.score(root, quiet=True)
    teams = {}
    for i, (battle, row) in enumerate(zip(games, rows, strict=True)):
        key = replace(battle, response="hunt").encounter()
        team = teams.setdefault(key, {})
        if battle.response not in ("hunt", "trial") or battle.response in team:
            raise ValueError("expected exactly one control and one counterattack on each field")
        lines = (root/f"{i:05}"/"trace").read_text().splitlines()
        extra = contact(lines, 3-battle.seat, row["engagement_ms"])
        score.require(extra["responses"] == row["counter_orders"], "miscounted responses")
        team[battle.response] = row | extra
    for team in teams.values():
        score.require(set(team) == {"hunt", "trial"}, "incomplete response comparison")
        a, b = team["hunt"], team["trial"]
        score.require(a["initial"] == b["initial"], "changed starting position")
        yield a, b


def charges(root, name):
    """Call after paired() verified the encounters. Include trials that never assembled."""
    results = []
    with (root/"engagements.csv").open() as f:
        for row in csv.DictReader(f):
            if row["response"] != "trial":
                continue
            log = (root/f"{int(row['index']):05}"/"trace").read_text().splitlines()
            defense = 3 - int(row["seat"])
            actions = counter_orders.counters(log, defense)
            record = counter_orders.first_charge(log, defense, actions, int(row["engagement_ms"])+1)
            fields = ("index", "seed", "label", "epoch", "seat", "men", "guns", "guards")
            info = dict(test=name, **{k:row[k] for k in fields})
            results.append(info | (record or {}))
    return results


TOTALS = ("responses accepted single waits solo_checks releases no_receipt release_single release_pair "
          "release_trio release_four riders_hit mobile_hitters early_hitters guns_lost lost guards_lost "
          "towers_down rear_kill military_net total_net waiting_guards waiting_buildings").split()


def summarize(pairs, label, name):
    gain = [a["total_net"]-b["total_net"] for a, b in pairs]
    for i in (0, 1):
        rows = [p[i] for p in pairs]
        first = [r["mobile_contact_ms"] for r in rows if r["mobile_contact_ms"] is not None]
        yield dict(test=name, group=label, policy=("hunt", "trial")[i], fights=len(rows),
                   waited=sum(r["waits"] > 0 for r in rows), contact=len(first),
                   median_hit_ms=median(first) if first else None,
                   **{k: sum(r[k] for r in rows) for k in TOTALS},
                   defense_gain=sum(gain)*i, median_gain=median(gain)*i,
                   better=sum(n > 0 for n in gain)*i, worse=sum(n < 0 for n in gain)*i)


def report(root, groups, name):
    pairs = list(paired(root))
    yield from summarize(pairs, "all", name)
    for key in groups:
        for value in sorted({a[key] for a, b in pairs}):
            yield from summarize([(a,b) for a,b in pairs if a[key] == value], f"{key}={value}", name)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="command", required=True)
    prepare = sub.add_parser("prepare")
    prepare.add_argument("panel", choices=PANELS)
    prepare.add_argument("output", type=Path)
    results = sub.add_parser("report")
    results.add_argument("root", type=Path)
    results.add_argument("output", type=Path)
    results.add_argument("--name", required=True)
    results.add_argument("--panel", choices=PANELS)
    results.add_argument("--charges", type=Path, help="audit the first named rider group per trial")
    results.add_argument("--by", nargs="+", default=[],
                         choices=("label", "guards", "guns", "men", "epoch", "mounted", "walls"))
    args = p.parse_args()
    if args.command == "prepare":
        args.output.write_text(json.dumps([b.record() for b in schedule(args.panel)], indent=2)+"\n")
        print(f"Use --seconds {PANELS[args.panel]}")
    else:
        if args.panel:
            cases = [s.Battle.read(row) for row in json.loads((args.root/"cases.json").read_text())]
            seconds = json.loads((args.root/"setup.json").read_text())["seconds"]
            score.require(cases == schedule(args.panel) and seconds == PANELS[args.panel],
                          "counterattack schedule or duration changed")
        score.csv_file(args.output, list(report(args.root, args.by, args.name)))
        if args.charges:
            records = charges(args.root, args.name)
            with args.charges.open("w", newline="") as f:
                columns = list(dict.fromkeys(k for row in records for k in row))
                writer = csv.DictWriter(f, fieldnames=columns, lineterminator="\n")
                writer.writeheader()
                writer.writerows(records)
