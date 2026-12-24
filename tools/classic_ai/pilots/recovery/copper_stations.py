"""Verify Classic guard destinations, original refusal receipts and arrival samples."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
from copper_panel import audit


def records(lines, seat):
    for line in lines:
        if not line.startswith("EE-AI ") or not any(marker in line for marker in (
                "army.station ", "army.task ", "company.failed ", "print group id=", "print group gone ")):
            continue
        match = audit.bank.TRACE.match(line)
        if match and int(match[2]) == seat and match[3].startswith("next next.print "):
            body = match[3].removeprefix("next next.print ").removeprefix("classic_lua ").partition(" | ")[0]
            yield int(match[1]), body, audit.LOG.kv(body)


def progress(events, start, group, target):
    """Follow one assignment until retasked, disbanded or the last observation."""
    began, arrived, last, count, refusals = None, None, None, 0, []
    for ms, label, row in events:
        if ms < start or row["id"] != group or label.startswith("army.station "):
            continue
        if label.startswith("army.task "):
            if began is not None:
                break
            if ms != start or row["at"] != target or not (" aid " in label or " town " in label):
                raise ValueError(f"wrong guard assignment at {start}")
            began = int(row["units"])
        elif began is None:
            continue
        elif label.startswith("group gone "):
            break
        elif label.startswith("company.failed "):
            if row["at"] != target:
                break
            if row["reason"] == "bad_argument" and row["result"] == "refused":
                refusals.append(ms)
        elif label.startswith("group id="):
            if row["task"] != "defend" or f'{row["tx"]},{row["ty"]}' != target:
                break
            count += 1
            last = ms
            if row["state"] == "arrived" and arrived is None:
                arrived = ms
    if began is None:
        raise ValueError(f"guard order missing at {start}")
    return dict(size=began, destination=target, views=count, arrived_ms=arrived,
                wait_ms=arrived-start if arrived is not None else None, last_ms=last,
                refused=len(refusals), first_refused_ms=refusals[0] if refusals else None,
                last_refused_ms=refusals[-1] if refusals else None)


def assignments(control, change):
    repairs = [(ms, msg) for ms, name, msg in change if name.startswith("army.station ")]
    for i, (ms, msg) in enumerate(repairs):
        group = msg["id"]
        if msg["missing"] == msg["at"]:
            raise ValueError("guard target unchanged")
        after = progress(change, ms, group, msg["at"])
        if not i:
            # Only the first affected assignment shares an identical history.
            before = progress(control, ms, group, msg["missing"])
            if before["size"] != after["size"]:
                raise ValueError("different guard sizes")
            yield dict(first=1, start_ms=ms, group=group, town=msg["town"], policy="home", **before)
        yield dict(first=int(not i), start_ms=ms, group=group, town=msg["town"], policy="station", **after)


def report(root, cases, observers):
    games, guards, seen = [], [], {}
    for seed, offset in cases:
        runs, logs = [], []
        for arm, probe, mods in (("home", "waypoint", ()), ("station", "stationcheck", ("army.lua",))):
            run = audit.load(root, seed, arm, mods, offset, seen, keep_openings=True)
            runs.append(run)
            path = run.path
            if observers:
                replay = audit.load(root, seed, probe, (*mods, "lib/groups.lua"), offset, seen,
                                    keep_openings=True)
                audit.check_replay(run, replay.path, observation="company.failed")
                path = replay.path
            logs.append(list(records(audit.LOG.path_lines(path/"game.log"), run.seat)))
        visits = list(assignments(*logs))
        if not visits:
            audit.check_replay(runs[0], runs[1].path)
        else:
            audit.compare(runs[1], runs[0], earliest=visits[0]["start_ms"])
        pair = list(audit.score(runs, versus="home"))
        for info, events in zip(pair, logs, strict=True):
            failed = sum(name.startswith("company.failed ") and row["reason"] == "bad_argument"
                         for _, name, row in events) if observers else None
            games.append(dict(info, repairs=sum(name.startswith("army.station ") for _, name, _ in events),
                              move_errors=failed))
        for visit in visits:
            if not observers:
                visit.update(refused=None, first_refused_ms=None, last_refused_ms=None)
            guards.append(dict(seed=seed, offset=offset, seat=runs[0].seat, **visit))
    return games, guards


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("cases", nargs="+", help="seed:draws")
    parser.add_argument("--without-observers", action="store_true")
    args = parser.parse_args()
    pairs = [tuple(map(int, item.split(":"))) for item in args.cases]
    if len(set(pairs)) != len(pairs):
        parser.error("duplicate pair")
    games, guards = report(args.root, pairs, not args.without_observers)
    args.output.mkdir(parents=True, exist_ok=True)
    panel.write(args.output/"games.csv", games)
    panel.write(args.output/"guards.csv", guards, ("seed", "offset", "seat"))
