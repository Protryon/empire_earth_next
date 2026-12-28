"""Follow the first group of woodcutters after a sidestep in a verified saved game."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as cover
import screened_guns as fights
import woodline_alerts as alerts


def first_step(lines, seat, end):
    """Verify the move receipt before comparing worker identities or destinations."""
    first = next(alerts.recalls(lines, seat, end), None)
    if not first:
        raise ValueError("expected a land recall")
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua cutters.pull "):
            data = cover.kv(body)
            if ms != first[0] or data.get("mode") != "step":
                raise ValueError("expected the first recall to be a sidestep")
            return ms, tuple(first[1]), data["at"], data["to"]
    raise ValueError("missing crew")


def work(lines, seat, start, stop, crew):
    """Count a credit once. A woodcutter may deliver another resource after reassignment."""
    productive, builders, assigned, repairs = set(), set(), set(), set()
    for ms, verb, body in cover.events(lines, seat, stop - 1):
        if ms < start:
            continue
        if verb == "deposit":
            entry = cover.kv(body)
            unit = int(entry["unit"])
            if unit in crew and int(entry["amount"]) > 0:
                productive.add(unit)
        elif verb == "next.cmd" and body.startswith(("gather ", "repair ", "build ")):
            entry = cover.kv(body)
            unit = int(entry["first"])
            if unit not in crew or entry["result"] != "ok" or entry["n"] != "1":
                continue
            assigned.add(unit)
            if body.startswith("repair "):
                repairs.add(unit)
            elif body.startswith("build "):
                builders.add(unit)
    return dict(credited=len(productive), solo_jobs=len(assigned),
                repairs=len(repairs), builds=len(builders))


def move_description(lines, seat, end, wide):
    """Include the actual call, even if another crew got the order."""
    first = next(alerts.recalls(lines, seat, end, wide_steps=wide), None)
    if not first:
        return dict(call_ms=None, sent="", target="")
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua cutters.pull "):
            return dict(call_ms=ms, sent=",".join(map(str, first[1])), target=cover.kv(body)["to"])
    raise ValueError("missing move")


def additions(crew, sent):
    """Follow any extra worker in both games, even when the number called is unchanged."""
    return tuple(uid for uid in map(int, sent.split(",")) if uid not in crew) if sent else ()


def measure(folder, seconds, prices, modules, *, from_save=False):
    config, seed, _, last = fights.wp.arrivals.source(folder)
    seat = config["candidate_seat"]
    source = Path(config["source"])
    for player in (seat, 3 - seat):
        read = fights.wp.territory_rows.modules
        fights.wp.granary_pairs.check_modules(read(source, player), read(folder, player),
                                             modules if player == seat else ())
    base = fights.wp.territory_rows.control_folder(config)
    control = list(fights.game_log.path_lines(base / "game.log"))
    first = first_step(control, seat, last)
    order_time, crew, origin, destination = first
    save = config["checkpoint"]["at_ms"]
    start = save if from_save else order_time
    end = order_time + 1000 * seconds
    if order_time < save or seconds < 1:
        raise ValueError("invalid sidestep window")
    boundary = start if from_save else order_time + 1
    logs, tick, order = fights.validate(base, folder, seat, boundary, end, None)
    if not from_save and first_step(logs[1], seat, end) != first:
        raise ValueError("different first move")
    orders = [move_description(lines, seat, end - 1, from_save) for lines in logs]
    extra = additions(crew, orders[1]["sent"])
    for label, lines, move in zip(("control", "trial"), logs, orders, strict=True):
        result = dict(seed=seed, seat=seat, trial=folder.name, policy=label, seconds=seconds,
                      start_ms=start, first_ms=order_time, at=origin, destination=destination,
                      crew=",".join(map(str, crew)), size=len(crew), tick_ms=tick, order_ms=order)
        result.update(move)
        if from_save:
            lost = cover.outcomes(lines, seat, start, end - 1, extra)["dead"] if extra else 0
            result.update(extra=",".join(map(str, extra)), extra_dead=lost)
        result.update({"crew_" + k: v for k, v in cover.outcomes(lines, seat, start, end - 1, crew).items()})
        result.update(work(lines, seat, start, end, crew))
        result.update(fights.reach.stops.town.window(lines, seat, start, end, prices))
        yield result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--dispatch", action="store_true", help="also expect changes in dispatch.lua")
    parser.add_argument("--from-save", action="store_true",
                        help="allow a different first move and follow the control IDs from the save"
                             " through the requested time after the control move")
    parser.add_argument("--seconds", nargs="+", type=int, default=[60, 180, 600])
    args = parser.parse_args()
    modules = ["militia.lua"]
    if args.dispatch:
        modules.append("dispatch.lua")
    prices = fights.reach.exchange.prices()
    cases, rows = set(), []
    for folder in args.folders:
        for seconds in args.seconds:
            a, b = measure(folder, seconds, prices, modules, from_save=args.from_save)
            key = a["seed"], a["seat"], a["trial"], seconds
            if key in cases:
                raise ValueError(f"repeated trial {key}")
            cases.add(key)
            rows.extend((a, b))
    with args.output.open("x", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0].keys(), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
