"""Audit unpaid worker orders, compare hiring policies and follow arriving citizens."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import center_exits
import cutter_cover as cover
import labor
import screened_guns as guns
import workforce_balance
import game_log


def survey(path):
    """Count qualifying minute observations using the job target including spares."""
    seat = int(path.name.split("-")[0])
    seed = int(path.parent.name)
    reports = total = large = funded = limited = 0
    receipt = 0
    jobs = None
    lines = game_log.path_lines(path / "game.log")
    for ms, verb, body in cover.events(lines, seat, end=2**63 - 1):
        if verb == "next.cmd" and body.startswith("train "):
            order = cover.kv(body)
            if order["result"] == "ok" and order["a"] in labor.CITIZENS:
                receipt += int(order["n"])
        elif verb == "next.print" and body.startswith("classic_lua labor.jobs "):
            if jobs is not None:
                raise ValueError("duplicate jobs report")
            jobs = ms, cover.kv(body)
        elif verb == "next.print" and body.startswith("classic_lua t="):
            if jobs is None or jobs[0] != ms:
                raise ValueError(f"missing jobs at {ms}")
            state = cover.kv(body)
            workers, _ = labor.worker_counts(state, jobs[1])
            reports += 1
            if int(state["e"]) >= 2:
                total += 1
                if int(jobs[1]["land_target"]) - workers >= 20:
                    large += 1
                    pop, cap = map(int, state["pop"].split("/"))
                    if cap - pop >= 20 and int(state["stock"].split("/")[0]) >= 1000:
                        funded += 1
                        limited += receipt < 3
            jobs = None
            receipt = 0
    if jobs is not None or reports == 0:
        raise ValueError(f"empty or incomplete job reports for {path}")
    return dict(seed=seed, seat=seat, samples=total, large=large, space_food=funded, under_three=limited)


def observed(lines, seed, seat):
    last = None
    for line in lines:
        if "classic_lua labor.pay " not in line:
            continue
        msg = labor.worker_orders.EVENT.match(line)
        if not msg or int(msg[2]) != seat or msg[4] != "next.print":
            continue
        ms = int(msg[1])
        data = game_log.kv(msg[5].partition(" |")[0])
        fields = {k: int(data[k]) for k in "miss on paid wait room sites idle food hold income trained".split()}
        if ((last is not None and ms <= last) or fields["miss"] < 10 or fields["on"] not in (0, 1)
                or not 0 <= fields["idle"] <= fields["sites"]
                or not 0 <= fields["trained"] <= max(0, fields["room"])):
            raise ValueError(f"invalid workforce report at {ms}")
        yield dict(seed=seed, seat=seat, ms=ms, **fields, why=data["why"])
        last = ms


def observe(control, replay):
    """Reading the target early can move the same job report ahead of a purchase."""
    seat = int(replay.name.split("-")[0])
    ticks = (control / "ticks").read_bytes()
    if not ticks or ticks != (replay / "ticks").read_bytes():
        raise ValueError("worker observation changed the simulation")
    prefix = f" p{seat} next next.print classic_lua "
    # Counting accessible jobs queries dispatch. It may print the same
    # throttled gathering warning at a different step. Keep all orders.

    def history(lines):
        jobs, other = [], []
        for line in lines:
            if prefix + "labor.jobs " in line:
                jobs.append(line.partition(" |")[0])
            elif prefix + "labor.pay " not in line and prefix + "dispatch.hold task=gather " not in line:
                other.append(line)
        return jobs, other

    lines = list(game_log.path_lines(replay / "game.log"))
    if history(game_log.path_lines(control / "game.log")) != history(lines):
        raise ValueError("worker observation changed commands or job counts")
    yield from observed(lines, int(replay.parent.name), seat)


def budget(lines, seat, start, stop):
    """Use an exclusive cutoff shared with the military window."""
    data = labor.measure(lines, seat, start, stop - 1)
    jobs = workforce_balance.staffing(lines, seat, start, stop - 1)
    payments = []
    for ms, verb, body in cover.events(lines, seat, stop - 1):
        if ms >= start and verb == "next.cmd" and body.startswith("research "):
            event = game_log.kv(body)
            if event["result"] == "ok" and 2 <= int(event["a"]) <= 14:
                payments.append(ms)
    return dict(orders=data["orders"], cancels=data["cancels"], short=data["short_steps"],
                ages=len(payments), pay_ms=payments[0] if payments else None,
                reported=jobs["samples"], gaps=jobs["large"], missing=jobs["missing"],
                jobs=jobs["land_target"], staff=jobs["workers_sample"])


def window(trial, seconds, prices):
    cfg = guns.wp.arrivals.source(trial)[0]
    control = guns.wp.territory_rows.control_folder(cfg)
    records = guns.measure(trial, seconds, prices, changed=["purchasing.lua"])
    for path, row in zip((control, trial), records, strict=True):
        start = row["start_ms"]
        logs = list(game_log.path_lines(path / "game.log"))
        yield row | budget(logs, row["seat"], start, start + seconds * 1000)


def arrivals(lines, seat, start, stop):
    """First sightings include older orders that completed after the first changed command."""
    _, group = center_exits.decisions(lines, seat, start, stop - 1)
    by_id = {r["unit"]: r for r in group}
    lost = []
    wood = ships = moving = heavy = idle = 0
    old = sent = alert = risk = 0
    for ms, verb, body in cover.events(lines, seat, stop - 1):
        if ms < start:
            continue
        if verb == "next.print" and body.startswith("classic_lua labor.center "):
            fields = cover.kv(body)
            sent += 1
            alert += int(fields["recent"])
            risk += int(fields["risk"])
        elif verb == "next.death" and body.startswith(("unit=citizen ", "unit=female_citizen ")):
            fields = cover.kv(body)
            if int(fields["x"]) < 0 or not fields["killer"].startswith(f"{3 - seat}:"):
                continue
            person = by_id.get(int(fields["id"]))
            if person is None:
                old += 1
            else:
                lost.append(person)
                wood += fields["doing"] == "wood"
                idle += fields["doing"] == "idle"
                moving += fields["now"] == "move"
                ships += fields["killer"].endswith(":n")
                heavy += fields["doing"] == "wood" and int(fields["foes"].split("/")[0]) >= 8
    return dict(sent=sent, at_risk=risk, alert=alert, arrivals=len(group),
                unsafe=sum(r["risk"] for r in group), recent=sum(r["recent"] for r in group),
                useful=sum(r["amount"] > 0 for r in group), amount=sum(r["amount"] for r in group),
                old_dead=old, new_dead=len(lost), unsafe_dead=sum(r["risk"] for r in lost),
                fast_dead=sum(r["death_ms"] - r["seen_ms"] < 60000 for r in lost),
                dead_empty=sum(r["amount"] == 0 for r in lost),
                hit_wood=wood, hit_idle=idle, moving=moving, ship=ships, wood_eight=heavy)


def exits(control, replay, start, stop):
    seat, label = replay.name.split("-", 1)
    seat = int(seat)
    if seat not in (1, 2) or start >= stop:
        raise ValueError("expected an active seat and a nonempty interval")
    center_exits.verify(control, replay, seat)
    ticks = (control / "ticks").read_bytes().splitlines()
    if not ticks or int(cover.kv(ticks[-1].decode())["ms"]) < stop - 1:
        raise ValueError("incomplete worker observation")
    rows = list(game_log.path_lines(replay / "game.log"))
    # Also check the exact center receipts and any restores around an epoch.
    center_exits.arrivals.measure(rows, seat, stop - 1)
    return dict(seed=int(replay.parent.name), seat=seat, policy=label, at_ms=start, end_ms=stop,
                **arrivals(rows, seat, start, stop))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    actions = parser.add_subparsers(dest="mode", required=True)
    for mode in ("observe", "exits"):
        cmd = actions.add_parser(mode)
        cmd.add_argument("control", type=Path)
        cmd.add_argument("replay", type=Path)
        if mode == "exits":
            cmd.add_argument("start", type=int)
            cmd.add_argument("stop", type=int)
    actions.add_parser("survey").add_argument("games", nargs="+", type=Path)
    trials = actions.add_parser("window")
    trials.add_argument("trials", nargs="+", type=Path)
    trials.add_argument("--seconds", nargs="+", type=int, required=True)
    args = parser.parse_args()
    if args.mode == "survey":
        results = [survey(path) for path in args.games]
    elif args.mode == "observe":
        results = list(observe(args.control, args.replay))
    elif args.mode == "exits":
        results = [exits(args.control, args.replay, args.start, args.stop)]
    else:
        prices = guns.reach.exchange.prices()
        results = [row for path in args.trials for secs in args.seconds for row in window(path, secs, prices)]
    if not results:
        parser.error("no worker observations in this replay")
    with args.output.open("x", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=results[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)


if __name__ == "__main__":
    main()
