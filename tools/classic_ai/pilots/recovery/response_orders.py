"""Check which soldiers Classic pulled away from their jobs to intercept raiders."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2, 3)]
import copper
import game_log
import metal_crews
import worker_orders


def responses(lines, seat, end):
    receipt = pending = None
    for ms, verb, text in metal_crews.events(lines, seat, end):
        if verb == "next.cmd":
            if pending:
                raise ValueError("new order before response summary")
            receipt = (ms, game_log.kv(text)) if text.startswith("attack ") else None
        elif verb == "next.print" and text.startswith("classic_lua militia.assign "):
            if pending or not receipt or receipt[0] != ms:
                raise ValueError(f"missing attack receipt at {ms}")
            data, order = game_log.kv(text), receipt[1]
            if order["a"] != data["target"]:
                raise ValueError(f"wrong attacker at {ms}")
            actions = []
            roles = []
            tasks = []
            ids = []
            for part in data["rows"].split("/"):
                member, action, role, task, _, _ = part.split(":")
                actions.append(action)
                roles.append(role)
                tasks.append(task)
                ids.append(int(member))
            worker_orders.selection([(ms, "attack", order["ids"], ids)], ms, "attack", order)
            pending = dict(ms=ms, target=int(order["a"]), town=data["town"], sent=len(ids),
                           idle=actions.count("idle"), moving=actions.count("move"),
                           defending=tasks.count("defend"), raiding=roles.count("raid"),
                           attacking=roles.count("push"), roster=data["rows"])
            receipt = None
        elif verb == "next.print" and text.startswith("classic_lua militia.approach "):
            data = game_log.kv(text)
            if not pending or (ms, int(data["id"]), int(data["ready"])) != (
                    pending["ms"], pending["target"], pending["sent"]):
                raise ValueError(f"response disagrees with selected soldiers at {ms}")
            yield dict(**pending, position=data["at"], raiders=int(data["raiders"]), nearby=int(data["nearby"]),
                       available=int(data["available"]), idle_available=int(data["idle"]))
            pending = None
    if pending:
        raise ValueError("missing response summary")


def intervals(lines, seat, end):
    """Compare each accepted call to its immediate predecessor in one seat."""
    previous = None
    total = dict(calls=0, selected=0, within_30s=0, same_target=0, within_8_tiles=0)
    for ms, verb, text in metal_crews.events(lines, seat, end):
        if verb != "next.print" or not text.startswith("classic_lua militia.approach "):
            continue
        data = game_log.kv(text)
        target = int(data["id"])
        x, y = map(int, data["at"].split(","))
        total["calls"] += 1
        total["selected"] += int(data["ready"])
        if previous is not None:
            at, last, a, b = previous
            if ms <= at:
                raise ValueError(f"out-of-order response at {ms}")
            if ms - at < 30_000:
                total["within_30s"] += 1
                total["same_target"] += target == last
                total["within_8_tiles"] += (a - x) ** 2 + (b - y) ** 2 <= 64
        previous = ms, target, x, y
    return total


def frequency(folder):
    config = json.loads((folder / "config.json").read_text())
    result = copper.read_result(folder)
    seat, seed = config.get("candidate_seat", 1), result["setup"]["seed"]
    if config["seeds"] != [seed] or seat not in (1, 2):
        raise ValueError(f"unexpected map or seat in {folder}")
    totals = intervals(game_log.path_lines(folder / "game.log"), seat, result["game_ms"])
    return dict(seed=seed, seat=seat, **totals)


def checked(full, replay):
    before, after = (copper.read_result(path) for path in (full, replay))
    config, trace = (json.loads((path / "config.json").read_text()) for path in (full, replay))
    seed, seat = before["setup"]["seed"], config.get("candidate_seat", 1)
    if (seed, seat) != (after["setup"]["seed"], trace["candidate_seat"]):
        raise ValueError(f"different map or seat in {replay}")
    end = after["game_ms"]
    ticks = copper.compare(full, replay, allow_drift=True, trial_end_ms=end)
    if not isinstance(ticks, int) or ticks <= 0:
        raise ValueError(f"trace changed the game on {seed} at {ticks}")
    for row in responses(game_log.path_lines(replay / "game.log"), seat, end):
        yield dict(seed=seed, seat=seat, matched_ticks=ticks, **row)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    source = ap.add_mutually_exclusive_group(required=True)
    source.add_argument("--pair", nargs=2, type=Path, metavar=("GAME", "REPLAY"), action="append")
    source.add_argument("--calls", nargs="+", type=Path, metavar="GAME")
    args = ap.parse_args()
    if args.calls:
        rows = [frequency(folder) for folder in args.calls]
    else:
        rows = [r for pair in args.pair for r in checked(*pair)]
    if not rows or len({(r["seed"], r["seat"], r.get("ms")) for r in rows}) != len(rows):
        ap.error("missing or repeated responses")
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
