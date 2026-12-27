"""Count upgrade trips, wall and gate receipts, and idle citizens on a scored Classic panel."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import local_duel as duel
import promotion_delays as trips
import worker_orders


def orders(lines, seat, end):
    build = []
    gates = Counter()
    dispatches = []
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end:
            continue
        ms, verb, body = int(event[1]), event[4], event[5].partition(" | ")[0]
        if verb == "next.error":
            raise ValueError(f"Lua error at {ms}")
        if verb == "next.print" and body.startswith("classic_lua wall.build "):
            d = duel.game_log.kv(body)
            if d["result"] == "ok":
                a, b = (tuple(map(int, point.split(","))) for point in d["at"].split("-"))
                if len(a) != 2 or len(b) != 2:
                    raise ValueError(f"invalid wall endpoints at {ms}")
                # A straight stretch includes its endpoints, also on diagonals.
                build.append((ms, max(abs(a[0] - b[0]), abs(a[1] - b[1])) + 1))
        elif verb == "next.cmd" and body.startswith("gate "):
            gates[duel.game_log.kv(body)["result"]] += 1
        elif (verb in ("next.cmd", "next.members") and body.startswith("garrison ")) or (
                verb == "next.print" and body.startswith("classic_lua promote.wait ")):
            dispatches.append(line)
    sent, waits = trips.orders(dispatches, seat, end)
    counts = Counter(o.target for o in sent)
    short = [ms for ms, length in build if length < 5]
    return dict(walls=len(build), short_walls=len(short), first_short_ms=min(short, default=None),
                gates=gates["ok"], gate_failures=gates.total() - gates["ok"],
                orders=len(sent), selections=sum(len(o.ids) for o in sent),
                workers_sent=len({i for o in sent for i in o.ids}), targets=len(counts),
                peak=max(counts.values(), default=0), over_40=sum(count > 40 for count in counts.values()),
                pauses=len(waits), first_pause_ms=waits[0][0] if waits else None)


def workforce(samples, end):
    """Use common half-minute snapshots, including zeroes, never pad a game past its cutoff."""
    out = {}
    for start, stop in ((60, 80), (80, 100), (100, 120), (120, 150), (150, 180)):
        window = [r for r in samples.values() if start * 60000 <= r["ms"] < stop * 60000 and r["ms"] <= end]
        if len(window) != (stop - start) * 2:
            if end >= stop * 60000:
                raise ValueError(f"incomplete interval at {stop}")
            window = []
        for key in ("workers", "idle", "working", "gather_wood", "gather_gold", "gather_iron"):
            out[f"{key}_{start}_{stop}"] = round(statistics.mean(r[key] for r in window), 2) if window else None
    return out


def inspect(root, row):
    seed, seat = int(row["seed"]), int(row["seat"])
    end, label = int(row["sample_ms"]), row["policy"]
    path = root / str(seed) / f"{seat}-{label}" / "game.log"
    header, _, samples, _ = duel.read(path)
    if (int(header["seed"]) != seed or seat not in (1, 2)
            or samples[seat].get(end // 30000, {}).get("ms") != end):
        raise ValueError(f"unexpected seed, seat or sample for {path}")
    return dict(seed=seed, seat=seat, policy=label, sample_ms=end,
                **orders(duel.game_log.path_lines(path), seat, end), **workforce(samples[seat], end))


def paired(rows):
    keys = set()
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        key = a["seed"], a["seat"], a["sample_ms"]
        if key != (b["seed"], b["seat"], b["sample_ms"]) or a["policy"] == b["policy"] or key[:2] in keys:
            raise ValueError("use distinct policies on each matched map, seat and scoring time")
        keys.add(key[:2])
        yield a
        yield b
    if not keys:
        raise ValueError("empty panel")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path, help="run directory used by dispatch_panel.py")
    p.add_argument("panel", type=Path, help="paired dispatch_panel.py scores")
    p.add_argument("output", type=Path)
    args = p.parse_args()
    with args.panel.open() as stream:
        rows = [inspect(args.root, r) for r in paired(list(csv.DictReader(stream)))]
    with args.output.open("x", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
