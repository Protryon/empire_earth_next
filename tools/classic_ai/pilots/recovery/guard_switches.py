"""Check what a guard was attacking and follow its first change of target."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import militia_decisions
import sim_oracle
import territory_rows
import window_pairs


def choices(lines, seat, end):
    counts = Counter()
    guards = set()
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb != "next.print" or not body.startswith("classic_lua guard.near "):
            continue
        d = game_log.kv(body)
        r = int(d["reach"])
        if (d["old"] == d["now"] or int(d["near"]) * 10000 > max(20000, r*r)
                or int(d["far"]) * 10000 <= (r+200)**2):
            raise ValueError(f"invalid target distances at {ms}")
        guards.add(d["id"])
        if d["action"] != "attack":
            counts["other_action"] += 1
        elif d["live"] == d["old"]:
            counts["same"] += 1
        elif d["live"] == d["now"]:
            counts["already"] += 1
        else:
            counts["different"] += 1
        if d["was"] in ("citizen", "female_citizen"):
            counts["civilian"] += 1
    return dict(guards=len(guards), chances=sum(counts[k] for k in ("other_action", "same", "already", "different")),
                **{k: counts[k] for k in ("other_action", "same", "already", "different", "civilian")})


def inspect(folder):
    cfg, seed, start, end = arrivals.source(folder)
    source = territory_rows.control_folder(cfg)
    ticks = (folder / "ticks").read_bytes()
    if not ticks or not (source / "ticks").read_bytes().startswith(ticks):
        raise ValueError(f"the observer changed play on {seed}")
    seat = cfg["candidate_seat"]
    return dict(seed=seed, seat=seat, start_ms=start, end_ms=end,
                **choices(game_log.path_lines(folder / "game.log"), seat, end))


def orders(lines, seat, end):
    """The receipt gives the batch size, which can include guards without a switch."""
    first, total = {}, 0
    start = None
    pending = Counter()
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua guard.switch "):
            d = game_log.kv(body)
            if d["old"] == d["enemy"]:
                raise ValueError(f"unchanged target at {ms}")
            pending[ms, d["enemy"]] += 1
            if start is None:
                start = ms
            total += 1
            if ms == start:
                if d["id"] in first:
                    raise ValueError(f"duplicate switch at {ms}")
                first[d["id"]] = (d["old"], d["enemy"])
        elif pending and verb == "next.cmd" and body.startswith("attack "):
            d = game_log.kv(body)
            required = pending.pop((ms, d["a"]), 0)
            if required and (d["result"] != "ok" or int(d["n"]) < required):
                raise ValueError(f"rejected or short attack at {ms}")
    if pending:
        raise ValueError(f"missing attack at {next(iter(pending))}")
    return start, first, total


def hits(lines, seat, ms, end, roster):
    """Read actual hits from these guards, including opportunistic targets."""
    counts = Counter()
    for t, verb, body in metal_crews.events(lines, seat, end):
        if t < ms:
            continue
        if verb == "hit":
            d = game_log.kv(body)
            if d["source"] not in roster or int(d["owner"]) != 3-seat:
                continue
            old, new = roster[d["source"]]
            counts["hits"] += 1
            counts["old_target"] += d["victim"] == old
            counts["new_target"] += d["victim"] == new
            counts["damage"] += int(d["hp"])
        elif verb == "unit.death":
            d = game_log.kv(body)
            if d.get("id") in roster and d["killer"].startswith(f"{3-seat}:"):
                counts["lost"] += 1
    return {k: counts[k] for k in ("hits", "old_target", "new_target", "damage", "lost")}


def follow(old, new, seed, seat, end, changed):
    ms, first, total = orders(game_log.path_lines(new / "game.log"), seat, end)
    if (changed is None) != (ms is None) or (ms is not None and not 0 <= changed-ms <= 1000):
        raise ValueError(f"first changed tick does not follow switch on {seed}")
    result = dict(seed=seed, seat=seat, end_ms=end, first_ms=ms, changed_ms=changed, orders=total, initial=len(first),
                  targets=len({pair[1] for pair in first}), follow_ms=min(60_000, end-ms) if ms else None,
                  town_ms=min(600_000, end-ms) if ms else None)
    for role, folder in (("old", old), ("new", new)):
        data = dict.fromkeys(("hits", "old_target", "new_target", "damage", "lost", "citizens", "deposits"))
        if ms is not None:
            cutoff = min(ms + 600_000, end)
            lines = [line for line in game_log.path_lines(folder / "game.log")
                     if line.startswith("EE-AI ") and ms <= int(line.split(maxsplit=2)[1]) <= cutoff]
            data.update(hits(lines, seat, ms, min(ms+60_000, end), first))
            town = militia_decisions.nearby_results(lines, seat, ms, cutoff, set())
            data.update(citizens=town["losses"], deposits=town["deposits"])
        result.update({role + "_" + k: v for k, v in data.items()})
    return result


def saved(folder):
    cfg, seed, _, end = arrivals.source(folder)
    control = territory_rows.control_folder(cfg)
    a, b = [sim_oracle.tick_lines(d / "ticks") for d in (control, folder)]
    if not b or len(a) < len(b) or int(b[-1][1]["ms"]) < end-1000 or sim_oracle.tick_gap(folder / "ticks", b):
        raise ValueError(f"incomplete trial on {seed}")
    change = next((int(y[1]["ms"]) for x, y in zip(a, b) if x != y and int(y[1]["ms"]) <= end), None)
    return follow(control, folder, seed, cfg["candidate_seat"], end, change)


def games(scores, before, after):
    with scores.open(newline="") as source:
        for r in csv.DictReader(source):
            if r["policy"] == "control":
                continue
            if r["policy"] != after.name:
                raise ValueError("mismatched guard policy")
            seed, seat = int(r["seed"]), int(r["seat"])
            first = int(r["first_changed_tick_ms"]) if r["first_changed_tick_ms"] else None
            yield follow(before / str(seed), after / str(seed), seed, seat, int(r["last_sample_ms"]), first)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    group = p.add_mutually_exclusive_group(required=True)
    group.add_argument("--observe", type=Path, nargs="+")
    group.add_argument("--saved", type=Path, nargs="+")
    group.add_argument("--games", type=Path, nargs=3, metavar=("SCORES", "BEFORE", "AFTER"))
    args = p.parse_args()
    if args.observe:
        rows = [inspect(d) for d in args.observe]
    elif args.saved:
        rows = [saved(d) for d in args.saved]
    else:
        rows = list(games(*args.games))
    if not rows or len(rows) != len({(r["seed"], r["seat"]) for r in rows}):
        p.error("missing or repeated comparisons")
    window_pairs.write(sys.stdout, rows)
