"""Audit which citizens Classic sent against one or two visible raiders."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import sim_oracle
import territory_rows
import worker_orders


def rallies(lines, seat, end, rosters=None, *, dispatch_ms=None):
    """Check accepted attacks and link deaths to the latest observed selection."""
    rows, selected, members = [], {}, []
    pending = None
    fight = False
    ids = set()
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if dispatch_ms is not None and ms != dispatch_ms:
            continue
        if pending is not None and pending["ms"] != ms:
            raise ValueError(f"incomplete militia dispatch at {pending['ms']}")
        if verb == "next.death" and body.startswith("unit=citizen "):
            d = game_log.kv(body)
            last = selected.pop(int(d["id"]), None)
            killer = int(d["killer"].split(":")[0])
            if last and 0 <= ms - last["ms"] <= 60_000 and killer > 0 and killer != seat:
                last["deaths_1m"] += 1
        elif verb == "next.print" and body.startswith("classic_lua militia.rally "):
            if pending:
                raise ValueError(f"overlapping dispatches at {ms}")
            d = game_log.kv(body)
            reported = {k: int(d[k]) if k in d else None for k in ("force", "hp", "attack")}
            data = {k: int(d[k]) for k in ("victim", "raiders", "towers", "covered", "mobile",
                                          "soldiers", "nearby", "sent", "only")}
            if (data["raiders"] not in (1, 2) or data["raiders"] != len(d["classes"].split("/"))
                    or not 0 <= data["sent"] <= data["nearby"] or not 0 <= data["covered"] <= data["raiders"]
                    or data["only"] and data["sent"] or data["covered"] and not data["towers"]):
                raise ValueError(f"invalid militia decision at {ms}")
            pending = dict(ms=ms, xy=d["xy"], classes=d["classes"], **data, **reported,
                           commands=0, victim_selected=0, deaths_1m=0, follow_ms=min(60_000, end-ms))
            rows.append(pending)
            fight = False
            ids = set()
        elif verb == "next.print" and body.startswith("classic_lua militia fight "):
            d = game_log.kv(body)
            if dispatch_ms is not None:
                # The live script has the counts and accepted commands, without
                # the extra observer log listing tower and victim information.
                if rows:
                    raise ValueError(f"multiple militia fights at {ms}")
                pending = dict(ms=ms, sent=int(d["citizens"]), soldiers=int(d["soldiers"]),
                               raiders=int(d["raiders"]), commands=0, deaths_1m=0)
                rows.append(pending)
            if not pending:
                continue
            if fight or any(pending[k] != int(d[name]) for k, name in (
                    ("sent", "citizens"), ("soldiers", "soldiers"), ("raiders", "raiders"))):
                raise ValueError(f"militia roster mismatch at {ms}")
            fight = True
            if pending["sent"] + pending["soldiers"] == 0:
                pending = None
        elif not pending:
            continue
        elif verb == "next.members":
            d = game_log.kv(body)
            members.append((ms, body.split()[0], d["ids"], tuple(map(int, d["units"].split(",")))))
        elif verb == "next.cmd":
            d = game_log.kv(body)
            if not fight or not body.startswith("attack ") or d["result"] != "ok":
                raise ValueError(f"expected accepted attack at {ms}")
            if members:
                ordered = worker_orders.selection(members, ms, "attack", d)
            elif d["n"] == "1":
                ordered = [int(d["first"])]
            else:
                raise ValueError(f"missing attack membership at {ms}")
            members.clear()
            if ids.intersection(ordered):
                raise ValueError(f"duplicate attacker at {ms}")
            ids.update(ordered)
            pending["commands"] += 1
            total = pending["sent"] + pending["soldiers"]
            if len(ids) > total:
                raise ValueError(f"extra attackers at {ms}")
            if len(ids) == total:
                if "victim" in pending:
                    pending["victim_selected"] = int(pending["victim"] in ids)
                selected.update(dict.fromkeys(ids, pending))
                if rosters is not None:
                    rosters[ms] = ids
                pending = None
    if pending or members:
        raise ValueError("truncated militia order")
    return rows


def follow(lines, seat, ms, end, roster):
    """Count the same citizens in both histories, even after their orders change."""
    lost = set()
    moved = None
    workers = None
    for t, verb, body in metal_crews.events(lines, seat, end):
        if t < ms:
            continue
        if t == ms and verb == "next.print" and body.startswith("classic_lua militia run "):
            workers = int(game_log.kv(body)["citizens"])
        if t == ms and workers and moved is None and verb == "next.cmd" and body.startswith("move "):
            d = game_log.kv(body)
            if d["result"] != "ok" or int(d["n"]) != workers:
                raise ValueError(f"withdrawal receipt mismatch at {ms}")
            moved = workers
        if verb == "next.death" and body.startswith("unit=citizen ") and not game_log.off_map_citizen(body):
            d = game_log.kv(body)
            killer = int(d["killer"].split(":")[0])
            if killer > 0 and killer != seat and int(d["id"]) in roster:
                lost.add(int(d["id"]))
    if workers and moved is None:
        raise ValueError(f"missing withdrawal command at {ms}")
    return len(lost), moved


def game(folder, change=None):
    cfg, seed, start, end = arrivals.source(folder)
    seat = cfg["candidate_seat"]
    original = territory_rows.control_folder(cfg)
    source = sim_oracle.tick_lines(original / "ticks")
    watch = sim_oracle.tick_lines(folder / "ticks")
    if (len(source) != cfg["checkpoint"]["ticks"] or not watch or watch != source[:len(watch)]
            or int(watch[-1][1]["ms"]) < end - 1000 or sim_oracle.tick_gap(folder / "ticks", watch)):
        raise ValueError(f"changed or incomplete observer on {seed}")
    rosters = {}
    log = folder / "game.log"
    rows = rallies(game_log.path_lines(log), seat, end, rosters)
    header = dict(seed=seed, seat=seat, start_ms=start, end_ms=end, matched_ticks=len(watch))
    if not change:
        for r in rows:
            yield dict(**header, **r)
        return
    other, n, begin, stop = arrivals.source(change)
    if ((n, begin) != (seed, start) or any(cfg[k] != other[k] for k in ("source", "checkpoint", "candidate_seat"))):
        raise ValueError(f"inconsistent matching game for {seed}")
    trial = sim_oracle.tick_lines(change / "ticks")
    stop = min(end, stop)
    if not trial or int(trial[-1][1]["ms"]) < stop - 1000 or sim_oracle.tick_gap(change / "ticks", trial):
        raise ValueError(f"incomplete comparison for {seed}")
    first = next((int(x[1]["ms"]) for x, y in zip(watch, trial) if x != y), None)
    event = next((r for r in rows if r["sent"] and (r["force"] or 0) > 2 and r["ms"] <= stop), None)
    if not event:
        if first and first <= stop:
            raise ValueError(f"unexplained earlier change on {seed}")
        return
    ms = event["ms"]
    if not first or not 0 <= first - ms <= 1000:
        raise ValueError(f"decision did not match the first changed tick on {seed}")
    limit = min(ms + 60_000, stop)
    a, _ = follow(game_log.path_lines(log), seat, ms, limit, rosters[ms])
    b, pulled = follow(game_log.path_lines(change / "game.log"), seat, ms, limit, rosters[ms])
    yield dict(**header, ms=ms, first_change_ms=first, visible=event["raiders"], force=event["force"],
               mobilized=event["sent"], withdrew=pulled, observed_ms=limit-ms, original_deaths=a, trial_deaths=b)


def direct(position, original, changed):
    """Check the first changed second in a complete, previously paired game."""
    seed, seat = int(position["seed"]), int(position["seat"])
    first = int(position["first_changed_tick_ms"])
    log = changed / str(seed) / "game.log"
    old = original / str(seed) / "game.log"
    (ms, body), = ((t, text) for t, verb, text in metal_crews.events(game_log.path_lines(log), seat, first)
                   if first - t <= 1000 and verb == "next.print"
                   and text.startswith("classic_lua militia.count "))
    report = game_log.kv(body)
    visible, force = int(report["visible"]), int(report["force"])
    rosters = {}
    event, = rallies(game_log.path_lines(old), seat, ms, rosters, dispatch_ms=ms)
    if not (0 < visible <= 2 < force and event["raiders"] == visible and event["sent"]):
        raise ValueError(f"inconsistent first dispatch on {seed}")
    limit = min(ms + 60_000, int(position["last_sample_ms"]))
    a, _ = follow(game_log.path_lines(old), seat, ms, limit, rosters[ms])
    b, pulled = follow(game_log.path_lines(log), seat, ms, limit, rosters[ms])
    if not pulled:
        raise ValueError(f"expected retreat on {seed}")
    return dict(seed=seed, seat=seat, ms=ms, first_change_ms=first, visible=visible, force=force,
                mobilized=event["sent"], withdrew=pulled, observed_ms=limit-ms, original_deaths=a, trial_deaths=b)


def nearby_results(lines, seat, ms, end, roster):
    """Worker losses and deposits after the dispatch, through the same cutoff on each side."""
    deaths = deposits = crew_deposits = calls = 0
    last_call = None
    for t, verb, body in metal_crews.events(lines, seat, end):
        if t < ms:
            continue
        if verb == "next.death" and body.startswith("unit=citizen ") and not game_log.off_map_citizen(body):
            deaths += f" killer={3-seat}:" in body
        elif verb == "deposit":
            entry = game_log.kv(body)
            amount = int(entry["amount"])
            deposits += amount
            if int(entry["unit"]) in roster:
                crew_deposits += amount
        elif verb == "next.print" and body.startswith("classic_lua militia.cover "):
            calls += 1
            last_call = t
    return dict(losses=deaths, deposits=deposits, crew_deposits=crew_deposits, calls=calls, last_call=last_call)


def coverage(before, after, seat, ms, end, report):
    """Follow the original attack roster when towers take over from citizens."""
    old, current = {}, {}
    launch, = rallies(before, seat, ms, old, dispatch_ms=ms)
    trial, = rallies(after, seat, ms, current, dispatch_ms=ms)
    n, workers, soldiers = (int(report[k]) for k in ("raiders", "crew", "soldiers"))
    if (n not in (1, 2) or any(r["raiders"] != n or r["soldiers"] != soldiers for r in (launch, trial))
            or not 0 < launch["sent"] <= workers or trial["sent"] or not current.get(ms, set()) <= old[ms]):
        raise ValueError(f"inconsistent covered dispatch at {ms}")
    original = old[ms] - current.get(ms, set())
    limit = min(ms + 60_000, end)
    deaths, _ = follow(before, seat, ms, limit, original)
    changed, _ = follow(after, seat, ms, limit, original)
    summary = {}
    for key, rows in (("original", before), ("trial", after)):
        for k, v in nearby_results(rows, seat, ms, end, original).items():
            summary[f"{key}_{k}"] = v
    return dict(xy=report["at"], raiders=n, eligible=workers, soldiers=soldiers,
                spared=launch["sent"], observed_ms=limit - ms, original_deaths=deaths, trial_deaths=changed,
                town_ms=end - ms, **summary)


def covered(position, original, changed):
    seed, seat = int(position["seed"]), int(position["seat"])
    first = int(position["first_changed_tick_ms"])
    old, log = (root / str(seed) / "game.log" for root in (original, changed))
    (ms, body), = ((t, text) for t, verb, text in metal_crews.events(game_log.path_lines(log), seat, first)
                   if first - t <= 1000 and verb == "next.print" and text.startswith("classic_lua militia.cover "))
    end = min(ms + 600_000, int(position["last_sample_ms"]))
    if end < ms:
        raise ValueError(f"coverage after the matched window on {seed}")

    def part(filename):
        return [line for line in game_log.path_lines(filename)
                if line.startswith("EE-AI ") and ms <= int(line.split(maxsplit=2)[1]) <= end]

    data = coverage(part(old), part(log), seat, ms, end, game_log.kv(body))
    return dict(seed=seed, seat=seat, ms=ms, first_change_ms=first, **data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observers", type=Path, nargs="*")
    parser.add_argument("--pair", type=Path, nargs=2, action="append", metavar=("OBSERVER", "TRIAL"),
                        help="follow the first affected roster in two games")
    parser.add_argument("--direct", type=Path, nargs=3, metavar=("POSITIONS", "BEFORE", "AFTER"),
                        help="trace the first change in pairs of complete games")
    parser.add_argument("--covered", type=Path, nargs=3, metavar=("POSITIONS", "BEFORE", "AFTER"),
                        help="trace workers kept out of a fight covered by towers")
    args = parser.parse_args()
    if sum(map(bool, (args.pair, args.observers, args.direct, args.covered))) != 1:
        parser.error("choose one of observers, matched pairs or complete games")
    if args.direct or args.covered:
        positions, before, after = args.direct or args.covered
        read = direct if args.direct else covered
        with positions.open(newline="") as stream:
            rows = [read(r, before, after) for r in csv.DictReader(stream)
                    if r["policy"] != "control" and r["first_changed_tick_ms"]]
    else:
        runs = args.pair or [(f, None) for f in args.observers]
        rows = [r for a, b in runs for r in game(a, b)]
    if not rows or len(rows) != len({(r["seed"], r["seat"], r["ms"]) for r in rows}):
        parser.error("empty or duplicate observations")
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
