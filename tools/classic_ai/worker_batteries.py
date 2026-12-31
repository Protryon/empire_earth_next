"""Measure return fire and citizen losses after a worker calls for help."""

import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import artillery
import counter_orders
import worker_fire as fire

MINUTE = 60_000
ALERT_MS = 24_000


def point(value):
    x, y = value.split(",")
    return int(x), int(y)


def reports(lines, seat, stop):
    """A sighting is a candidate target. Only a matching receipt counts as a sortie."""
    sightings = []
    commands = list(counter_orders.orders(lines, seat))
    for line in lines:
        if " siege.worker " not in line or not (m := fire.orders.EVENT.match(line)):
            continue
        if int(m[2]) != seat or m[4] != "next.print" or int(m[1]) > stop:
            continue
        data = fire.game_log.kv(m[5])
        time, gun = int(m[1]), int(data["target"])
        x, y = point(data["at"])
        gx, gy = point(data["from"])
        command = next((c for c in commands if c["ms"] == time and c["target"] == gun), None)
        sightings.append(dict(ms=time, gun=gun, x=x, y=y, gx=gx, gy=gy,
                              immediate=command["accepted"] if command else 0))
    return sightings, [c for c in commands if c["ms"] <= stop]


def first_response(lines, seat, stop, change):
    """Match the first change to the actual target. A screened gun may draw no order at all."""
    notes, commands = reports(lines, seat, stop)
    if not notes:
        return None
    direct = None
    if change is not None:
        for action in commands:
            if action["ms"] == change:
                direct = next((z for z in reversed(notes)
                               if z["gun"] == action["target"] and 0 <= change - z["ms"] <= ALERT_MS), None)
                if direct:
                    break
    first = direct or notes[0]
    return dict(**first, reports=len(notes), guns=len({z["gun"] for z in notes}),
                immediate_reports=sum(bool(z["immediate"]) for z in notes),
                first_ms=notes[0]["ms"], direct=int(bool(direct)), change_ms=change,
                start_ms=change if direct else first["ms"])


def relief_dispatch(lines, seat, stop, change):
    """Anchor at the first reassignment, even if the first command is later."""
    for line in lines:
        if " dispatch.relief " not in line or not (m := fire.orders.EVENT.match(line)):
            continue
        time = int(m[1])
        if (time > stop or int(m[2]) != seat or m[3] != "next" or m[4] != "next.print"
                or not m[5].startswith("classic_lua dispatch.relief ")):
            continue
        fields = fire.game_log.kv(m[5])
        x, y = point(fields["at"])
        return dict(ms=time, start_ms=time, x=x, y=y, source=int(fields["foe"]),
                    group=int(fields["id"]), units=int(fields["n"]), phase=fields["phase"],
                    change_ms=change, delay_ms=change - time if change is not None else None)


def evidence(lines, seat, event, source):
    """Use the damage receipt, including its victim ID, to check the same threat exists in both games."""
    shots = []
    for line in lines:
        if " combat hit " not in line or not (m := fire.orders.EVENT.match(line)):
            continue
        time, enemy = int(m[1]), int(m[2])
        if not 0 <= event["ms"] - time <= ALERT_MS or enemy in (0, seat):
            continue
        hit = fire.game_log.kv(m[5])
        if int(hit["owner"]) == seat and int(hit["source"]) == source and int(hit["hp"]) > 0:
            shots.append((time, enemy, int(hit["victim"]), int(hit["x"]), int(hit["y"])))
    return shots


def measure(lines, seat, event, enemy, stops, attacker):
    """Count deaths after the alarm, including deaths to a different attacker nearby."""
    hits, deaths, _ = fire.read(lines, max(stops))
    start = event["start_ms"]
    fire_at = hits.get((seat, enemy, attacker), ())
    reply = next((t for t, _ in fire_at if t > start), None)
    for stop in stops:
        total = nearby = attributed = siege = unmatched = 0
        for t, owner, player, data in deaths:
            if owner != seat or not start < t <= stop:
                continue
            total += 1
            siege += data["killer"].split(":")[1] in artillery.GUNS
            if "x" in data and "y" in data:
                dx, dy = int(data["x"]) - event["x"], int(data["y"]) - event["y"]
                nearby += dx * dx + dy * dy <= fire.RADIUS ** 2
            key = player, owner, int(data.get("id", -1))
            source = fire.source_at(hits.get(key, ()), t)
            unmatched += not source
            attributed += player == enemy and source == attacker
        label = "source_deaths" if "source" in event else "gun_deaths"
        yield dict(stop_ms=stop, reply_ms=reply - start if reply is not None and reply <= stop else None,
                   **{label: attributed}, siege_deaths=siege, nearby_deaths=nearby, deaths=total, unmatched=unmatched)


def compare(previous, current, seat, *, stop, change=None, relief=False):
    """Keep unmatched alarms in the report and measure only those with a shared attack."""
    previous, current = list(previous), list(current)
    select = relief_dispatch if relief else first_response
    event = select(current, seat, stop, change)
    if event is None:
        return None, []
    attacker = event["source" if relief else "gun"]
    incoming = evidence(current, seat, event, attacker)
    old = set(evidence(previous, seat, event, attacker))
    hit = next((shot for shot in reversed(incoming) if shot in old), None)
    event["shared_hit"] = int(hit is not None)
    if not hit:
        return event, []
    event["hit_ms"], enemy, event["victim"], event["hit_x"], event["hit_y"] = hit
    windows = {n: event["start_ms"] + n * MINUTE for n in (1, 2, 5, 10, 20)
               if event["start_ms"] + n * MINUTE <= stop}
    windows["end"] = stop
    rows = []
    for policy, lines in (("previous", previous), ("current", current)):
        measures = measure(lines, seat, event, enemy, windows.values(), attacker)
        for minutes, outcome in zip(windows, measures, strict=True):
            rows.append(dict(policy=policy, minutes=minutes, **outcome))
    return event, rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("--seat", type=int, required=True)
    parser.add_argument("--through-ms", type=int, required=True)
    parser.add_argument("--change-ms", type=int, help="simulation time of the first changed command")
    parser.add_argument("--relief", action="store_true", help="start at the first dispatch to protect a worker")
    args = parser.parse_args()
    event, results = compare(fire.game_log.path_lines(args.previous), fire.game_log.path_lines(args.current),
                             args.seat, stop=args.through_ms, change=args.change_ms, relief=args.relief)
    print(event or "no matching alarm", file=sys.stderr)
    if results:
        writer = csv.DictWriter(sys.stdout, results[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)


if __name__ == "__main__":
    main()
