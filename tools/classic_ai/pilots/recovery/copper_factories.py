"""Why was a requested gun still absent? Verify the observer against every simulation check and event."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import training_receipt
import copper_army_march as march

cf = march.cf
FIELDS = "elapsed open pending sites idle total busy live stock allow reserve room".split()


def observe(original, trial, seat, group, start, dispatch):
    """A snapshot describes an open slot, not a rejected payment or an entire interval."""
    tag = f" p{seat} next next.print classic_lua fort.factory "
    checks, seen = [], set()

    def unmarked():
        for line in trial:
            if tag not in line:
                yield line
                continue
            event = cf.play.pressure.EVENT.match(line)
            if not event or not event[5].startswith("classic_lua fort.factory "):
                raise ValueError("invalid factory event")
            fields = cf.play.KV(event[5].partition(" |")[0])
            if fields["group"] != group:
                continue
            ms, unit, state = int(event[1]), fields["unit"], fields["state"]
            values = {k:int(fields[k]) for k in FIELDS}
            if (ms < start or dispatch and ms > dispatch or ms-start != values["elapsed"]
                    or unit not in march.GUNS or (unit, ms) in seen or state not in ("wait", "early", "time")):
                raise ValueError("wrong request or duplicate sample")
            if (not 0 <= values["idle"] <= values["sites"] or values["open"] <= 0
                    or not all(values[k] in (0, 1) for k in ("busy", "stock", "allow"))):
                raise ValueError("invalid queue or payment flag")
            seen.add((unit, ms))
            checks.append(dict(ms=ms, state=state, unit=unit, **values, short=fields["short"]))

    n = 0
    for n, (a, b) in enumerate(zip(original, unmarked(), strict=True), 1):
        if a != b:
            raise ValueError(f"factory trace changed event {n}")
    if not n or not checks:
        raise ValueError("empty replay or no samples for request")
    return n, checks


def cost_stages(checks):
    live = [x for x in checks if x["live"] == 1 and x["room"] > 0]
    ready = [x for x in live if x["sites"]]
    idle = [x for x in ready if x["idle"]]
    rich = [x for x in idle if x["stock"]]
    allowed = [x for x in rich if x["allow"]]
    return dict(samples=len(checks), tech_room=len(live), factory=len(ready), free=len(idle),
                enough=len(rich), permitted=len(allowed))


def score(banks, requests, observer="readSites"):
    keys, logs = set(), {1:{}, 2:{}}
    for row in requests:
        if row["policy"] != "pikeLine":
            continue
        case = seed, seat, offset = tuple(int(row[k]) for k in ("seed", "seat", "offset"))
        if seat not in logs or case in keys:
            raise ValueError("invalid or repeated case")
        keys.add(case)
        base, trial = (cf.audit.load(banks[seat-1], seed, arm, ("army.lua",), offset, logs[seat],
                                     keep_openings=True) for arm in ("pikeLine", observer))
        if any(g.seat != seat or g.seconds != 9000 for g in (base, trial)):
            raise ValueError("wrong game")
        ticks = march.escort.duel.copper.compare(base.path, trial.path)
        lines = list(cf.audit.LOG.path_lines(base.path/"game.log"))
        start, group, plan = march.first(lines, seat)
        size, at, _, roster = march.issued(lines, seat, start, group)
        if (group != row["group"] or start != int(row["start_ms"]) or at != int(row["march_ms"])
                or size != int(row["requested"]) or len(roster) != int(row["listed"])
                or plan["want"] != row["wanted"]):
            raise ValueError("different release")
        n, checks = observe(lines, cf.audit.LOG.path_lines(trial.path/"game.log"), seat, group, start, at)
        result = dict(seed=seed, seat=seat, offset=offset, group=group, start_ms=start, dispatch_ms=at,
                      wanted=int(row["wanted"]), guns=int(row["guns"]), ticks=ticks, events=n)
        yield result | cost_stages(checks), [result | x for x in checks]
    if not keys:
        raise ValueError("no pikeLine games")


def yard_events(original, observer, seat, end):
    tag = f" p{seat} next next.print classic_lua fort.yard "
    stats = dict(budget=0, no_space=0, budgeted=0, no_worker=0, blocked=0, far=0, tech=0, rejected=0, built=0)

    def clean():
        for line in observer:
            if tag not in line:
                yield line
                continue
            e = cf.play.pressure.EVENT.match(line)
            if not e or not e[5].startswith("classic_lua fort.yard "):
                raise ValueError("malformed site decision")
            cause = cf.play.KV(e[5].partition(" |")[0])["cause"]
            if cause.startswith("rejected_"):
                cause = "rejected"
            if cause not in stats:
                raise ValueError("unknown site decision")
            if int(e[1]) <= end:
                stats[cause] += 1

    n = 0
    for n, (a, b) in enumerate(zip(original, clean(), strict=True), 1):
        if a != b:
            raise ValueError(f"construction trace changed event {n}")
    if not n:
        raise ValueError("empty game")
    return dict(events=n, **stats)


def construction(lines, seat, end):
    out = {"queue_ms": None, "build_ms": None}
    tag = f" p{seat} next next.print classic_lua build."
    for line in lines:
        if tag not in line or " b_siege_factory " not in line:
            continue
        event = cf.play.pressure.EVENT.match(line)
        action = event[5].partition(" |")[0].split()
        if action[:3] not in (["classic_lua", "build.queue", "b_siege_factory"],
                               ["classic_lua", "build.start", "b_siege_factory"]):
            continue
        key = "queue_ms" if action[1] == "build.queue" else "build_ms"
        if out[key] is None:
            out[key] = int(event[1])
    out["started_by_departure"] = int(out["build_ms"] is not None and out["build_ms"] <= end)
    return out


def yards(banks, pairs, march_rows):
    sampled = {(int(r["seed"]), int(r["seat"]), int(r["offset"])):r for r in march_rows if r["policy"] == "pikeLine"}
    seen = {1:{}, 2:{}}
    for case in cf.cases(pairs):
        seed, seat, offset = case
        row = sampled[case]
        base, trial = (cf.audit.load(banks[seat-1], seed, arm, modules, offset, seen[seat], keep_openings=True)
                       for arm, modules in (("pikeLine", ("army.lua",)), ("readYard", ("army.lua", "build.lua"))))
        if any(g.seat != seat or g.seconds != 9000 for g in (base, trial)):
            raise ValueError("wrong game")
        ticks = march.escort.duel.copper.compare(base.path, trial.path)
        lines = list(cf.audit.LOG.path_lines(base.path/"game.log"))
        start, group, _ = march.first(lines, seat)
        _, at, _, _ = march.issued(lines, seat, start, group)
        if group != row["group"] or at != int(row["march_ms"]):
            raise ValueError("wrong march")
        stats = yard_events(lines, cf.audit.LOG.path_lines(trial.path/"game.log"), seat, at)
        if stats["events"] != int(row["events"]) or ticks != int(row["ticks"]):
            raise ValueError("changed army replay")
        yield dict(seed=seed, seat=seat, offset=offset, group=group, start_ms=start, dispatch_ms=at, ticks=ticks,
                   **construction(lines, seat, at), **stats)


def purchases(lines, seat, end):
    """The receipt and the command identify paid training. Departure remains a separate observation."""
    by_id = {}
    with march.escort.exchange.TREE.open() as file:
        for r in csv.DictReader(line for line in file if not line.startswith("#")):
            if r["mUnitClass"] in march.GUNS and r["mMakesUnit"] == "1":
                by_id[int(r["mID"])] = r["mUnitClass"]
    paid = {}
    for line in lines:
        if f" p{seat} next " not in line or not any(s in line for s in ("next.cmd train ", "fort.pay ", "fort.prepaid ")):
            continue
        event = cf.play.pressure.EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        ms, verb = int(event[1]), event[4]
        body = event[5].partition(" |")[0].removeprefix("classic_lua ")
        data = cf.play.KV(body)
        if verb == "next.cmd" and body.startswith("train ") and data["result"] == "ok":
            name = by_id.get(int(data["a"]))
            if name:
                key = ms, name
                paid[key] = paid.get(key, 0) + training_receipt.accepted(data["n"], data["b"])
        elif verb == "next.print" and body.startswith(("fort.pay ", "fort.prepaid ")):
            key = ms, data["name"]
            if key not in paid or paid[key] <= 0:
                raise ValueError("gun purchase without a matching order")
            paid[key] -= 1
            yield ms, data["name"]


def column(banks, pairs, observer, seconds):
    """Allow a change in the time or size of the first request after the factory moved."""
    prices, seen, cases = march.escort.exchange.prices(), {1:{}, 2:{}}, set()
    if seconds < 1:
        raise ValueError("empty window")
    for a, b in zip(pairs[::2], pairs[1::2], strict=True):
        case = seed, seat, offset = tuple(int(a[k]) for k in ("seed", "seat", "offset"))
        if (case in cases or seat not in seen or a["policy"] != "pikeLine" or b["policy"] == a["policy"] or
                any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("unpaired or duplicate game")
        cases.add(case)
        for row, mark, files in ((a, "readLine", ("army.lua",)),
                                 (b, observer, ("army.lua", "build.lua", "units.lua"))):
            arm = row["policy"]
            base, trace = (cf.audit.load(banks[seat-1], seed, name, files, offset, seen[seat], keep_openings=True)
                           for name in (arm, mark))
            if any(g.seat != seat or g.seconds != 9000 for g in (base, trace)):
                raise ValueError("wrong game")
            common = files[1:]
            cf.check_reference(common, *(cf.audit.verified_modules(g.path/"scripts", seat) for g in (base, trace)))
            ticks = march.escort.duel.copper.compare(base.path, trace.path)
            lines = list(cf.audit.LOG.path_lines(base.path/"game.log"))
            found = march.first(lines, seat)
            if not found:
                raise ValueError("no replanned attack")
            start, group, plan = found
            size, at, cancelled, roster = march.issued(lines, seat, start, group)
            if not at or not roster or at + seconds*1000 > int(row["end_ms"])+1:
                raise ValueError("incomplete follow-up")
            events, members = march.observe(lines, cf.audit.LOG.path_lines(trace.path/"game.log"),
                                             seat, group, start, at, roster)
            buys = list(purchases(lines, seat, int(row["end_ms"])))
            battle = march.fight(lines, seat, members, at, at+seconds*1000, prices, group=group)
            yield dict(seed=seed, seat=seat, offset=offset, policy=arm, group=group, start_ms=start,
                       requested=size, wanted=plan["want"], dispatch_ms=at, wait_ms=at-start, events=events,
                       ticks=ticks, listed=len(roster), left=len(members), cancelled=cancelled,
                       first_purchase=buys[0][0] if buys else None, priority_paid=sum(t<=at for t,_ in buys),
                       guns=sum(name in march.GUNS for name in members.values()),
                       phalanxes=sum(name=="inf04_phalanx" for name in members.values()),
                       value=sum(prices[u] for u in members.values()), seconds=seconds, **construction(lines,seat,at),
                       **battle, members="/".join(f"{uid}:{name}" for uid,name in members.items()))
    if not cases:
        raise ValueError("no games")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("banks", type=Path, nargs=2)
    parser.add_argument("march", type=Path, help="verified march CSV or a pikeLine comparison for --column")
    parser.add_argument("output", type=Path)
    parser.add_argument("--observer", default="readSites")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--yards", type=Path, help="compare readYard to pikeLine at these seed, seat, offset rows")
    mode.add_argument("--column", help="name of the treatment's roster observer")
    parser.add_argument("--seconds", type=int, default=300, help="time after departure for --column")
    a = parser.parse_args()
    with a.march.open(newline="") as f:
        if a.column:
            cf.panel.write(a.output, list(column(a.banks, list(csv.DictReader(f)), a.column, a.seconds)))
            return
        if a.yards:
            with a.yards.open(newline="") as q:
                cf.panel.write(a.output, list(yards(a.banks, csv.DictReader(q), csv.DictReader(f))))
            return
        runs = list(score(a.banks, csv.DictReader(f), a.observer))
    cf.panel.write(a.output, [result for result, _ in runs])
    cf.panel.write(a.output.with_suffix(".checks.csv"), [x for _, checks in runs for x in checks])
    print(len(runs), "verified releases")


if __name__ == "__main__":
    main()
