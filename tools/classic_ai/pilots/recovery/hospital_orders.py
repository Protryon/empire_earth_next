"""Trace Classic hospital starts, losses and explicit guard visits through matched game times."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import building_pressure
import game_log
import granary_pairs
import window_pairs
import worker_orders


def count(lines, seat, end, buildings):
    counts, starts, losses, visited = Counter(), {}, set(), set()
    dead = []
    for line in lines:
        if not any(k in line for k in ("next.cmd build ", "building.lost unit=b_hospital ", "clinic.", "ward.site ")):
            continue
        ev = worker_orders.EVENT.match(line)
        if not ev or int(ev[2]) != seat or int(ev[1]) > end:
            continue
        ms, body = int(ev[1]), ev[5]
        d = game_log.kv(body)
        if ev[4] == "next.cmd" and body.startswith("build "):
            if d["result"] != "ok" or buildings[d["a"]] != "b_hospital":
                continue
            key = int(d["b"])
            if key > 0:
                starts.setdefault(key, ms)
        elif ev[4] == "building.lost" and d["unit"] == "b_hospital":
            key, built = int(d["id"]), int(d["built"])
            if key in losses or built not in (0, 1):
                raise ValueError("duplicate removal or unknown state")
            losses.add(key)
            if int(d["last_owner"]) != 3-seat:
                counts["other"] += 1
                continue
            distance = int(d["d"])
            label = "finished" if built else "site"
            counts[label] += 1
            counts[label+"_far"] += distance >= 13
            counts[label+"_unknown"] += distance < 0
            if key not in starts:
                counts["unmatched"] += 1
                continue
            start = starts[key]
            counts[label+"_early"] += ms-start <= 120_000
            x, y = int(d["x"]), int(d["y"])
            counts[label+"_repeat"] += any(0 < start-at <= 90_000 and (x-a)**2 + (y-b)**2 <= 25
                                           for at, a, b in dead)
            dead.append((ms, x, y))
        elif ev[4] == "next.print" and body.startswith("classic_lua clinic.visit "):
            counts["visits"] += 1
            visited.add(int(d["site"]))
        elif ev[4] == "next.print" and body.startswith("classic_lua clinic.end "):
            counts["well"] += d["why"] == "well"
            counts["gained"] += int(d["gain"]) > 0
        elif ev[4] == "next.print" and body.startswith("classic_lua ward.site "):
            if starts.get(int(d["id"])) != ms:
                raise ValueError("placement without a matching order")
            counts["observed"] += 1
            counts["at_home"] += 0 <= int(d["d2"]) <= 144
    return dict(starts=len(starts), used=len(visited), **{k: counts[k] for k in (
        "finished", "finished_far", "finished_unknown", "finished_early", "finished_repeat",
        "site", "site_far", "site_unknown", "site_early", "site_repeat", "unmatched", "other",
        "visits", "well", "gained", "observed", "at_home")})


def rows(scores):
    for pair in granary_pairs.score_pairs(scores):
        for row, path in pair:
            seat, end = int(row["seat"]), int(row["last_sample_ms"])
            yield dict(seed=row["seed"], seat=seat, policy=row["policy"], end_ms=end,
                       **count(game_log.path_lines(path), seat, end, building_pressure.production_ids()[0]))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--scores", action="append", nargs=3, required=True, type=Path, metavar=("SCORES", "BASE", "OTHER"))
    window_pairs.write(sys.stdout, list(rows(p.parse_args().scores)))
