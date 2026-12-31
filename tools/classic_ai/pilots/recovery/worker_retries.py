"""Find repeated gather or garrison orders before the worker's first delivery.

Use a Prehistoric start with EE_AI_EXP=deposits. The all-worker ledger
includes fishing boats. Look at kind before attributing a retry to a
land exit. A new order alone cannot show that the worker is stuck.
"""
import argparse
import csv
from dataclasses import asdict, dataclass
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import worker_orders
from local_bank import fishing_classes

game_log = worker_orders.game_log


@dataclass
class Worker:
    worker: int
    first_order_ms: int | None = None
    first_site: int | None = None
    before_first_delivery: int = 0
    gather: int = 0
    garrison: int = 0
    exit_ms: int | None = None
    at: str = ""
    exit_site: int | None = None
    first_delivery_ms: int | None = None
    deliveries: int = 0
    credited: int = 0
    metal: int = 0
    combat_death_ms: int | None = None
    entered_ms: int | None = None
    kind: str = "unknown"


def ledger(lines, player, through_ms):
    records = {}
    boats = set()
    gathering = {}
    parts = []
    traced = False

    def worker(uid):
        if uid not in records:
            records[uid] = Worker(uid)
        return records[uid]

    for line, deleted in game_log.with_deletions(lines):
        match = worker_orders.EVENT.match(line)
        if deleted or not match or int(match[2]) != player:
            continue
        ms = int(match[1])
        if ms > through_ms:
            break
        manager, verb, body = match[3], match[4], match[5]
        if manager == "cp" and verb == "start":
            traced = "deposits" in game_log.kv(body).get("exp", "").split(",")
        elif manager == "next" and verb == "next.members":
            data = game_log.kv(body)
            parts.append((ms, body.partition(" ")[0], data["ids"], tuple(map(int, data["units"].split(",")))))
        elif manager == "next" and verb == "next.cmd":
            action = body.partition(" ")[0]
            receipt = game_log.kv(body)
            members = worker_orders.selection(parts, ms, action, receipt) if parts else []
            parts.clear()
            if action not in ("gather", "garrison") or receipt["result"] != "ok":
                continue
            if not members:
                if int(receipt["n"]) != 1:
                    raise ValueError(f"missing group membership at {ms}")
                members = [int(receipt["first"])]
            for uid in members:
                row = worker(uid)
                if row.first_order_ms is None:
                    row.first_order_ms, row.first_site = ms, int(receipt["a"])
                row.before_first_delivery += int(row.first_delivery_ms is None)
                if action == "gather":
                    row.gather += 1
                    gathering.setdefault(uid, set()).add(int(receipt["a"]))
                else:
                    row.garrison += 1
                    row.kind = "citizen"
        elif verb == "next.print" and body.startswith("classic_lua fishing.retry "):
            boats.add(int(game_log.kv(body)["boat"]))
        elif verb == "next.print" and body.startswith("classic_lua cutters.stall "):
            worker(int(game_log.kv(body)["worker"])).kind = "citizen"
        elif verb == "next.print" and body.startswith("classic_lua cutters.exit "):
            data = game_log.kv(body)
            row = worker(int(data["worker"]))
            row.kind = "citizen"
            if row.exit_ms is None:
                # Early trials only sent cutters to trees.
                site = data["site"] if "site" in data else data["tree"]
                row.exit_ms, row.at, row.exit_site = ms, data["at"], int(site)
        elif verb == "deposit":
            data = game_log.kv(body)
            row = worker(int(data["unit"]))
            if data.get("cls") in fishing_classes():
                boats.add(row.worker)
            elif "cls" in data or data["res"] != "2":
                row.kind = "citizen"
            if row.first_delivery_ms is None:
                row.first_delivery_ms = ms
            row.deliveries += 1
            amount = int(data["amount"])
            row.credited += amount
            if data["res"] in ("5", "6"):
                row.metal += amount
        elif verb in ("next.death", "unit.death"):
            data = game_log.kv(body)
            if data.get("unit") == "boat" and "id" in data:
                boats.add(int(data["id"]))
                continue
            if data.get("unit") not in ("citizen", "female_citizen") or "id" not in data:
                continue
            row = worker(int(data["id"]))
            row.kind = "citizen"
            if game_log.off_map_citizen(line):
                row.entered_ms = ms
            elif int(data["killer"].partition(":")[0]) not in (-1, 0, player):
                row.combat_death_ms = ms
    if not traced:
        raise ValueError("use a game log with deposit tracing from the start")
    if parts:
        raise ValueError("missing final command receipt")
    # Unit IDs can change on upgrade. An old ID may have no deposit or
    # death record. Keep evidence from a shared target separate from
    # the explicit boat class, and leave unrelated IDs unclassified.
    schools = {site for uid in boats for site in gathering.get(uid, ())}
    for uid, row in records.items():
        if uid in boats:
            row.kind = "boat"
        elif row.kind == "unknown" and not schools.isdisjoint(gathering.get(uid, ())):
            row.kind = "fish_order"
    return sorted(records.values(), key=lambda entry: (-entry.before_first_delivery, entry.worker))


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("log", type=Path)
    options.add_argument("--player", type=int, required=True)
    options.add_argument("--minutes", type=float, required=True)
    args = options.parse_args()
    rows = ledger(game_log.path_lines(args.log), args.player, round(args.minutes * 60000))
    writer = csv.DictWriter(sys.stdout, fieldnames=Worker.__annotations__)
    writer.writeheader()
    writer.writerows(map(asdict, rows))


if __name__ == "__main__":
    main()
