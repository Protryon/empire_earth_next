"""Link mineral deliveries to a worker's latest observed gather order in a Classic log."""

import argparse
from collections import defaultdict
import csv
from dataclasses import dataclass, field
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import supply
import worker_orders as orders

game_log = orders.game_log

FIELDS = ("player", "patch", "kind", "x", "y", "workers_ordered", "assignments", "repeats",
          "workers_delivering", "loads", "credited", "later_loads", "later_credited", "first_ms", "last_ms")


@dataclass
class Mine:
    kind: str
    x: int
    y: int
    orders: list = field(default_factory=list)
    drops: list = field(default_factory=list)

    def totals(self, start=0, stop=None, *, traced):
        """An existing crew can deliver during the interval without a new order."""
        def during(t):
            return t >= start and (stop is None or t <= stop)

        workers = set()
        assigned = again = 0
        for ms, worker, repeat in self.orders:
            if during(ms):
                workers.add(worker)
                if repeat:
                    again += 1
                else:
                    assigned += 1
        row = dict(workers_ordered=len(workers), assignments=assigned, repeats=again)
        if not traced:
            return row
        loads = [d for d in self.drops if during(d[0])]
        row.update(workers_delivering=len({worker for _, worker, _, _ in loads}),
                   loads=len(loads), credited=sum(value for _, _, value, _ in loads),
                   later_loads=sum(later for _, _, _, later in loads),
                   later_credited=sum(value for _, _, value, later in loads if later),
                   first_ms=loads[0][0] if loads else None, last_ms=loads[-1][0] if loads else None)
        return row


def read(lines, player, *, through_ms=None, known=None):
    """Return known deposits and whether this seat logged any delivery.

    The log identifies the worker and store, but a delivery can contain
    cargo from an earlier job. Keep subsequent loads separate. Traces
    lacking group selections can only describe the orders observed.
    """
    assignments = defaultdict(list)
    credits = defaultdict(list)
    working = {}
    loaded = {}
    # Paired replays can share a known patch position even when the
    # other seat has not reported it. Leave the orders seat-specific.
    mines = {patch: Mine(*info) for patch, info in (known or {}).items()}
    members = []
    traced = False
    for line in lines:
        if not any(word in line for word in ("supply.mines ", "next.members ", "next.cmd ", " - deposit ")):
            continue
        m = orders.EVENT.match(line)
        if not m or int(m[2]) != player:
            continue
        ms = int(m[1])
        if through_ms is not None and ms > through_ms:
            continue
        manager, verb, body = m.group(3, 4, 5)
        data = game_log.kv(body.partition(" |")[0])
        if verb == "next.print" and body.startswith("classic_lua supply.mines "):
            for site in supply.mines([(ms, "supply.mines", data)]):
                patch = site["patch"]
                info = site["kind"], site["x"], site["y"]
                if patch not in mines:
                    mines[patch] = Mine(*info)
                mine = mines[patch]
                if info != (mine.kind, mine.x, mine.y):
                    raise ValueError(f"conflicting mine reports for {player}/{patch} at {ms}")
        elif manager == "next" and verb == "next.members":
            members.append((ms, body.split()[0], data["ids"], tuple(map(int, data["units"].split(",")))))
        elif manager == "next" and verb == "next.cmd":
            action = body.split()[0]
            ids = orders.selection(members, ms, action, data) if members else []
            members.clear()
            if data.get("result") != "ok" or action not in orders.COMMANDS:
                continue
            if data["n"] == "1":
                ids = [int(data["first"])]
                if data["ids"] != game_log.selection_hash(ids):
                    raise ValueError(f"selection disagrees with single command at {ms}")
            for worker in ids:
                old = working.pop(worker, None)
                if action == "gather":
                    patch = int(data["a"])
                    assignments[patch].append((ms, worker, old == patch))
                    working[worker] = patch
                    if old == patch:
                        continue
                loaded.pop(worker, None)
        elif verb == "deposit":
            traced = True
            worker = int(data["unit"])
            kind = orders.MINERALS.get(data["res"])
            if worker in working:
                if kind:
                    later = loaded.get(worker) == kind
                    credits[working[worker], kind].append((ms, worker, int(data["amount"]), later))
                loaded[worker] = kind
    if members:
        raise ValueError("unfinished group selection")
    # Mine reports can follow the first working shift at a deposit.
    for patch, mine in mines.items():
        mine.orders = assignments[patch]
        mine.drops = credits[patch, mine.kind]
    return mines, traced


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--from-ms", type=int, default=0)
    parser.add_argument("--through-ms", type=int)
    args = parser.parse_args()
    if args.through_ms is not None and args.from_ms > args.through_ms:
        parser.error("the interval ends before it begins")
    try:
        mines, traced = read(game_log.path_lines(args.log), args.player, through_ms=args.through_ms)
    except ValueError as error:
        parser.error(str(error))
    if not mines:
        parser.error("no mine reports for that player")
    if not traced:
        print("No deposit trace. Delivery counts and amounts are unknown.", file=sys.stderr)
    out = csv.DictWriter(sys.stdout, fieldnames=FIELDS, lineterminator="\n")
    out.writeheader()
    for patch, mine in sorted(mines.items()):
        out.writerow(dict(player=args.player, patch=patch, kind=mine.kind, x=mine.x, y=mine.y,
                          **mine.totals(args.from_ms, args.through_ms, traced=traced)))


if __name__ == "__main__":
    main()
