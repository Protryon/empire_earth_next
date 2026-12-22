"""Check which Classic income allowances led to training and what was spent."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2, 3)]
import game_log
import priority
import worker_orders

KINDS = ("food", "gold", "iron")


def purchases(lines, seat, names):
    """One eligible unit per pass. Only match the next command at that timestamp."""
    epoch = slow = offer = last_offer = None
    totals = {}
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, body = int(event[1]), event[4], event[5]
        if offer and ms != offer[0]:
            offer = None
        if verb == "next.print" and body.startswith("classic_lua budget.target "):
            data = game_log.kv(body)
            epoch, slow = int(data["from"]), data["slow"]
            counts = totals.setdefault(epoch, Counter())
            counts["targets"] += 1
            if counts["targets"] == 1:
                counts["first_ms"] = ms
                counts["target_ms"] = int(data["due"])
        elif verb == "next.print" and body.startswith("classic_lua budget.offer "):
            data = game_log.kv(body)
            if epoch is None or last_offer == ms or data["n"] != "1":
                raise ValueError(f"expected a single allowance with a target at {ms}")
            counts["offers"] += 1
            last_offer = ms
            offer = ms, data
        elif verb == "next.cmd":
            if epoch is not None and body.startswith("research "):
                cmd = game_log.kv(body)
                if cmd["result"] == "ok" and int(cmd["a"]) == epoch + 1:
                    counts["paid_ms"] = ms
            if not offer:
                continue
            _, data = offer
            offer = None
            if not body.startswith("train "):
                continue
            cmd = game_log.kv(body)
            if cmd["result"] != "ok" or names[cmd["a"]] != data["class"] or cmd["n"] != "1":
                continue
            worker = data["class"] in ("citizen", "female_citizen")
            counts["citizens" if worker else "soldiers"] += 1
            floor = (int(part) for part in data["floor"].split("/"))
            for key, label, minimum in zip("fgi", KINDS, floor, strict=True):
                before, after = int(data[key]), int(cmd[key])
                if after < before:
                    counts[label] += before - after
                    counts["spent_limiter"] += int(slow == label)
                    counts["below_floor"] += int(after < minimum)
    columns = ("targets", "offers", "citizens", "soldiers", *KINDS, "spent_limiter", "below_floor")
    for epoch, counts in totals.items():
        yield dict(from_epoch=epoch, first_ms=counts["first_ms"], target_ms=counts["target_ms"],
                   paid_ms=counts.get("paid_ms"), **{k: counts[k] for k in columns})


def rows(folders):
    names = priority.units()
    seen = set()
    for folder in folders:
        config = json.loads((folder / "config.json").read_text())
        seed, = config["seeds"]
        seat = config.get("candidate_seat", 1)
        if (seed, seat) in seen:
            raise ValueError(f"duplicate game {folder}")
        seen.add((seed, seat))
        for point in purchases(game_log.path_lines(folder / "game.log"), seat, names):
            yield dict(seed=seed, seat=seat, **point)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path, nargs="+")
    args = parser.parse_args()
    data = list(rows(args.games))
    if not data:
        parser.error("no income targets")
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
