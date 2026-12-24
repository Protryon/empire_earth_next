"""Match observed group orders to later tower losses in replayed training games."""
from collections import Counter
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_battle_losses import exchange, panel
from retreat_audit import fingerprint

MARKER = "next next.print classic_lua company.sent "
MISSING = dict(source="", role="", task="", state="", mission=None, at="", size=None, aim="", group=None,
               sent_ms=None, verb="", a=None, b=None)


def bind(parts, ms, verb, receipt):
    """Check the diagnostic against the engine's ordered selection. Do not infer partial orders."""
    members = []
    for time, data in parts:
        if (ms != time or int(data["start"]) != 1+len(members)
                or any(data[k] != parts[0][1][k] for k in data if k not in ("start", "ids"))):
            raise ValueError("discontinuous group order")
        members.extend(map(int, data["ids"].split(",")))
    if len(set(members)) != len(members) or len(members) != int(data["n"]):
        raise ValueError("incomplete or duplicate group members")
    if receipt["result"] != "ok":
        return (), None
    if verb not in ("attack", "move") or not 0 < int(receipt["n"]) <= len(members):
        raise ValueError(f"unexpected command at {ms}")
    first = int(receipt["first"])
    if int(receipt["n"]) == 1:
        # A class upgrade can replace a unit between roster maintenance
        # and admission. The engine receipt supplies the actual single id.
        members = [first]
    if len(members) != int(receipt["n"]) or members[0] != first or fingerprint(members) != receipt["ids"]:
        if int(receipt["n"]) == 1:
            raise ValueError(f"wrong single-id checksum at {ms}")
        return (), "opaque"
    return members, dict({k: data[k] for k in ("source", "role", "task", "state", "mission", "at", "size", "aim")},
                         group=data["id"], sent_ms=ms, verb=verb, a=receipt["a"], b=receipt["b"])


def observe(lines, seat, begin, stop, prices, skipped=None):
    last, parts, opaque = {}, [], -1
    for line in lines:
        if not line.startswith("EE-AI ") or not any(item in line for item in (MARKER, "next.cmd ", ".death unit=")):
            continue
        event = panel.audit.bank.TRACE.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > stop:
            continue
        ms, body = int(event[1]), event[3]
        data = panel.audit.LOG.kv(body)
        if parts and (parts[0][0] != ms or (body.startswith(MARKER) and data["start"] == "1")
                      or (body.startswith("next next.cmd ") and body.split()[2] not in ("attack", "move"))):
            # Some requests end before trace_cmd. Never bind a later
            # receipt to them. Still check every chunk of the request.
            time, request = parts[0]
            bind(parts, time, "", {"result": "absent"})
            if skipped is not None:
                skipped.append(dict(ms=time, **{k: request[k] for k in ("source", "id", "role", "task", "mission",
                                                                        "at", "size", "n")}))
            parts = []
        if body.startswith(MARKER):
            parts.append((ms, data))
        elif body.startswith("next next.cmd "):
            verb = body.split()[2]
            if parts:
                members, order = bind(parts, ms, verb, data)
                parts = []
                if order == "opaque":
                    opaque = ms
                    last.pop(int(data["first"]), None)
                for unit in members:
                    last[unit] = order
            elif data.get("result") == "ok" and verb in ("move", "attack", "stop"):
                # At least the first id is known for orders from uninstrumented modules.
                last.pop(int(data["first"]), None)
        elif ms >= begin and (match := exchange.DEATH.match(body)):
            who, cls, kind = data["killer"].split(":")
            if who != str(3-seat) or kind != "t":
                continue
            cost = Counter()
            exchange.charge(cost, match[1], prices)
            if not cost["military"]:
                continue
            order = last.get(int(data["id"]), MISSING)
            yield dict(ms=ms, unit=match[1], victim=data["id"], goal=data["goal"], x=data["x"], y=data["y"],
                       d=data["d"], tower=cls, killer=data["last"], cost=cost["military"], **order,
                       age_ms=ms-order["sent_ms"] if order["sent_ms"] is not None else None,
                       intervening_uncertain=int(order["sent_ms"] is None or order["sent_ms"] <= opaque),
                       same_tower=int(order["verb"] == "attack" and order["a"] == data["last"]))
    if parts:
        raise ValueError("missing order receipt")


def report(root, cases, records, trial="measured", skipped=None):
    seen, prices = {}, exchange.prices()
    for seed, off in cases:
        for arm, observer, mods in (("home", "watchhome", ()), (trial, "watchpaid", ("units.lua",))):
            run = panel.audit.load(root, seed, arm, mods, off, seen)
            replay = panel.audit.load(root, seed, observer, (*mods, "army.lua", "lib/groups.lua"), off, seen)
            panel.audit.check_replay(run, replay.path, observation="company.sent")
            record, = (r for r in records if r["trial"] == trial and r["policy"] == arm and int(r["seed"]) == seed
                       and int(r["offset"]) == off and int(r["seat"]) == run.seat
                       and r["side"] == "own" and r["phase"] == "later")
            start, stop = int(record["first_ms"])+600_000, int(record["sample_ms"])
            missed = []
            rows = list(observe(panel.audit.LOG.path_lines(replay.path/"game.log"), run.seat, start, stop, prices, missed))
            if skipped is not None:
                skipped.extend(dict(seed=seed, seat=run.seat, policy=arm, offset=off, **r) for r in missed)
            if sum(r["cost"] for r in rows) != int(record["tower"]):
                raise ValueError("tower losses disagree")
            for row in rows:
                yield dict(seed=seed, seat=run.seat, policy=arm, offset=off, begin_ms=start, sample_ms=stop, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("casualties", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("cases", nargs="+", help="seed:offset")
    parser.add_argument("--trial", default="measured")
    parser.add_argument("--skipped", type=Path)
    args = parser.parse_args()
    skipped = []
    pairs = [tuple(map(int, case.split(":"))) for case in args.cases]
    if len(set(pairs)) != len(pairs):
        parser.error("duplicate case")
    with args.casualties.open() as f:
        data = list(report(args.root, pairs, list(csv.DictReader(f)), args.trial, skipped))
    panel.write(args.output, data)
    if args.skipped:
        panel.write(args.skipped, skipped,
                    "seed seat policy offset ms source id role task mission at size n".split())
