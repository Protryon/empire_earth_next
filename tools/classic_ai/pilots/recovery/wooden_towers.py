"""Trace unanswered guard requests, wooden tower receipts and actual shots."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import sim_oracle
import territory_rows
import window_pairs


def waits(lines, seat, end):
    checks = ready = staffed = spare = 0
    first = None
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb != "next.print" or not body.startswith("classic_lua tower.wait "):
            continue
        d = game_log.kv(body)
        if int(d["ready"]) and (d["open"] != "1" or int(d["price"]) > int(d["wood"])):
            raise ValueError(f"inconsistent tower price at {ms}")
        checks += 1
        if d["ready"] == "1":
            ready += 1
            if int(d["tag"]) > 0 and int(d["crew"]) >= 3:
                staffed += 1
                if int(d["wood"]) >= 675:
                    spare += 1
                    if first is None:
                        first = ms
    return dict(checks=checks, ready=ready, staffed=staffed, spare=spare, first_spare=first)


def towers(lines, seat, end):
    towers, sites = {}, []
    command = guard = None
    purchase = None
    hits, targets = Counter(), set()
    initial = {}
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua tower.guard "):
            guard = ms, game_log.kv(body)
        elif verb == "next.cmd" and body.startswith("build "):
            command = ms, game_log.kv(body)
        elif verb == "next.print" and body.startswith("classic_lua tower.wood "):
            d = game_log.kv(body)
            if (not guard or guard[0] != ms or guard[1]["target"] != d["target"]
                    or guard[1]["site"] != d["at"] or int(guard[1]["workers"]) < 3
                    or not command or command[0] != ms or command[1]["a"] != "786"
                    or command[1]["result"] != "ok" or int(command[1]["b"]) <= 0
                    or command[1]["b"] in towers):
                raise ValueError(f"wooden tower without matching site and order at {ms}")
            unit = command[1]["b"]
            towers[unit] = ms
            if not initial:
                initial = dict(first_build=ms, first_crew=int(guard[1]["workers"]), first_site=d["at"])
            sites.append(d["target"])
            command = guard = None
        elif verb == "next.print" and body.startswith("classic_lua tower.range class=b_guard_tower_palisades "):
            d = game_log.kv(body)
            if d["id"] not in towers or purchase is not None:
                raise ValueError(f"unknown or duplicate wooden tower upgrade at {ms}")
            purchase = ms
        elif verb == "hit" and towers:
            d = game_log.kv(body)
            if d["source"] in towers and int(d["owner"]) == 3-seat:
                initial.setdefault("first_hit", ms)
                hits[d["source"]] += 1
                targets.add(d["victim"])
    return dict(ordered=len(towers), fired=len(hits), hits=sum(hits.values()), enemies=len(targets), upgrade=purchase,
                patches="/".join(sites), **{k: initial.get(k) for k in ("first_build", "first_crew", "first_site", "first_hit")})


def near_site(lines, seat, start, end, site):
    """Count enemy-caused citizen deaths within eight tiles of the proposed tower."""
    x, y = map(int, site.split(","))
    near = total = 0
    for t, verb, body in metal_crews.events(lines, seat, end):
        if (t < start or verb != "next.death" or not body.startswith("unit=citizen ")
                or game_log.off_map_citizen(body) or f" killer={3-seat}:" not in body):
            continue
        d = game_log.kv(body)
        total += 1
        near += (x - int(d["x"]))**2 + (y - int(d["y"]))**2 <= 64
    return near, total


def neighbourhood(old, new, seat, results, end):
    start = results["first_build"]
    data = dict(observed_ms=None, old_site=None, new_site=None, old_all=None, new_all=None)
    if start is not None:
        cutoff = min(end, start + 600_000)
        data["observed_ms"] = cutoff - start
        for role, root in (("old", old), ("new", new)):
            data[role + "_site"], data[role + "_all"] = near_site(
                game_log.path_lines(root / "game.log"), seat, start, cutoff, results["first_site"])
    return data


def from_start(positions, old, new):
    with positions.open(newline="") as source:
        for r in csv.DictReader(source):
            if r["policy"] == "control":
                continue
            if r["policy"] != new.name:
                raise ValueError("mismatched tower policy")
            seed, seat, end = int(r["seed"]), int(r["seat"]), int(r["last_sample_ms"])
            trial = new / str(seed)
            change = int(r["first_changed_tick_ms"]) if r["first_changed_tick_ms"] else None
            results = towers(game_log.path_lines(trial / "game.log"), seat, end)
            order = results["first_build"]
            if (change is None) != (order is None) or (order and not 0 <= change - order <= 1000):
                raise ValueError(f"first tick does not match the tower order on {seed}")
            area = neighbourhood(old / str(seed), trial, seat, results, end)
            yield dict(seed=seed, seat=seat, policy=new.name, end_ms=end, first_change=change, **results, **area)


def compare(watch, trial):
    seed, seat = window_pairs.check(watch, trial, ["build.lua"])
    cfg, _, start, end = arrivals.source(watch)
    end = min(end, arrivals.source(trial)[3])
    reference = territory_rows.control_folder(cfg)
    observed = (watch / "ticks").read_bytes()
    if not observed or not (reference / "ticks").read_bytes().startswith(observed):
        raise ValueError(f"the observer changed play on {seed}")
    before, after = (sim_oracle.tick_lines(folder / "ticks") for folder in (watch, trial))
    diff = next((int(r[1]["ms"]) for r, t in zip(before, after) if r != t and int(r[1]["ms"]) <= end), None)
    offers = waits(game_log.path_lines(watch / "game.log"), seat, end)
    results = towers(game_log.path_lines(trial / "game.log"), seat, end)
    area = neighbourhood(watch, trial, seat, results, end)
    return dict(seed=seed, seat=seat, policy=trial.parent.name, start_ms=start, end_ms=end,
                first_change=diff, **offers, **results, **area)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--group", type=Path, nargs="+", action="append",
                        help="observer followed by one or more saved-position trials")
    source.add_argument("--direct", type=Path, nargs=3, metavar=("POSITIONS", "CONTROL", "TRIAL"))
    args = parser.parse_args()
    if args.group and any(len(row) < 2 for row in args.group):
        parser.error("each observer needs at least one trial")
    rows = list(from_start(*args.direct)) if args.direct else [
        compare(w, t) for w, *trials in args.group for t in trials]
    if not rows or len(rows) != len({(r["seed"], r["seat"], r["policy"]) for r in rows}):
        raise ValueError("duplicate tower trial")
    window_pairs.write(sys.stdout, rows)
