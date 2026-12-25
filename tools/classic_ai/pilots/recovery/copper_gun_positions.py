"""Where the ranged weapons in a matched Classic panel died and what they hit first."""
import argparse
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import playtest_walls as walls


def incoming(lines, seat, end):
    """Return the positions at which combat registered hits, in log order."""
    locations = {}
    for line in lines:
        if " combat hit " not in line:
            continue
        event = walls.pressure.EVENT.match(line)
        if not event or int(event[1]) >= end:
            continue
        d = walls.KV(event[5])
        if d["owner"] == str(seat):
            locations.setdefault(d["victim"], []).append((int(event[1]), int(d["x"]), int(d["y"])))
    return locations


def last_position(hits, death):
    """Measure the final sequence of hits on one tile, without assuming the gun stood still between them."""
    eligible = [(ms, x, y) for ms, x, y in hits if ms <= death]
    if not eligible:
        return dict(x=None, y=None, same_tile_hits=0, same_tile_ms=None, first_hit_ms=None)
    last, x, y = eligible[-1]
    i = len(eligible)-1
    while i and eligible[i-1][1:] == (x, y):
        i -= 1
    return dict(x=x, y=y, same_tile_hits=len(eligible)-i, same_tile_ms=last-eligible[i][0],
                first_hit_ms=eligible[0][0])


def lost(lines, row):
    seat, end = int(row["seat"]), int(row["sample_ms"])
    losses = [v for v in walls.gun_losses(lines) if v["seat"] == seat and v["loss_ms"] < end]
    if len(losses) != int(row["guns_dead"]):
        raise ValueError("loss count differs from the panel")
    if not losses:
        return []
    positions = incoming(lines, seat, end)
    key = {k: row[k] for k in ("seed", "seat", "offset", "policy")}
    return [key | v | last_position(positions.get(v["gun"], ()), v["loss_ms"]) for v in losses]


def collect(games, roots):
    seen = set()
    for row in games:
        seed, seat, offset = (int(row[k]) for k in ("seed", "seat", "offset"))
        tag = row["policy"]
        if seat not in (1, 2) or seed < 0 or offset < 0 or not re.fullmatch("[a-z][a-zA-Z0-9]*", tag):
            raise ValueError("invalid panel entry")
        key = seed, seat, offset, tag
        if key in seen:
            raise ValueError("repeated game")
        seen.add(key)
        path = roots[seat-1]/f"rng{tag}{offset:02d}"/str(seed)/"game.log"
        yield from lost(list(panel.audit.LOG.path_lines(path)), row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path)
    parser.add_argument("roots", nargs=2, type=Path, metavar="SEAT_DIRECTORY")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.games.open(newline="") as f:
        panel.write(args.output, list(collect(csv.DictReader(f), args.roots)))
