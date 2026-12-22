"""Compare Classic's sorted producer snapshots with the queues just before training."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
import game_log


def inspections(lines, seat):
    marker = f" p{seat} next next.print classic_lua queue.inspect "
    for line in lines:
        if marker not in line:
            continue
        fields = game_log.kv(line)
        before = [tuple(map(int, item.split(":"))) for item in fields["before"].split("/")]
        live = list(map(int, fields["now"].split("/")))
        size = int(fields["size"])
        if len(before) != size or len(live) != size:
            raise ValueError("producer list missing or truncated")
        ids, queues = zip(*before, strict=True)
        free = queues.count(0)
        available = live.count(0)
        if (len(set(ids)) != size or min(live) < 0 or int(fields["free"]) != free
                or int(fields["live"]) != available):
            raise ValueError("invalid queue trace")
        yield dict(ms=int(line.split()[1]), unit=fields["class"], requested=int(fields["ask"]),
                   attempted=int(fields["try"]), size=size, cached_idle=free, actual_idle=available,
                   stale=sum(a != b for a, b in zip(queues, live, strict=True)),
                   cached=fields["before"], actual=fields["now"])


def rows(root, schedule):
    for line in schedule.read_text().splitlines():
        _, seed, seat, start, _, *tags = line.split()
        for tag in tags:
            log = root / tag / f"{seed}.{seat}.{start}" / "game.log"
            records = list(inspections(game_log.path_lines(log), int(seat)))
            if not records:
                raise ValueError(f"no inspections in {log}")
            for record in records:
                yield dict(seed=seed, seat=seat, policy=tag, **record)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="directory containing the queue probe replays")
    parser.add_argument("--schedule", type=Path, default=Path(__file__).with_suffix(".txt"))
    args = parser.parse_args()
    records = list(rows(args.root, args.schedule))
    if not records:
        parser.error("empty queue probe schedule")
    writer = csv.DictWriter(sys.stdout, fieldnames=records[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
