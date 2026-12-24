"""Compare armed land forces, actual departures and payments after the first changed order."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_frontier as frontier
import copper_sorties as sorties

pressure = frontier.pressure
panel = frontier.panel
audit = frontier.audit


def views(lines, seat):
    """next.view counts armed land units. The economy sample includes other classes."""
    times = {}
    for line in lines:
        if f" p{seat} next next.view " not in line:
            continue
        event = pressure.EVENT.match(line)
        if not event:
            raise ValueError("malformed army view")
        data = pressure.game_log.kv(event[5])
        ms = int(event[1])
        if ms in times:
            raise ValueError("repeated army clock")
        count, strength = map(int, data["army"].split("/"))
        times[ms] = dict(field=count, power=strength, threat=int(data["threat"]), age=int(data["epoch"]))
    return times


def observed(times, stamps):
    if not stamps:
        return dict(last_ms=None, field=None, power=None, age=None, low=None,
                    exposed=None, field_minutes=None)
    here = [times[t] for t in stamps]
    area = sum((times[a]["field"] + times[b]["field"])*(b-a)
               for a, b in zip(stamps, stamps[1:]) if b-a < 31000)
    return dict(last_ms=stamps[-1], field=here[-1]["field"], power=here[-1]["power"], age=here[-1]["age"],
                low=min(v["field"] for v in here), exposed=sum(v["threat"] > v["power"] for v in here),
                field_minutes=round(area/120000, 3))


def departures(lines, seat, start, end):
    """Only count parties formed inside the window and results before the cutoff."""
    result = {}
    for kind in ("raid", "push"):
        rows = [r for r in sorties.parties(lines, seat, end-1, kind == "push")
                if start <= r["at_ms"] < end]
        result["pushes" if kind == "push" else "raids"] = len(rows)
        for key in ("sent", "members", "hits", "citizens", "lost", "lost_value", "killed_value"):
            result[kind+"_"+key] = sum(r[key] for r in rows)
    return result


def pending(rows, start, end):
    """Compare the advance in progress at the first intervention, if any."""
    rows = list(rows)
    current = [r for r in rows if r["start_ms"] <= start < r["until_ms"]]
    if len(current) > 1:
        raise ValueError("ambiguous advance")
    if not current:
        return dict(target=None, request_ms=None, paid_ms=None, wait_ms=None, censored=None)
    goal = current[0]
    paid = next((r["until_ms"] for r in rows if r["epoch"] == goal["epoch"] and r["reason"] == "paid"
                 and start <= r["until_ms"] < end), None)
    return dict(target=goal["epoch"], request_ms=goal["start_ms"], paid_ms=paid,
                wait_ms=(paid or end)-start, censored=int(paid is None))


def summary(bank, rows, windows, names):
    seat = int(rows[0]["seat"])
    end = min(int(r["end_ms"]) for r in rows)
    start = int(rows[1]["order_ms"])
    if start >= end:
        raise ValueError("decision outside the two games")
    players = ((seat, ""), (3-seat, "enemy_"))
    games = []
    for row in rows:
        lines = list(audit.LOG.path_lines(panel.folder_for(bank, row)/"game.log"))
        armies = {p: views(lines, p) for p, _ in players}
        orders = pressure.training_gaps(lines, seat, names)
        games.append((lines, armies, pending(orders, start, end)))
    # Seats take turns thinking and report their views on different ticks.
    # Match each seat to its own control at the exact same simulation time.
    common = {p: sorted(games[0][1][p].keys() & games[1][1][p].keys()) for p, _ in players}
    for minutes in windows:
        stop = min(start + minutes*60000, end)
        for row, (lines, armies, age) in zip(rows, games, strict=True):
            info = {key:row[key] for key in ("seed", "seat", "offset", "policy")}
            info.update(minutes=minutes, start_ms=start, stop_ms=stop, span_ms=stop-start, **age)
            for p, prefix in players:
                stamps = [t for t in common[p] if start <= t < stop]
                fields = observed(armies[p], stamps) | departures(lines, p, start, stop)
                fields["samples"] = len(stamps)
                fields["covered_ms"] = sum(b-a for a, b in zip(stamps, stamps[1:]) if b-a < 31000)
                info.update({prefix+k: v for k, v in fields.items()})
            yield info


def collect(root, rows, trial, reference, windows):
    if trial == reference or not windows or min(windows) <= 0 or len(set(windows)) != len(windows):
        raise ValueError("expected two policies and distinct positive windows")
    pairs = {}
    for row in rows:
        key = tuple(row[k] for k in ("seed", "seat", "offset"))
        arm = row["policy"]
        if arm in pairs.setdefault(key, {}):
            raise ValueError(f"duplicate record at {key}")
        pairs[key][arm] = row
    names = pressure.priority.units()
    for key, group in pairs.items():
        if set(group) != {reference, trial} or group[reference]["sample_ms"] != group[trial]["sample_ms"]:
            raise ValueError(f"unmatched reference at {key}")
        if group[trial].get("order_ms"):
            yield from summary(root, (group[reference], group[trial]), windows, names)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("games", type=Path)
    parser.add_argument("trial")
    parser.add_argument("--reference", default="home")
    parser.add_argument("--minutes", type=int, nargs="+", default=[2, 10, 20])
    args = parser.parse_args()
    with args.games.open() as stream:
        rows = list(collect(args.bank, csv.DictReader(stream), args.trial, args.reference, args.minutes))
    if rows:
        writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
