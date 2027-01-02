"""Follow Classic resource ferry passengers from landing through their first deposits."""
import argparse
import csv
from collections import defaultdict
from pathlib import Path
import sys

RESOURCES = {2: "food", 3: "wood", 4: "stone", 5: "gold", 6: "iron"}


def rows(lines):
    """Yield one row per landed worker. Leave unobserved outcomes blank."""
    seed, end = "", 0
    sailing, last = {}, {}
    trips = []
    traced = set()
    for raw in lines:
        if not raw.startswith(("EE-AI ", "EE-GAME ")):
            continue
        _, ms, player, msg = raw.split(None, 3)
        ms = int(ms)
        msg = msg.partition(" |")[0].strip().removeprefix("next next.print classic_lua ")
        msg = msg.removeprefix("next ")
        if msg.startswith("sample "):
            end = max(end, ms)
            continue
        if not msg.startswith(("start ", "cp start ", "ferry.", "next.cmd explore ",
                               "next.death ", "- deposit ")):
            continue
        f = dict(item.split("=", 1) for item in msg.split() if "=" in item)
        if msg.startswith("start "):
            if trips or sailing:
                raise ValueError("pass each game as a separate log")
            seed = f.get("seed", "")
        elif msg.startswith("cp start "):
            if "deposits" in f.get("exp", "").split(","):
                traced.add(player)
        elif msg.startswith("ferry.start "):
            sailing[player] = dict(start_ms=ms, patch=f.get("patch"), kind=f.get("kind"),
                                   ship=f.get("ship"), target=f.get("to"),
                                   jobs=f.get("jobs"), planned=f.get("n"))
        elif msg.startswith("ferry.aborted "):
            sailing.pop(player, None)
        elif msg.startswith("ferry.landed "):
            plan = sailing.pop(player, {})
            if not f.get("ids"):
                continue  # Earlier logs give only the headcount.
            ids = f["ids"].split(",")
            if len(ids) != int(f["n"]) or len(ids) != len(set(ids)):
                raise ValueError(f"invalid ferry roster for {player} at {ms}")
            for worker in ids:
                key = player, worker
                if key in last:
                    last[key]["next_ms"] = ms
                row = dict(seed=seed, player=player, worker=worker, start_ms=None,
                           patch=f.get("patch"), kind=None, ship=None, target=None,
                           jobs=None, planned=None, landed_ms=ms, arrived=len(ids),
                           assigned=f.get("working"), next_ms=None, explore_ms=None,
                           death_ms=None, by=None, receipts=[])
                row.update(plan)
                last[key] = row
                trips.append(row)
        elif msg.startswith("- deposit "):
            traced.add(player)
            row = last.get((player, f["unit"]))
            if row and ms > row["landed_ms"]:
                row["receipts"].append((ms, RESOURCES.get(int(f["res"])), int(f["amount"])))
        elif msg.startswith("next.cmd explore ") and f.get("result") == "ok" and f.get("n") == "1":
            row = last.get((player, f.get("first")))
            if row and row["explore_ms"] is None:
                row["explore_ms"] = ms
        elif msg.startswith("next.death "):
            row = last.get((player, f.get("id")))
            foe = f.get("killer", "-1").partition(":")[0]
            if row and foe not in ("-1", "0", player[1:]):
                row["death_ms"], row["by"] = ms, f["killer"]

    for row in trips:
        receipts = row.pop("receipts")
        recorded = row["player"] in traced
        row["traced"] = int(recorded)
        row["first_ms"] = receipts[0][0] if receipts else None
        cap = min(end, row["next_ms"] or end)
        for minutes in (5, 10):
            stop = row["landed_ms"] + minutes * 60000
            full = stop <= cap
            row[f"observed_{minutes}"] = int(full)
            for event in ("death", "explore"):
                time = row[event + "_ms"]
                row[f"{event}_{minutes}"] = int(time is not None and time <= stop) if full else None
            paid = defaultdict(int)
            for time, kind, amount in receipts:
                if time <= stop:
                    paid[kind] += amount
            row[f"credited_{minutes}"] = sum(paid.values()) if full and recorded else None
            row[f"metal_{minutes}"] = paid["iron"] + paid["gold"] if full and recorded else None
            row[f"requested_{minutes}"] = (paid[row["kind"]]
                                           if full and recorded and row["kind"] else None)
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    writer = None
    for log in parser.parse_args().logs:
        with log.open(encoding="utf-8", errors="replace") as stream:
            for row in rows(stream):
                if writer is None:
                    writer = csv.DictWriter(sys.stdout, fieldnames=list(row), lineterminator="\n")
                    writer.writeheader()
                writer.writerow(row)


if __name__ == "__main__":
    main()
