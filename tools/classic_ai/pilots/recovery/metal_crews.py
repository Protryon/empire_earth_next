"""Follow the same miners in both games after the first change to a working crew."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import economy_windows
import game_log
import worker_orders


def events(lines, seat, end):
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if event and int(event[2]) == seat and int(event[1]) <= end:
            yield int(event[1]), event[4], event[5].partition(" | ")[0]


def transfers(lines, seat, start, mines):
    """Select control workers sent to wood from these mines within one minute."""
    crew = {}
    last = None
    for ms, verb, body in events(lines, seat, start + 60_000):
        if ms < start:
            continue
        if verb == "next.cmd":
            last = None
            if body.startswith("gather "):
                d = game_log.kv(body)
                if d["result"] == "ok" and d["n"] == "1":
                    last = ms, d["first"], d["a"]
        elif verb == "next.print" and body.startswith(("classic_lua crew.demand ", "classic_lua crew.fallback ")):
            d = game_log.kv(body)
            if d["mine"] not in mines:
                continue
            if last != (ms, d["worker"], d["tree"]):
                raise ValueError(f"missing transfer receipt at {ms}")
            crew.setdefault(d["worker"], dict(mine=d["mine"], kind=d["kind"], tree=d["tree"], sent_ms=ms))
            last = None
    return crew


def follow(lines, seat, start, crew):
    """Require prior evidence that every tracked ID belonged to the original crew."""
    result = {unit: dict(lost_ms=None, **dict.fromkeys(economy_windows.RES, 0)) for unit in crew}
    known = set()
    for ms, verb, body in events(lines, seat, start + 300_000):
        if ms < start:
            if verb == "next.cmd" and body.startswith("gather "):
                d = game_log.kv(body)
                unit = d["first"]
                if unit in crew and d["a"] == crew[unit]["mine"] and d["result"] == "ok" and d["n"] == "1":
                    known.add(unit)
            continue
        if verb == "next.death" and body.startswith("unit=citizen "):
            unit = game_log.kv(body)["id"]
            if unit in result:
                if result[unit]["lost_ms"]:
                    raise ValueError(f"duplicate death of worker {unit}")
                result[unit]["lost_ms"] = ms
        elif verb == "deposit":
            d = game_log.kv(body)
            unit = d["unit"]
            if unit in result:
                res = int(d["res"]) - 2
                if result[unit]["lost_ms"] or res not in range(len(economy_windows.RES)):
                    raise ValueError(f"invalid deposit by {unit} at {ms}")
                result[unit][economy_windows.RES[res]] += int(d["amount"])
    if known != crew.keys():
        raise ValueError(f"missing earlier mine order for {crew.keys() - known}")
    return result


def rows(root, path):
    with path.open() as f:
        for row in csv.DictReader(f):
            if row["policy"] == "control":
                continue
            seed, seat = row["seed"], int(row["seat"])
            old = root / "joincut" / seed / "game.log"
            new = root / row["policy"] / seed / "game.log"
            end = int(row["last_sample_ms"])
            holds = [(ms, game_log.kv(body)) for ms, verb, body in events(game_log.path_lines(new), seat, end)
                     if verb == "next.print" and body.startswith("classic_lua crew.stay ")]
            if not holds and not row["first_changed_tick_ms"]:
                continue
            if not holds or not row["first_changed_tick_ms"]:
                raise ValueError(f"decision and first changed tick disagree on {seed}")
            start = holds[0][0]
            if not 0 <= int(row["first_changed_tick_ms"]) - start < 1000 or start + 300_000 > end:
                raise ValueError(f"wrong change or short follow-up on {seed}")
            mines = {d["mine"] for ms, d in holds if ms == start}
            crew = transfers(game_log.path_lines(old), seat, start, mines)
            if not crew:
                raise ValueError(f"no original transfers to follow on {seed}")
            for policy, log in (("control", old), (row["policy"], new)):
                for unit, result in follow(game_log.path_lines(log), seat, start, crew).items():
                    yield dict(seed=seed, seat=seat, pair=row["policy"], policy=policy, start_ms=start,
                               worker=unit, **crew[unit], **result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="folder containing joincut, staymetal and stayonly")
    parser.add_argument("scores", nargs="+", type=Path)
    args = parser.parse_args()
    data = [r for path in args.scores for r in rows(args.root, path)]
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
