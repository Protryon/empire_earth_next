"""Follow the last miner's withdrawal through the next Bronze reserve decision."""
import argparse
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import worker_orders

RESOURCES = {"f": "food", "w": "wood", "s": "stone", "g": "gold", "i": "iron"}


def observe(lines, seat, *, details=False):
    """Record an empty crew even if the reserve never opens for that metal."""
    sites, current, opening, rows = {}, {}, {}, []
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms = int(event[1])
        verb, body = event.group(4, 5)
        if verb == "next.print" and body.startswith("classic_lua supply.mines "):
            fields = game_log.kv(body)
            for site in fields["sites"].split("/"):
                key = site.partition(":")[0]
                if key.isdigit() and sites.setdefault(key, fields["kind"]) != fields["kind"]:
                    raise ValueError(f"mine {key} changed resource")
        elif verb == "next.print" and body.startswith("classic_lua reserve.empty "):
            fields = game_log.kv(body)
            for kind in ("gold", "iron"):
                before, after = map(int, fields[kind].split("/"))
                if before > 0 and after == 0:
                    row = dict(empty_ms=ms, source=fields["source"], metal=kind, miners=before,
                               advancing=int(fields["pending"]), food=int(fields["f"]), gold=int(fields["g"]),
                               iron=int(fields["i"]), release_ms=None, share=None, orders=0,
                               gather_ms=None, deposit_ms=None)
                    if details:
                        row.update(shortfall=None, draw=None, requested=None, quantity=None)
                        row.update({f"net_{resource}": None for resource in RESOURCES.values()})
                    rows.append(row)
                    current[kind] = row
        elif verb == "next.print" and body.startswith("classic_lua reserve.release "):
            fields = game_log.kv(body)
            kind = fields["kind"]
            row = current.get(kind)
            # Only the first unaffordable resource without a crew is
            # reported per step. A different shortage can release it too.
            if row and row["release_ms"] is None and 0 <= ms - row["empty_ms"] < 20_000:
                if int(fields[kind]) != 0:
                    raise ValueError(f"non-empty {kind} crew at {ms}")
                row.update(release_ms=ms, share=int(fields["share"]))
                if details:
                    opening[kind] = fields
                    if "need" in fields:
                        row.update(shortfall=int(fields["need"]), draw=fields["draw"],
                                   requested=fields["class"], quantity=int(fields["n"]))
        elif verb == "next.cmd" and body.startswith(("gather ", "train ")):
            fields = game_log.kv(body)
            if fields["result"] != "ok":
                continue
            if body.startswith("train "):
                for kind, row in current.items():
                    if row["release_ms"] == ms:
                        row["orders"] += 1
                        # Net decrease from the check through the latest
                        # accepted training receipt, including intervening
                        # activity. Stock may have changed since the recall.
                        if details:
                            for key, resource in RESOURCES.items():
                                first, last = opening[kind].get(key), fields.get(key)
                                row[f"net_{resource}"] = (int(first) - int(last)
                                                         if first is not None and last is not None else None)
            else:
                row = current.get(sites.get(fields["a"]))
                if row and row["gather_ms"] is None:
                    row["gather_ms"] = ms
        elif verb == "deposit":
            fields = game_log.kv(body)
            row = current.get(worker_orders.MINERALS.get(fields["res"]))
            if row and row["deposit_ms"] is None and int(fields["amount"]) > 0:
                row["deposit_ms"] = ms
    return rows


def measurements(root, schedule):
    for line in schedule.read_text().splitlines():
        src, seed, seat, at, end, *tags = line.split()
        if "watchcash" not in tags:
            continue
        log = root / "watchcash" / f"{seed}.{seat}.{at}" / "game.log"
        for row in observe(game_log.path_lines(log), int(seat)):
            yield dict(source_game=src, seed=seed, seat=seat, save_s=at, stop_s=end, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path, help="game log with --player, or directory of verified watchcash replays")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--player", type=int, help="read this AI player in one game log")
    mode.add_argument("--schedule", type=Path, help="replay schedule (default: reserves.txt)")
    args = parser.parse_args()
    if args.player is not None:
        if not args.path.is_file():
            parser.error("--player requires a game log")
        results = observe(game_log.path_lines(args.path), args.player, details=True)
        if not results:
            print(f"No reserve.empty events for player {args.player} in {args.path}", file=sys.stderr)
    else:
        if not args.path.is_dir():
            parser.error("specify --player to read a game log")
        results = list(measurements(args.path, args.schedule or Path(__file__).with_name("reserves.txt")))
    if results:
        writer = csv.DictWriter(sys.stdout, fieldnames=results[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)
