"""Attribute later tower deaths to the last recorded raid or push release."""
from collections import Counter
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_forces as forces
from retreat_audit import fingerprint

costs = forces.costs
log = forces.assault.log


def matches(receipt, expected):
    return (bool(expected) and receipt["result"] == "ok" and int(receipt["n"]) == len(expected)
            and int(receipt["first"]) == expected[0] and receipt["ids"] == fingerprint(expected))


def loss_rows(lines, seat, start, stop, prices):
    active, listed, last, updates = {}, {}, {}, {}
    dead, pending = set(), None
    fields = (".death unit=", "army.roster ", "party.sent ", "party.swap ", "push.sent ", "push.swap ",
              "army.raid done ", "army.push done ", "group gone ", "next.cmd ")
    for line in lines:
        if not any(k in line for k in fields):
            continue
        e = costs.panel.audit.bank.TRACE.match(line)
        if not e or int(e[2]) != seat or int(e[1]) > stop:
            continue
        t, body = int(e[1]), e[3]
        if body.startswith("next next.print "):
            before = {role:active[role] for role in ("raid", "push") if role in active}
            costs.roster(active, body)
            data = log.kv(body)
            if "party.sent " in body or "push.sent " in body:
                listed.setdefault(data["id"], []).extend(data["members"].split(","))
            if "party.swap " in body or "push.swap " in body:
                if data["id"] in listed:
                    ids = listed[data["id"]]
                    ids[:] = [data["new"] if x == data["old"] else x for x in ids]
            for role, (key, roster, size) in before.items():
                if role in active:
                    continue
                ordered = [int(k) for k in listed.pop(key, []) if k not in dead]
                pending = dict(role=role, group=key, sent=size, reason=data.get("why", "gone"),
                               back=data.get("back", ""), release_ms=t, stop="none")
                for uid in roster:
                    last[uid] = pending
                    updates.pop(uid, None)
            continue
        if body.startswith("next next.cmd "):
            fields_cmd = log.kv(body)
            action = body.split()[2]
            if pending and t == pending["release_ms"] and action == "stop":
                if matches(fields_cmd, ordered):
                    pending["stop"] = "confirmed"
                elif fields_cmd["n"] == pending["back"] and fields_cmd["result"] == "ok":
                    pending["stop"] = "size"
            elif fields_cmd.get("first") in last and fields_cmd["result"] == "ok":
                updates[fields_cmd["first"]] = t, action
            pending = None
            continue
        kill = costs.exchange.DEATH.match(body)
        if not kill:
            continue
        d = log.kv(body)
        uid = d.get("id")
        dead.add(uid)
        if (t < start or uid not in last or t - last[uid]["release_ms"] > 300000
                or uid in active.get("departed", ())
                or any(k in active and uid in active[k][1] for k in ("raid", "push"))
                or not d["killer"].startswith(f"{3-seat}:") or not d["killer"].endswith(":t")):
            continue
        bill = Counter()
        costs.exchange.charge(bill, kill[1], prices)
        if bill["military"]:
            issued, cmd = updates.get(uid, ("", ""))
            yield dict(**last[uid], ms=t, elapsed=t-last[uid]["release_ms"], unit=kill[1],
                       uid=uid, goal=d.get("goal",""), distance=d.get("d",""), cost=bill["military"],
                       latest_first_ms=issued, latest_first=cmd, tower=d.get("last",""))


def report(roots, rows):
    prices = costs.exchange.prices()
    for (seed, seat, ms, n), pair in forces.assault.pairs(rows):
        tail = f"At{ms}R{n}" if n else ""
        for source in pair:
            arm = source["policy"]
            path = roots[seat-1] / f"rng{arm}{tail}00" / str(seed)
            lines = list(log.path_lines(path/"game.log"))
            stop = int(source["sample_ms"])
            recorded = list(loss_rows(lines, seat, ms, stop, prices))
            totals = forces.released(lines, seat, ms, stop, prices)
            for role in ("raid", "push"):
                if sum(r["cost"] for r in recorded if r["role"] == role) != totals["after_"+role]:
                    raise ValueError("unreconciled post-release cost")
            for r in recorded:
                yield dict(seed=seed, seat=seat, policy=arm, count=n, start_ms=ms, **r)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("draws", type=Path)
    parser.add_argument("roots", type=Path, nargs=2)
    args = parser.parse_args()
    with args.draws.open() as f:
        results = list(report(args.roots, list(csv.DictReader(f))))
    if not results:
        parser.error("no tower deaths in the five minutes after release")
    writer = csv.DictWriter(sys.stdout, results[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
