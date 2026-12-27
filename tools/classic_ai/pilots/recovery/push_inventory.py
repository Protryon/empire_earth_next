"""Pair a large assault order with the recorded whereabouts of every gun at departure."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_panel as attacks
import transfer_stops as stops

TAG = "next next.print classic_lua gun."


def inventory(events):
    units, positions = {}, {}
    for ms, body in events:
        if not body.startswith(TAG):
            continue
        stage = body[len(TAG):].partition(" ")[0]
        if stage not in ("at_push", "group", "count"):
            continue
        data = stops.game_log.kv(body)
        if stage == "count":
            if units.keys() != positions.keys() or int(data["owned"]) != len(units):
                raise ValueError("missing gun or assignment")
            status = []
            for key, details in units.items():
                if key[0] != ms:
                    raise ValueError("inventory belongs to another step")
                place = positions[key]
                index = int(details["index"])
                if not 0 <= index <= int(data["pool"]):
                    raise ValueError("invalid candidate position")
                status.append(dict(unit=key[1], name=details["class"], position=index,
                                   chosen=int(0 < index <= int(data["n"])),
                                   **{k: details[k] for k in ("role", "phase", "mission", "state", "held", "group")},
                                   **{k: place[k] for k in ("at", "town", "inside", "hp", "party", "tgt", "job")}))
            if sum(r["chosen"] for r in status) != int(data["sent"]):
                raise ValueError("wrong siege count in selected roster")
            yield ms, data, status
            units, positions = {}, {}
        else:
            key = ms, data["id"]
            target = units if stage == "at_push" else positions
            if key in target:
                raise ValueError("duplicate gun in inventory")
            target[key] = data
    if units or positions:
        raise ValueError("incomplete inventory")


def align(columns, readings):
    relevant = (r for r in columns if 3 <= int(r["phase"]) <= 8)
    for row, (ms, data, units) in zip(relevant, readings, strict=True):
        if (ms != row["at_ms"] or int(data["n"]) != row["sent"] or int(data["sent"]) != row["guns"]
                or int(data["towers"]) != int(row["towers"])):
            raise ValueError("inventory does not match this departure")
        for gun in units or [{}]:
            yield dict(at_ms=ms, column=row["group"], era=row["phase"], troops=row["sent"],
                       available=data["pool"], tower_power=row["towers"], owned=data["owned"],
                       queued=data["paid"], departing=row["guns"], **gun)


def read(root, survey, observer):
    for r in survey:
        seed, seat, end = r["seed"], int(r["seat"]), int(r["sample_ms"])
        control, extra = (root / seed / f"{seat}-{v}" for v in (r["policy"], observer))
        if (control / "ticks").read_bytes() != (extra / "ticks").read_bytes() or not (extra / "ticks").stat().st_size:
            raise ValueError(f"instrumentation changed game {seed}")
        def lines(folder):
            return list(attacks.march_panel.before_sample(stops.game_log.path_lines(folder / "game.log"), seat, end))
        columns = attacks.departures(lines(control), seat, end)
        readings = inventory(stops.trace(lines(extra), seat, end))
        for data in align(columns, readings):
            yield dict(seed=seed, seat=seat, policy=r["policy"], **data)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("panel", type=Path)
    p.add_argument("observer")
    p.add_argument("output", type=Path)
    args = p.parse_args()
    with args.panel.open() as stream:
        data = list(read(args.root, csv.DictReader(stream), args.observer))
    if not data:
        p.error("no eligible assaults")
    with args.output.open("x", newline="") as out:
        w = csv.DictWriter(out, fieldnames=list(dict.fromkeys(k for d in data for k in d)), lineterminator="\n")
        w.writeheader()
        w.writerows(data)


if __name__ == "__main__":
    main()
