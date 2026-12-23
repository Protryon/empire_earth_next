"""Select Copper reserve failures using only existing Classic control logs."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_temple as temple


def saving(lines, seat, copper, end):
    """Inspect the interval from the request for Bronze up to the first purchase."""
    asked = paid = None
    if copper is not None:
        for line in lines:
            if not line.startswith("EE-AI ") or f" p{seat} next " not in line:
                continue
            _, ms, who, body = line.split(" ", 3)
            ms = int(ms)
            if not copper <= ms <= end or who != f"p{seat}":
                continue
            if "epoch.advance from=2 to=3 " in body:
                asked = asked or ms
            if temple.BRONZE.match(body):
                paid = ms
                break
    start, stop = asked or end+1, paid or end+1
    return dict(request_ms=asked, bronze_paid_ms=paid,
                **temple.defense(lines, seat, start, stop))


def selected(rows, length=5):
    """Fix selection before any of the proposed guards run. Keep even the quiet offsets."""
    counts = Counter()
    seen = set()
    for r in rows:
        key = r["seed"], r["offset"]
        if key in seen or key[1] not in (0, 1, 5, 10):
            raise ValueError("unexpected offset")
        seen.add(key)
        counts[r["seed"]] += r["exposed"]
    if not counts or len(seen) != 4*len(counts):
        raise ValueError("incomplete exposure screen")
    return [n for n in sorted(counts, key=lambda n: (-counts[n], n)) if counts[n] > 0][:length]


def collect(folder, seeds):
    seen = {}
    for n in seeds:
        runs = [temple.audit.load(folder, n, "home", (), i, seen, keep_openings=True)
                for i in (0, 1, 5, 10)]
        for g in runs:
            if g.seat != 1+n % 4//2:
                raise ValueError("unexpected seat")
            end = g.game[2][g.seat][max(g.game[2][g.seat])]["ms"]
            lines = list(temple.audit.LOG.path_lines(g.path/"game.log"))
            yield dict(seed=n, seat=g.seat, offset=g.offset, roll_ms=g.roll_ms, sample_ms=end,
                       **saving(lines, g.seat, g.roll_ms, end))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("seeds", type=int, nargs="+")
    args = p.parse_args()
    rows = list(collect(args.root, args.seeds))
    chosen = selected(rows)
    for r in rows:
        r["rank"] = 1 + chosen.index(r["seed"]) if r["seed"] in chosen else None
    temple.panel.write(args.output, rows)
    print(*chosen)
