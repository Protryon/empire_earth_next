"""Check boat and fishing spot water regions against accepted orders in matched save replays."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2, 3)]
import copper
import game_log
import metal_crews
import sim_oracle


def assignments(lines, seat, end):
    receipt = None
    for ms, verb, text in metal_crews.events(lines, seat, end):
        if verb == "next.cmd":
            receipt = (ms, game_log.kv(text)) if text.startswith("gather ") else None
        elif verb == "next.print" and text.startswith("classic_lua fish.trip "):
            event = game_log.kv(text)
            if not receipt or receipt[0] != ms:
                raise ValueError(f"no gather order at {ms}")
            order = receipt[1]
            if (order["first"] != event["boat"] or order["n"] != "1" or order["a"] != event["fish"]
                    or event["ok"] != ("1" if order["result"] == "ok" else "0")):
                raise ValueError(f"gather order and fishing trip differ at {ms}")
            receipt = None
            if event["ok"] == "1":
                yield ms, event


def summary(records):
    calls = bad = moving = unknown = far = 0
    boats, spots = set(), set()
    first = None
    for ms, event in records:
        calls += 1
        x, y = map(int, event["berth"].split(","))
        fx, fy = map(int, event["site"].split(","))
        far += (fx - x) ** 2 + (fy - y) ** 2 > 30 ** 2
        sea, water = int(event["sea"]), int(event["water"])
        if min(sea, water) <= 0:
            unknown += 1
        elif sea != water:
            bad += 1
            moving += event["action"] == "move"
            boats.add(event["boat"])
            spots.add(event["fish"])
            if first is None:
                first = ms
    return dict(accepted=calls, unknown=unknown, disconnected=bad, moving=moving,
                boats=len(boats), spots=len(spots), first_disconnected_ms=first, beyond_30=far)


def checked(original, observer, trial, traced):
    config, changed, detail = [json.loads((root / "config.json").read_text()) for root in (observer, trial, traced)]
    checkpoint = json.loads((original / "verified.json").read_text())
    for other in (config, changed, detail):
        if (other["checkpoint"] != checkpoint or config["seconds"] != other["seconds"]
                or config["candidate_seat"] != other["candidate_seat"]):
            raise ValueError(f"incompatible trials for {original}")
    seed = copper.read_result(observer)["setup"]["seed"]
    seat = config["candidate_seat"]
    for label, base, view in (("control", original, observer), ("fishsea", trial, traced)):
        result = copper.read_result(view)
        expected = sim_oracle.tick_lines(base / "ticks")
        ticks = sim_oracle.tick_lines(view / "ticks")
        if label == "control":
            if len(expected) != checkpoint["ticks"]:
                raise ValueError(f"incomplete control in {base}")
            expected = [row for row in expected if int(row[1]["ms"]) <= result["game_ms"]]
        if not ticks or sim_oracle.tick_gap(view / "ticks", ticks):
            raise ValueError(f"missing simulation checks in {view}")
        if (ticks != expected or result["setup"]["seed"] != seed or
                copper.read_result(base)["game_ms"] < result["game_ms"]):
            raise ValueError(f"observer changed the simulation on {seed} p{seat}")
        stats = summary(assignments(game_log.path_lines(view / "game.log"), seat, result["game_ms"]))
        yield dict(seed=seed, seat=seat, policy=label, start_ms=checkpoint["at_ms"], end_ms=result["game_ms"],
                   matched_ticks=len(ticks), **stats)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", nargs=4, type=Path, metavar=("ORIGINAL", "OBSERVER", "TRIAL", "TRACED"),
                        action="append", required=True)
    args = parser.parse_args()
    rows = [r for paths in args.case for r in checked(*paths)]
    if len({(r["seed"], r["seat"], r["policy"]) for r in rows}) != len(rows):
        parser.error("repeated game and seat")
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
