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
READY = "next next.print classic_lua irrigation.ready "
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


def irrigation_windows(lines, seat, tree):
    """Show each ready granary, including windows that closed without payment.

    Read only this seat's balances. A log can miss the exact instant the
    money arrived. Count from the first affordable observation and report
    a debit only when both snapshots come from the payment tick.
    """
    windows = []
    receipts = []
    active = previous = None
    for line in lines:
        if active is None and READY not in line and IRRIGATION not in line:
            continue
        if not line.startswith("EE-AI "):
            continue
        parts = line.split(None, 3)
        if len(parts) != 4 or parts[2] != f"p{seat}":
            continue
        ms = int(parts[1])
        msg, _, bank = parts[3].partition(" | ")
        if msg.startswith(IRRIGATION):
            receipts.append(line)
            continue
        if msg.startswith(READY):
            note = game_log.kv(msg)
            food, wood = int(note["food"]), int(note["wood"])
            price = tuple(map(int, note["cost"].split("/")))
            active = dict(seat=seat, ready_ms=ms, food=food, wood=wood,
                          cost_food=price[0], cost_wood=price[1], affordable_ms=None,
                          refusals=0, paid_ms=None, wait_ms=None, funded_wait_ms=None,
                          charged_food=None, charged_wood=None)
            windows.append(active)
            previous = None
            balance = food, wood
        elif active is None:
            continue
        else:
            stock = game_log.kv(bank)
            balance = (int(stock["f"]), int(stock["w"])) if "f" in stock and "w" in stock else None
        if msg.startswith("next next.cmd research "):
            match = tech_audit.ORDER.match(msg)
            if not match:
                raise ValueError(f"malformed research receipt p{seat} {ms}")
            _, number, result, _ = match.groups()
            if tree.get(int(number), (None,))[0] == "irrigation":
                receipts.append(line)
                if result == "ok":
                    active.update(paid_ms=ms, wait_ms=ms - active["ready_ms"])
                    if active["affordable_ms"] is not None:
                        active["funded_wait_ms"] = ms - active["affordable_ms"]
                    if balance and previous and previous[0] == ms:
                        active["charged_food"] = previous[1][0] - balance[0]
                        active["charged_wood"] = previous[1][1] - balance[1]
                    active = None
                    continue
                active["refusals"] += 1
        if balance and active["affordable_ms"] is None and balance[0] >= price[0] and balance[1] >= price[1]:
            active["affordable_ms"] = ms
        previous = (ms, balance) if balance else None

    # Check the same receipt, technology and timestamp as the general reader.
    paid = [r for r in orders(receipts, seat, tree) if r["result"] == "ok"]
    for row, order in zip((w for w in windows if w["paid_ms"] is not None), paid, strict=True):
        if order["ms"] != row["paid_ms"] or order["irrigation_wait_ms"] != row["wait_ms"]:
            raise ValueError(f"Irrigation wait mismatch p{seat} {order['ms']}")
    yield from windows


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


def catapults(lines, seat, tree):
    yield from marching_line(lines, seat, tree, "gun_siege04_catapult", "trebuchet_upgrade", "as_cat")


def phalanxes(lines, seat, tree):
    yield from marching_line(lines, seat, tree, "inf04_phalanx", "pikeman_upgrade", "as_phalanx")


