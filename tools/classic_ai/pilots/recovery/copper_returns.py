"""Count rapid duplicate moves and return to position after a defense group fights."""
from collections import Counter
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
from copper_panel import audit

CMD = "next next.cmd "
PROBE = "next next.print classic_lua company.sent "
GROUP = "next next.print group id="
FIELDS = ("orders", "moves", "rapid", "units", "max_repeats", "army", "pool", "other", "posts",
          "arrived", "fighting", "moving", "fights", "resumed", "returned", "held")


def moves(lines, seat, end, start=0):
    """Repeated receipt at the same destination within 1.6 s of the previous one for this selection."""
    count, repeats = Counter(), Counter()
    last, state, observer = {}, {}, None
    for line in lines:
        if not line.startswith("EE-AI ") or not any(s in line for s in (CMD, PROBE, GROUP)):
            continue
        match = audit.bank.TRACE.match(line)
        if not match or int(match[2]) != seat or not start <= int(match[1]) <= end:
            continue
        ms, body = int(match[1]), match[3]
        d = audit.LOG.kv(body)
        if body.startswith(PROBE):
            observer = (ms, d)
        elif body.startswith(CMD):
            seen, observer = observer, None
            if d.get("result") != "ok":
                continue
            count["orders"] += 1
            if not body.startswith(CMD+"move ") or int(d["n"]) < 3:
                continue
            count["moves"] += 1
            selection = d["ids"], d["first"], d["n"]
            dest = d["a"], d["b"]
            stamp, previous = last.get(selection, (-1, None))
            last[selection] = ms, dest
            if dest == previous and 0 <= ms-stamp <= 1600:
                repeats[selection, dest] += 1
                count["rapid"] += 1
                count["units"] += int(d["n"])
                source = seen[1] if seen and seen[0] == ms else {}
                role = source.get("role")
                stale = (role in ("army", "pool") and source["source"] == "leg"
                         and source["state"] == "fighting" and source["task"] == "defend")
                count[role if stale else "other"] += 1
        elif body.startswith(GROUP):
            group = d["id"]
            if d["task"] != "defend":
                state.pop(group, None)
                continue
            count["posts"] += 1
            stage = d["state"]
            if stage in ("fighting", "arrived", "moving"):
                count[stage] += 1
            target = d["tx"], d["ty"]
            when, prior, where = state.get(group, (-1, None, None))
            if target == where and prior == "fighting" and 0 < ms-when <= 32_000:
                count["fights"] += 1
                if stage == "fighting":
                    count["held"] += 1
                if stage == "moving":
                    count["resumed"] += 1
                if stage == "arrived":
                    count["returned"] += 1
            state[group] = ms, stage, target
    count["max_repeats"] = max(repeats.values(), default=0)
    return {k: count[k] for k in FIELDS}


def report(root, games):
    seen = set()
    for game in games:
        key = {k: game[k] for k in ("seed", "seat", "policy", "offset", "sample_ms")}
        ident = (game["seed"], game["seat"], game["policy"], game["offset"])
        if ident in seen:
            raise ValueError("repeated game")
        seen.add(ident)
        path = root / f'rng{game["policy"]}{int(game["offset"]):02d}' / game["seed"] / "game.log"
        counts = moves(audit.LOG.path_lines(path), int(game["seat"]), int(game["sample_ms"]),
                       int(game["roll_ms"]))
        for k in ("army", "pool", "other"):
            del counts[k]
        yield key | dict(begin_ms=game["roll_ms"]) | counts


def probes(root, cases):
    seen = {}
    for seed, offset in cases:
        for arm, tag, mods in (("home", "watchhome", ()), ("measured", "watchpaid", ("units.lua",))):
            regular = audit.load(root, seed, arm, mods, offset, seen)
            replay = audit.load(root, seed, tag, (*mods, "army.lua", "lib/groups.lua"), offset, seen)
            audit.check_replay(regular, replay.path, observation="company.sent")
            path = replay.path / "game.log"
            counts = moves(audit.LOG.path_lines(path), replay.seat, replay.seconds*1000+2_000)
            yield dict(seed=seed, seat=replay.seat, offset=offset, policy=arm, **counts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--cases", nargs="+", help="seed:draws")
    source.add_argument("--games", type=Path)
    args = parser.parse_args()
    if args.games:
        with args.games.open() as f:
            records = list(report(args.root, csv.DictReader(f)))
    else:
        pairs = [tuple(map(int, item.split(":"))) for item in args.cases]
        if len(set(pairs)) != len(pairs):
            parser.error("duplicate pair")
        records = list(probes(args.root, pairs))
    panel.write(args.output, records)
