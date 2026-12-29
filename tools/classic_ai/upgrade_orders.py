"""Trace upgrade orders, acceptance and crew or unit counts in Classic game logs."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tech_audit
from retreat_audit import fingerprint
from town_economy import game_log

MARKER = "next next.print classic_lua crew.paid "
TOWN = "next next.print classic_lua town.paid "
IRRIGATION = "next next.print classic_lua irrigation.paid "
LINE = "next next.print classic_lua line.paid "
PAYMENTS = (MARKER, LINE, TOWN, IRRIGATION)
IMPROVE = "next next.cmd improve "
PRIMARY = "next next.print classic_lua army.primary "
TOWER = "next next.print classic_lua tower.range "


def orders(lines, seat, tree):
    """Keep every attempt, including rejected and ordinary orders.

    An order receipt is not a completion event. Match a payment message to
    an accepted command from the same seat, technology and millisecond.
    Changes of age use actual epoch events, never the earlier order time.
    """
    pending = {}
    epoch = since = None
    previous = None
    for line in lines:
        if "next.cmd research " not in line and ".paid " not in line and "epoch to=" not in line:
            continue
        if not line.startswith(("EE-AI ", "EE-GAME ")):
            continue
        parts = line.split(None, 3)
        if len(parts) != 4 or parts[2] != f"p{seat}":
            continue
        channel, clock, _, msg = parts
        ms = int(clock)
        if ms != previous:
            yield from pending.values()
            pending.clear()
            previous = ms
        if channel == "EE-GAME":
            if msg.startswith("epoch to="):
                epoch, since = int(game_log.kv(msg)["to"]), ms
            continue
        if msg.startswith(PAYMENTS):
            note = game_log.kv(msg.partition(" |")[0])
            tech = int(note["id"])
            row = pending.get(tech)
            error = f"unmatched payment p{seat} {ms} tech={tech}"
            if (not row or row["result"] != "ok" or row["town"] or row["crew"] is not None
                    or row["units"] is not None or row["irrigation_wait_ms"] is not None
                    or (row["kind"] == "7") != msg.startswith(LINE)):
                raise ValueError(error)
            if msg.startswith((LINE, TOWN)) and note.get("name") != row["name"]:
                raise ValueError(error)
            if msg.startswith(IRRIGATION):
                wait = int(note["wait"])
                if row["name"] != "irrigation" or wait < 0:
                    raise ValueError(error)
                row["irrigation_wait_ms"] = wait
            elif msg.startswith(TOWN):
                row["town"] = True
            elif msg.startswith(LINE):
                if int(note["units"]) < 0 or (epoch is not None and int(note["epoch"]) != epoch):
                    raise ValueError(error)
                row["units"] = int(note["units"])
            else:
                if int(note["workers"]) < 1:
                    raise ValueError(error)
                row["crew"] = int(note["workers"])
            continue
        if not msg.startswith("next next.cmd research "):
            continue
        command = tech_audit.ORDER.match(msg)
        if not command:
            raise ValueError(f"malformed research receipt p{seat} {ms}")
        _, number, result, reason = command.groups()
        tech = int(number)
        if 0 <= tech < 15:
            continue  # age order
        if tech in pending:
            yield pending.pop(tech)
        name, kind = tree[tech]
        pending[tech] = dict(seat=seat, ms=ms, epoch=epoch, entered_ms=since, tech=tech,
                             name=name, kind=kind, result=result, reason=reason, crew=None, units=None, town=False,
                             irrigation_wait_ms=None)
    yield from pending.values()


GATHERING = {
    "hand_axe_tech_from_town_center": 3,
    "metal_working_tech": 5,
    "hardened_chisel_tech": 6,
    "amalgamation_tech": 5,
    "shaft_mining_tech": 6,
}


def gather_returns(lines, seat, tree):
    """Compare full loads at the same store before and after a paid order.

    Use two six-minute windows, leaving three minutes for the producer
    queue and research. The payment clock cannot prove completion.
    A different cargo or store breaks the sequence of comparable trips.
    """
    last = {}
    intervals = defaultdict(list)

    def record_loads():
        for line in lines:
            if " - deposit " not in line:
                yield line
                continue
            channel, clock, player, msg = line.split(None, 3)
            if channel != "EE-AI" or player != f"p{seat}" or not msg.startswith("- deposit "):
                continue
            load = game_log.kv(msg)
            worker, ms = int(load["unit"]), int(clock)
            key = (worker, int(load["store"]), int(load["res"]), int(load["carried"]))
            if worker in last:
                old, start = last[worker]
                if key == old and key[3] == 15 and ms > start:
                    intervals[key].append((start, ms))
            last[worker] = key, ms

    payments = [r for r in orders(record_loads(), seat, tree)
                if r["result"] == "ok" and r["name"] in GATHERING]
    for order in payments:
        paid = order["ms"]
        for (worker, store, resource, _), trips in sorted(intervals.items()):
            if resource != GATHERING[order["name"]]:
                continue
            before = [b - a for a, b in trips if paid - 360_000 <= a and b <= paid]
            after = [b - a for a, b in trips if paid + 180_000 <= a and b <= paid + 540_000]
            if min(len(before), len(after)) >= 2:
                yield dict(seat=seat, tech=order["tech"], name=order["name"], paid_ms=paid,
                           worker=worker, store=store, resource=resource,
                           before=len(before), after=len(after), before_ms=median(before),
                           after_ms=median(after), change_ms=median(after) - median(before))


def read_classes(path):
    with path.open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        return {int(r["row"]): r["id"] for r in rows}


def improvements(lines, seat, classes):
    """Each paid notice belongs to the preceding direct improvement.

    The last trace before the receipt sometimes has the exact starting
    balance. Keep an observed debit only if the timestamps agree.
    """
    pending = previous = None
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        parts = line.split(None, 3)
        if len(parts) != 4 or parts[2] != f"p{seat}":
            continue
        ms = int(parts[1])
        msg, _, bank = parts[3].partition(" | ")
        if msg.startswith(IMPROVE):
            if pending:
                yield pending
            command = game_log.kv(msg)
            unit, result = int(command["first"]), command["result"]
            if (command["ids"] != fingerprint([unit]) or result not in ("ok", "refused")
                    or int(command["n"]) != int(result == "ok")):
                raise ValueError(f"bad improvement receipt p{seat} {ms}")
            debit = None
            if previous and previous[0] == ms:
                before, after = game_log.kv(previous[1]), game_log.kv(bank)
                if all(k in before and k in after for k in "fwsgi"):
                    debit = sum(int(before[k]) - int(after[k]) for k in "fwsgi")
            pending = dict(seat=seat, ms=ms, unit=unit, name=classes[int(command["a"])],
                           attribute=int(command["b"]), result=result, reason=command["reason"],
                           source=None, units=None, level=None, quote=None, debit=debit)
        elif msg.startswith((PRIMARY, TOWER)):
            note = game_log.kv(msg)
            primary = msg.startswith(PRIMARY)
            stat = int(note["stat"]) if primary else 11
            units = int(note["n"]) if primary else None
            price = int(note["cost"]) if primary else sum(map(int, note["price"].split("/")))
            if (not pending or pending["ms"] != ms or pending["result"] != "ok"
                    or pending["name"] != note["class"] or pending["attribute"] != stat
                    or (not primary and pending["unit"] != int(note["id"]))
                    or (primary and units < 1) or int(note["level"]) < 1):
                raise ValueError(f"unmatched improvement p{seat} {ms}")
            pending.update(source="primary" if primary else "tower", units=units,
                           level=int(note["level"]), quote=price)
            yield pending
            pending = None
        previous = ms, bank
    if pending:
        yield pending


def panel_orders(path, tree, extract=orders):
    """Use only after scoring a panel and verifying both switched seats."""
    import release_panel

    for game in sorted(path.iterdir()):
        if not game.name.isdecimal() or not game.is_dir():
            continue
        with release_panel.map_folder(game, prior_only=True) as root:
            for seat in (1, 2):
                for policy, run in (("previous", "1-mirror"), ("current", f"{seat}-prior")):
                    lines = game_log.path_lines(root / run / "game.log")
                    for row in extract(lines, seat, tree):
                        yield dict(seed=int(game.name), policy=policy, **row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path, help="game.log or the games directory of a validated panel")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--panel", action="store_true")
    source.add_argument("--seat", type=int, help="player in a single log, default 1")
    parser.add_argument("--tree", type=Path, default=tech_audit.exchange.TREE)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--improvements", action="store_true",
                      help="show direct class improvements and any observed same-tick debits")
    mode.add_argument("--gather-returns", action="store_true",
                      help="compare delivery times around paid metal and wood tools using deposit logs")
    args = parser.parse_args()
    if args.improvements:
        extract, tree = improvements, read_classes(args.tree.with_name("dbobjects.csv"))
    else:
        extract = gather_returns if args.gather_returns else orders
        tree = tech_audit.read_tree(args.tree)
    if args.panel:
        rows = panel_orders(args.path, tree, extract)
    else:
        if args.seat is not None and args.seat < 1:
            parser.error("select a player seat")
        rows = extract(game_log.path_lines(args.path), args.seat or 1, tree)
    writer = None
    for row in rows:
        if writer is None:
            writer = csv.DictWriter(sys.stdout, row, lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)
    if writer is None:
        if args.gather_returns:
            parser.error("no matched gathering trips found")
        parser.error("no improvement receipts found" if args.improvements else "no non-epoch research receipts found")


if __name__ == "__main__":
    main()
