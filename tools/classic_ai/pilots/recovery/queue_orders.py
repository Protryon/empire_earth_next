"""Find the first changed training batch and first unequal simulation tick in each duel."""
import argparse
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
from pilots.recovery import priority
import sim_oracle


def batches(lines, player):
    """An accepted batch is all training receipts for one side at one timestamp."""
    ms, batch = None, []
    for line in lines:
        if f" p{player} next next.cmd train " not in line:
            continue
        fields = game_log.kv(line)
        if fields["result"] != "ok":
            continue
        # Classic selects a single producer. The engine logs how many
        # items it queued in n, including partial acceptance of a batch.
        count = int(fields["n"])
        if not 0 < count <= int(fields["b"]) <= 5:
            raise ValueError("invalid training receipt for a single producer")
        time = int(line.split()[1])
        if ms is not None and time != ms:
            if time < ms:
                raise ValueError("unordered training receipts")
            yield ms, batch
            batch = []
        ms = time
        batch.append((fields["a"], count, fields["first"]))
    if batch:
        yield ms, batch


def first_change(first, second, names):
    def describe(batch):
        return "/".join(f"{names[kind]}*{count}@{producer}" for kind, count, producer in batch)

    for a, b in zip_longest(first, second):
        if a == b:
            continue
        ms = min(batch[0] for batch in (a, b) if batch)
        old, new = (batch[1] if batch and batch[0] == ms else [] for batch in (a, b))
        routing = [v[:2] for v in old] == [v[:2] for v in new]
        return dict(ms=ms, change="producer" if routing else "orders", previous=describe(old), updated=describe(new))
    return dict(ms="", change="same", previous="", updated="")


def compare(control, candidate, seed, seat, names):
    games, traces = [], []
    for folder in (control, candidate):
        report = game_log.read(folder / "game.log")[0]
        if int(report["seed"]) != seed:
            raise ValueError(f"wrong seed in {folder}")
        ticks = folder / "ticks"
        trace = sim_oracle.tick_lines(ticks)
        if not trace or sim_oracle.tick_gap(ticks, trace):
            raise ValueError(f"missing ticks in {folder}")
        traces.append(trace)
        games.append(batches(game_log.path_lines(folder / "game.log"), seat))
    first = first_change(*games, names)
    diff = sim_oracle.first_tick_difference(*traces)
    if diff and diff[2] == "ends":
        raise ValueError("one trace ends before the first changed tick")
    changed = int(traces[0][diff[0]][1]["ms"]) if diff else ""
    return dict(seed=seed, seat=seat, **first, changed_tick_ms=changed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bank", type=Path, required=True)
    parser.add_argument("--swap", type=Path, required=True)
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    args = parser.parse_args()
    names = priority.units()
    rows = []
    for seed in args.seeds:
        root = args.bank / str(seed)
        for seat, trial in enumerate((root / "candidate", args.swap / str(seed)), 1):
            rows.append(compare(root / "control", trial, seed, seat, names))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
