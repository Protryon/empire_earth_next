"""Follow the last miner's withdrawal through the next Bronze reserve decision."""
import argparse
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import worker_orders


def observe(lines, seat):
    """Record an empty crew even if the reserve never opens for that metal."""
    sites, current, rows = {}, {}, []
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
        elif verb == "next.cmd" and body.startswith(("gather ", "train ")):
            fields = game_log.kv(body)
            if fields["result"] != "ok":
                continue
            if body.startswith("train "):
                for row in current.values():
                    if row["release_ms"] == ms:
                        row["orders"] += 1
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
    parser.add_argument("root", type=Path, help="directory of verified watchcash replays")
    parser.add_argument("--schedule", type=Path, default=Path(__file__).with_name("reserves.txt"))
    args = parser.parse_args()
    results = list(measurements(args.root, args.schedule))
    if results:
        writer = csv.DictWriter(sys.stdout, fieldnames=results[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)
