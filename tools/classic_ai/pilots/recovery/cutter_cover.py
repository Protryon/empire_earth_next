"""Compare the first local crew with the same citizens before the order changed play."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import joined_fights
import stone_profile
import town_traffic
import retreat_audit

kv = stone_profile.local_duel.game_log.kv


def events(lines, seat, end):
    for line in lines:
        record = stone_profile.worker_orders.EVENT.match(line)
        if record and int(record[2]) == seat and int(record[1]) <= end:
            yield int(record[1]), record[4], record[5].partition(" |")[0]


def moves(lines, seat, end):
    receipts = Counter()
    last = None
    for ms, verb, body in events(lines, seat, end):
        if verb == "next.cmd" and body.startswith("move "):
            r = kv(body)
            if r["result"] == "ok":
                receipts[ms, r["ids"], r["first"], int(r["n"]), r["a"] + "," + r["b"]] += 1
        elif verb == "next.print" and body.startswith("classic_lua cutters.evade "):
            r = kv(body)
            ids = [int(i) for i in r["ids"].split(",")]
            key = ms, retreat_audit.fingerprint(ids), str(ids[0]), len(ids), r["home"]
            if (receipts[key] <= 0 or not 1 <= len(ids) <= 4 or len(set(ids)) != len(ids)
                    or len(ids) != int(r["n"]) or int(r["stock"]) < 1000
                    or int(r["crew"]) < int(r["want"]) + 8 or (last is not None and ms < last + 12000)):
                raise ValueError(f"unexpected local withdrawal or missing move at {ms}")
            receipts[key] -= 1
            last = ms
            yield ms, r, set(ids)


def outcomes(lines, seat, start, stop, ids):
    """Only the original IDs count. Track each person's actual credits after the alarm."""
    lost, resumed = {}, {}
    off_map, combat = set(), set()
    deposits = Counter()
    for ms, verb, body in events(lines, seat, stop):
        if ms < start:
            continue
        if verb == "next.death" and body.startswith(("unit=citizen ", "unit=female_citizen ")):
            r = kv(body)
            unit = int(r["id"])
            if unit in ids:
                if unit in lost or unit in off_map:
                    raise ValueError("repeated cutter death")
                # A citizen who enters a building can be removed from
                # the map with a stale attacker still on the record.
                if stone_profile.local_duel.game_log.off_map_citizen(" " + body + " "):
                    off_map.add(unit)
                else:
                    lost[unit] = ms - start
                    if r.get("killer", "").startswith(f"{3-seat}:"):
                        combat.add(unit)
        elif verb == "next.cmd" and body.startswith("gather "):
            r = kv(body)
            unit = int(r["first"])
            if unit in ids and r["result"] == "ok" and r["n"] == "1":
                resumed.setdefault(unit, ms - start)
        elif verb == "deposit":
            r = kv(body)
            unit = int(r["unit"])
            if unit in ids:
                if unit in lost or unit in off_map:
                    raise ValueError("credit after removal")
                deposits["wood" if r["res"] == "3" else "other"] += int(r["amount"])
    return dict(dead=len(lost), combat_dead=len(combat), off_map=len(off_map),
                first_death_ms=min(lost.values(), default=None), gather_orders=len(resumed),
                last_first_gather_ms=max(resumed.values(), default=None), wood=deposits["wood"],
                other=deposits["other"])


def compare(root, a, b):
    seed, seat, end = a["seed"], int(a["seat"]), int(a["sample_ms"])
    folders = [root / seed / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [(d / "game.log").read_text().splitlines() for d in folders]
    ordinary, trial = [list(moves(lines, seat, end)) for lines in logs]
    if ordinary:
        raise ValueError("the control already shelters cutters")
    start = trial[0][0] if trial else None
    joined_fights.verify_ticks(*[(d / "ticks").read_bytes().splitlines() for d in folders], start)
    if trial:
        first, note, crew = trial[0]
        stop = min(first + 300000, end)
    for r, lines, orders in zip((a, b), logs, (ordinary, trial), strict=True):
        result = dict(seed=seed, seat=seat, control=a["policy"], trial=b["policy"], policy=r["policy"],
                      sample_ms=end, alarms=len(orders), moved=sum(len(row[2]) for row in orders),
                      distinct=len({i for _, _, units in orders for i in units}), first_ms=start,
                      window_ms=stop-first if trial else None, crew=note["ids"] if trial else None,
                      stock=note["stock"] if trial else None, cutters=note["crew"] if trial else None,
                      target=note["want"] if trial else None)
        if trial:
            result.update(outcomes(lines, seat, first, stop, crew))
        result.update({k: r[k] for k in stone_profile.SCORE_KEYS})
        yield result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("panels", type=Path, nargs="+")
    args = p.parse_args()
    rows, keys = [], set()
    for panel in args.panels:
        with panel.open() as stream:
            pairs = town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(pairs, pairs, strict=True):
                key = a["seed"], a["seat"], a["policy"], b["policy"]
                if key in keys:
                    raise ValueError(f"duplicate pair {key}")
                keys.add(key)
                rows.extend(compare(args.root, a, b))
    columns = dict.fromkeys(k for row in rows for k in row)
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(columns), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