def marching_line(lines, seat, tree, original, upgrade, damage_field):
    """Follow individual units of a class that marched during the Middle Ages.

    Research payments, roster replacements and combat hits are separate
    events. Keep the original ID for shots still in flight. A second march
    of the same weapon adds a departure, without duplicating its damage.
    """
    side = f"p{seat}"
    start = advance = paid = None
    troops, changes, deaths = {}, {}, {}
    combat = defaultdict(list)
    for line in lines:
        if not line.startswith(("EE-GAME ", "EE-AI ")):
            continue
        parts = line.split(None, 3)
        if len(parts) != 4:
            continue
        clock, player, text = parts[1:]
        ours = player == side
        ms = int(clock)
        msg = text.partition(" |")[0].strip().removeprefix("next next.print classic_lua ")
        if ours and msg.startswith("epoch to="):
            age = int(game_log.kv(msg)["to"])
            if age == 5 and start is None:
                start = ms
            elif age > 5 and start is not None and advance is None:
                advance = ms
        elif ours and msg.startswith("next next.cmd research ") and paid is None:
            fields = game_log.kv(msg)
            tech = tree.get(int(fields["a"]))
            if tech and tech[0] == upgrade and fields.get("result") == "ok":
                paid = ms
        elif ours and msg.startswith("army.march ") and start is not None and advance is None:
            fields = game_log.kv(msg)
            for item in fields["ids"].split(","):
                unit, name = item.split(":")
                if name != original:
                    continue
                unit = int(unit)
                if unit not in troops:
                    troops[unit] = dict(first_march=ms, group=int(fields["id"]), unit=unit,
                                        marches=0, swap=None, replacement=None, new_class=None,
                                        first=None, **{damage_field: 0}, after=0, hit=None,
                                        death=None, final_class=None, enemy=None)
                troops[unit]["marches"] += 1
        elif not troops:
            continue
        elif ours and msg.startswith(("army.swap ", "party.swap ", "push.swap ")):
            fields = game_log.kv(msg)
            changes[int(fields["old"])] = (ms, int(fields["new"]), fields.get("type"))
        elif msg.startswith("combat hit "):
            fields = game_log.kv(msg)
            if fields["owner"] == player[1:]:
                continue
            unit = int(fields["source" if ours else "victim"])
            combat[unit].append((ms, int(fields["hp"]) if ours else None))
        elif ours and ".death unit=" in msg:
            fields = game_log.kv(msg)
            if "id" in fields and fields["unit"] != "pathpoint":
                deaths[int(fields["id"])] = (ms, fields["unit"], fields.get("killer"))

    # A replacement can already be firing when the next formation review
    # notices its new ID. Attribute earlier hits after resolving the chain.
    for unit, row in troops.items():
        seen = set()
        while unit not in seen:
            seen.add(unit)
            for ms, damage in combat.get(unit, ()):
                if ms < row["first_march"]:
                    continue
                field = "hit" if damage is None else "first"
                if row[field] is None or ms < row[field]:
                    row[field] = ms
                if damage is not None:
                    row[damage_field if unit == row["unit"] else "after"] += damage
            if unit in deaths:
                row["death"], row["final_class"], row["enemy"] = deaths[unit]
            if unit not in changes:
                break
            ms, new, name = changes[unit]
            if unit == row["unit"]:
                row.update(swap=ms, replacement=new, new_class=name)
            unit = new
        else:
            raise ValueError(f"cycle in weapon replacements for {row['unit']}")
        yield dict(seat=seat, start=start, advance=advance, paid=paid, **row)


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
    mode.add_argument("--irrigation", action="store_true",
                      help="show each ready granary, first affordable balance and payment delay")
    mode.add_argument("--improvements", action="store_true",
                      help="show direct class improvements and any observed same-tick debits")
    mode.add_argument("--catapults", action="store_true",
                      help="follow Middle Age Catapults from departure through conversions and combat")
    mode.add_argument("--phalanxes", action="store_true",
                      help="follow Middle Age Phalanxes from departure through conversions and combat")
    mode.add_argument("--gather-returns", action="store_true",
                      help="compare delivery times around paid metal and wood tools using deposit logs")
    args = parser.parse_args()
    if args.improvements:
        extract, tree = improvements, read_classes(args.tree.with_name("dbobjects.csv"))
    else:
        extract = gather_returns if args.gather_returns else orders
        if args.irrigation:
            extract = irrigation_windows
        if args.catapults:
            extract = catapults
        if args.phalanxes:
            extract = phalanxes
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
        if args.irrigation:
            parser.error("no Irrigation readiness notices found")
        if args.gather_returns:
            parser.error("no matched gathering trips found")
        if args.catapults:
            parser.error("no Middle Age Catapult departures found")
        if args.phalanxes:
            parser.error("no Middle Age Phalanx departures found")
        parser.error("no improvement receipts found" if args.improvements else "no non-epoch research receipts found")


if __name__ == "__main__":
    main()
