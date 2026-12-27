"""Follow the same workers through the first herd withdrawal, even if their next job changes."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_alarms
import exchange
import joined_fights
import local_bank
import retreat_audit
import town_traffic


def facts(lines, seat, start, stop):
    for line in lines:
        if f" p{seat} " not in line or not (event := local_bank.TRACE.match(line)):
            continue
        ms = int(event[1])
        if start <= ms < stop:
            yield ms, event[3].partition(" |")[0]


def intervention(lines, seat, end):
    loss, cause, move, crew = None, None, None, ()
    deaths = {}
    for ms, body in facts(lines, seat, 0, end + 1):
        if loss is not None and ms > loss + 5_000:
            break
        if "next.death unit=citizen " in body:
            data = local_bank.duel.game_log.kv(body)
            deaths[int(data["id"])] = ms, data["killer"]
        elif loss is None and "next.print classic_lua herd.loss " in body:
            worker = int(local_bank.duel.game_log.kv(body)["worker"])
            cause = deaths.get(worker)
            if not cause or ms - cause[0] > 5_000 or not cause[1].startswith(f"{3-seat}:"):
                raise ValueError("unconfirmed fatal hit")
            loss = ms
            cause = worker, *cause
        elif loss is not None and body.startswith("next next.cmd "):
            move = (ms, local_bank.duel.game_log.kv(body)) if body.startswith("next next.cmd move ") else None
        elif loss is not None and "next.print classic_lua herd.return " in body:
            record = local_bank.duel.game_log.kv(body)
            crew = tuple(map(int, record["crew"].split(",")))
            if not move or move[0] != ms or record["result"] != "ok" or cause[0] in crew:
                raise ValueError("missing herd move")
            cmd = move[1]
            if (cmd["result"] != "ok" or int(cmd["n"]) != len(crew) or len(set(crew)) != len(crew)
                    or int(cmd["first"]) != crew[0] or cmd["ids"] != retreat_audit.fingerprint(crew)
                    or record["at"] != cmd["a"] + "," + cmd["b"]):
                raise ValueError("different crew or destination")
            break
    return loss, cause, crew


def outcome(lines, seat, start, stop, crew, prices):
    totals = copper_alarms.window(lines, seat, start, stop, prices)
    counts = Counter()
    returned = set()
    for _, body in facts(lines, seat, start, stop):
        if body.startswith("- deposit "):
            fields = local_bank.duel.game_log.kv(body)
            amount = int(fields["amount"])
            if fields["res"] == "2":
                counts["food"] += amount
            unit = int(fields["unit"])
            if unit in crew and amount > 0:
                returned.add(unit)
                counts["delivered"] += amount
        elif body.startswith("next next.death unit=citizen "):
            fields = local_bank.duel.game_log.kv(body)
            if int(fields["id"]) in crew:
                counts["dead"] += 1
            if fields["killer"].startswith(f"{3-seat}:") and fields["doing"] == "hunt":
                counts["hunters"] += 1
    return dict(dead=counts["dead"], returned=len(returned), delivered=counts["delivered"],
                hunters=counts["hunters"], food=counts["food"],
                **{k: totals[k] for k in ("civilians", "enemy_civilians", "exchange", "delivered_no_wood", "net_no_wood")})


def match_crew(row, at, cause, crew):
    if crew or row["at_ms"] != str(at or "") or row["worker"] != str(cause[0] if cause else ""):
        raise ValueError("expected the same loss with no recall")
    return tuple(map(int, row["crew"].split()))


def compare(root, a, b, prices, reference=None):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(local_bank.duel.game_log.path_lines(d / "game.log")) for d in paths]
    interventions = [intervention(lines, seat, end) for lines in logs]
    if interventions[0][0] is not None:
        raise ValueError("unexpected herd intervention in control")
    at, cause, crew = interventions[1]
    if reference is not None:
        crew = match_crew(reference[a["seed"], a["seat"], a["policy"]], at, cause, crew)
    joined_fights.verify_ticks(*[(d / "ticks").read_bytes().splitlines() for d in paths], at)
    if cause:
        worker, when, killer = cause
        if not any(body.startswith("next next.death unit=citizen ") and f" id={worker} " in body + " "
                   and f" killer={killer} " in body + " " for _, body in facts(logs[0], seat, when, when+1)):
            raise ValueError("different first victim in control")
    for row, lines in zip((a, b), logs, strict=True):
        result = dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, at_ms=at, worker=cause[0] if cause else None, crew=" ".join(map(str, crew)))
        for seconds in (300, 600, 1200):
            if at is None or at + seconds*1000 > end:
                continue
            data = outcome(lines, seat, at, at+seconds*1000, crew, prices)
            result.update({f"{k}_{seconds}": v for k, v in data.items()})
        yield result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("panels", nargs="+", type=Path)
    parser.add_argument("--cohorts", type=Path, help="use the first withdrawal crew when testing a ban alone")
    args = parser.parse_args()
    reference = None
    if args.cohorts:
        reference = {}
        with args.cohorts.open() as stream:
            for row in csv.DictReader(stream):
                if row["policy"] != row["control"]:
                    continue
                key = row["seed"], row["seat"], row["control"]
                if key in reference:
                    raise ValueError("ambiguous reference crew")
                reference[key] = row
    prices, rows = exchange.prices(), []
    for path in args.panels:
        with path.open() as stream:
            it = town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(it, it, strict=True):
                rows.extend(compare(args.root, a, b, prices, reference))
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(dict.fromkeys(k for r in rows for k in r)), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
