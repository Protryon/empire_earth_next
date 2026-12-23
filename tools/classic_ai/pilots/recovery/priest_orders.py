"""Count Classic temple orders separately from transfers of unit ownership."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import raid_parties
import worker_orders


def observe(lines, seat, end=None, *, prices=None):
    """Only swap observers see uncommanded conversions. A command receipt alone proves no change."""
    if prices is None:
        prices = raid_parties.prices()
    counts = Counter()
    priests, targets, posted, towers, turned = set(), set(), set(), set(), set()
    transfers = set()
    first = None
    for line in lines:
        if "classic_lua vigil." not in line and "classic_lua temple." not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or m[4] != "next.print" or int(m[2]) != seat or (end is not None and int(m[1]) > end):
            continue
        ms, body = int(m[1]), m[5].partition(" | ")[0]
        d = game_log.kv(body)
        if body.startswith("classic_lua temple.swap "):
            # SavedUnitId uses the high byte for the player slot. Ignore same-owner upgrades.
            old, new = int(d["old"]), int(d["new"])
            before, after = old >> 24, new >> 24
            counts["swaps"] += 1
            if before == after or seat not in (before, after) or not before or not after:
                continue
            if (old, new) in transfers:
                raise ValueError(f"duplicate swap at {ms}")
            transfers.add((old, new))
            side = "joined" if after == seat else "left"
            counts[side] += 1
            if side == "joined":
                turned.add(d["old"])
            price = prices.get(d["class"])
            if price is None:
                counts[side + "_unknown"] += 1
            else:
                counts[side + "_price"] += price
        elif body.startswith("classic_lua temple.post "):
            if d["result"] == "ok":
                posted.add(d["id"])
                towers.add(d["tower"])
                counts["orders_to_towers"] += 1
            else:
                counts["post_checks"] += 1
        elif body.startswith("classic_lua vigil.start "):
            kind = "spell" if d["kind"] == "prophet" else "conversion"
            if d["result"] == "watch":
                counts[kind + "_checks"] += 1
                continue
            if d["result"] != "ok":
                counts[kind + "_refused"] += 1
                continue
            counts[kind + "_orders"] += 1
            if kind == "conversion":
                first = ms if first is None else first
                priests.add(d["id"])
                targets.add(d["target"])
                counts["after_post"] += d["id"] in posted
        elif body.startswith("classic_lua vigil.end "):
            if d["kind"] == "prophet":
                counts["spell_spent"] += d["why"] == "spent"
                continue
            if d["why"] == "converted":
                counts["now_ours"] += 1
                price = prices.get(d["class"])
                if price is None:
                    counts["unknown_price"] += 1
                else:
                    counts["order_price"] += price
            else:
                counts["other_ends"] += 1
    keys = ("conversion_checks", "conversion_orders", "conversion_refused", "now_ours", "order_price",
            "unknown_price", "other_ends", "spell_checks", "spell_orders", "spell_refused",
            "spell_spent", "post_checks", "orders_to_towers", "after_post", "swaps", "joined", "joined_price",
            "joined_unknown", "left", "left_price", "left_unknown")
    return dict(first_order_ms=first, priests=len(priests), targets=len(targets), posted=len(posted),
                towers=len(towers), targeted_swaps=len(targets & turned), **{k: counts[k] for k in keys})


def read(folder, seat, end):
    return observe(game_log.path_lines(folder / "game.log"), seat, end)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    source.add_argument("--scores", nargs=3, action="append", type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    args = parser.parse_args()
    if args.trial:
        data = list(crew_losses.rows(args.trial, True, reader=read))
    else:
        data = list(crew_losses.paired_rows(args.scores, reader=read))
    if not data:
        parser.error("no games")
    writer = csv.DictWriter(sys.stdout, data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
