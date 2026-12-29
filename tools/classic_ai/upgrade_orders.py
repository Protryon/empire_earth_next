"""Trace upgrade orders, acceptance and crew or unit counts in Classic game logs."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tech_audit
from town_economy import game_log

MARKER = "next next.print classic_lua crew.paid "
LINE = "next next.print classic_lua line.paid "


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
        if "next.cmd research " not in line and MARKER not in line and LINE not in line and "epoch to=" not in line:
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
        if msg.startswith((MARKER, LINE)):
            note = game_log.kv(msg.partition(" |")[0])
            tech = int(note["id"])
            row = pending.get(tech)
            conversion = msg.startswith(LINE)
            value = int(note["units" if conversion else "workers"])
            if (not row or row["result"] != "ok" or row["crew"] is not None or row["units"] is not None
                    or value < (0 if conversion else 1) or (row["kind"] == "7") != conversion
                    or (conversion and (note.get("name") != row["name"] or
                        (epoch is not None and int(note["epoch"]) != epoch)))):
                raise ValueError(f"unmatched payment p{seat} {ms} tech={tech}")
            row["units" if conversion else "crew"] = value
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
                             name=name, kind=kind, result=result, reason=reason, crew=None, units=None)
    yield from pending.values()


def panel_orders(path, tree):
    """Use only after scoring a panel and verifying both switched seats."""
    import release_panel

    for game in sorted(path.iterdir()):
        if not game.name.isdecimal() or not game.is_dir():
            continue
        with release_panel.map_folder(game, prior_only=True) as root:
            for seat in (1, 2):
                for policy, run in (("previous", "1-mirror"), ("current", f"{seat}-prior")):
                    lines = game_log.path_lines(root / run / "game.log")
                    for row in orders(lines, seat, tree):
                        yield dict(seed=int(game.name), policy=policy, **row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path, help="game.log or the games directory of a validated panel")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--panel", action="store_true")
    source.add_argument("--seat", type=int, help="player in a single log, default 1")
    parser.add_argument("--tree", type=Path, default=tech_audit.exchange.TREE)
    args = parser.parse_args()
    tree = tech_audit.read_tree(args.tree)
    if args.panel:
        rows = panel_orders(args.path, tree)
    else:
        if args.seat is not None and args.seat < 1:
            parser.error("select a player seat")
        rows = orders(game_log.path_lines(args.path), args.seat or 1, tree)
    writer = None
    for row in rows:
        if writer is None:
            writer = csv.DictWriter(sys.stdout, row, lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)
    if writer is None:
        parser.error("no non-epoch research receipts found")


if __name__ == "__main__":
    main()
