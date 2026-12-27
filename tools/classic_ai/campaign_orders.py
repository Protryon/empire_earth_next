"""Follow actual Classic departures and enemy fortifications lost in a matched 1v1 panel."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dispatch_panel import ORDER, duel


MARGINS = (125, 150, 200)


def push_strength(tally, order, quote):
    """Count actual force ratios separately from the margin needed to authorize a push."""
    if not {"own", "army", "towers"} <= order.keys():
        return
    tally["measured"] += 1
    power = int(order["own"])
    resistance = int(order["army"]) + int(order["towers"])
    for margin in MARGINS:
        tally[f"below_{margin}"] += 100 * power < margin * resistance
    if not quote or "margin" not in quote or quote["slow"] == "off":
        return
    tally["priced"] += 1
    tally["margin_" + quote["margin"]] += 1
    if int(order["sent"]) != int(quote["send"]) or power != int(quote["power"]):
        tally["changed_roster"] += 1


def measure(lines, seat, end):
    """Audit the actual send. A check while a raid is out can repeat for minutes."""
    finished = set()
    tally = Counter()
    waiting = review = None
    marker = f"EE-GAME {end} p"
    for line in lines:
        if line.startswith(marker):
            _, _, who, event, *_ = line.split()
            if event == "sample":
                finished.add(int(who[1:]))
                if {1, 2} <= finished:
                    break
        if " cp building.lost " in line:
            _, ms, owner, _, _, body = line.split(maxsplit=5)
            enemy = 3 - seat
            if owner != f"p{enemy}" or enemy in finished or int(ms) > end:
                continue
            values = duel.game_log.kv(body)
            if int(values["built"]) != 1 or int(values["last_owner"]) != seat:
                continue
            kind = values["unit"]
            tally["buildings"] += 1
            tally["towers"] += kind.startswith("b_guard_tower_")
            tally["walls_gates"] += kind.startswith(("b_wall_", "b_gate_"))
            continue
        if seat in finished or not any(s in line for s in ("battery.audit ", "army.push ", "army.raid sent=")):
            continue
        record = ORDER.match(line)
        if not record or int(record[2]) != seat or int(record[1]) > end:
            continue
        ms, body = int(record[1]), record[3]
        values = duel.game_log.kv(body)
        if body.startswith("army.push look "):
            review = ms, values
            continue
        if body.startswith("battery.audit "):
            if waiting:
                raise ValueError("unmatched column quote")
            waiting = ms, values
            continue
        if not body.startswith(("army.push sent=", "army.raid sent=")):
            continue
        kind = body.split()[0].split(".")[1]
        tally[kind] += 1
        n = int(values["sent"])
        tally[kind + "_troops"] += n
        if kind == "push":
            push_strength(tally, values, review[1] if review and review[0] == ms else None)
            review = None
        if waiting:
            at, audit = waiting
            if at != ms or audit["kind"] != kind or n != int(audit["n"]):
                raise ValueError("ordered roster differs from departure")
            guns = int(audit["sent"])
            tally[kind+"_free"] += int(audit["free"]) > 0
            tally[kind+"_owned"] += int(audit["total"]) > 0
            tally[kind+"_queued"] += int(audit["pending"]) + int(audit["paid"]) > 0
            tally[kind+"_audited"] += 1
            waiting = None
        elif "guns" in values:
            guns = int(values["guns"])
        else:
            continue
        if not 0 <= guns <= n:
            raise ValueError("invalid field gun count")
        tally[kind+"_observed"] += 1
        tally[kind+"_armed"] += guns > 0
        tally[kind+"_pair"] += guns >= 2
        tally[kind+"_guns"] += guns
        if kind == "push" and int(values["towers"]) > 0:
            tally["observed_fortified"] += 1
            tally["fortified_armed"] += guns > 0
    if waiting or not {1, 2} <= finished:
        raise ValueError("incomplete campaign record")
    keys = ["buildings", "towers", "walls_gates", "observed_fortified", "fortified_armed"]
    keys.extend(["measured", "priced", "changed_roster"])
    for prefix in ("below", "margin"):
        keys.extend(f"{prefix}_{value}" for value in MARGINS)
    for kind in ("push", "raid"):
        keys.extend([kind + suffix for suffix in ("", "_troops", "_observed", "_armed", "_pair", "_guns",
                                                  "_audited", "_free", "_owned", "_queued")])
    return {k: tally[k] for k in keys}


def same_recording(a, b):
    for name in ("ticks", "economy.csv"):
        if (a / name).read_bytes() != (b / name).read_bytes():
            raise ValueError(f"{name} differs between {a} and {b}")


def summarize(root, panel, labels):
    with panel.open(newline="") as stream:
        for row in csv.DictReader(stream):
            policy, seat = row["policy"], int(row["seat"])
            if seat not in (1, 2):
                raise ValueError("expected 1v1")
            recording = labels.get(policy, policy)
            trial = root / row["seed"] / f"{seat}-{policy}"
            folder = trial.with_name(f"{seat}-{recording}")
            if folder != trial:
                same_recording(trial, folder)
            result = measure(duel.game_log.path_lines(folder / "game.log"), seat, int(row["sample_ms"]))
            yield dict(seed=row["seed"], seat=seat, policy=policy, sample_ms=row["sample_ms"],
                       recording=recording, **result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--recording", action="append", nargs=2, default=[], metavar=("POLICY", "AUDIT"))
    args = parser.parse_args()
    labels = dict(args.recording)
    rows = list(summarize(args.runs, args.panel, labels))
    if not rows or len(labels) != len(args.recording) or labels.keys() - {r["policy"] for r in rows}:
        parser.error("expected a nonempty panel and distinct policies present in the table")
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
