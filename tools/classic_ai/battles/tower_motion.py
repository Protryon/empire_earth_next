"""Matched stopped and moving targets in the same tower's firing lane."""

import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s
import score

SECONDS = 65
WINDOW = 30_000
MESSAGE = re.compile(r"(?:debugstring )?EE-AI (\d+) p([12]) (.*)")


def schedule():
    for seed in range(1810, 1816):
        gap = 12 + 2 * ((seed - 1810) // 2)
        for tower in (*s.EARLY_TOWERS, s.TOWER):
            bronze = tower == s.TOWER
            for unit in ((s.PIKE, s.LANCER, s.HORSE) if bronze else (s.COPPER[1], s.HORSE)):
                for order in ("tower_stop", "tower_cross"):
                    yield s.Battle("motion", seed, (unit,), (tower,), order=order,
                                   gap=gap, seat=1 + seed % 2, facing=1 - 2*(seed % 2),
                                   start_epoch=3 if bronze else 2)


def measure(lines, seat):
    start = None
    hits, positions, units = [], [], {}
    for raw in lines:
        event = MESSAGE.match(raw)
        if not event:
            continue
        t, who = int(event[1]), int(event[2])
        msg = event[3].partition(" |")[0].removeprefix("next next.print ")
        row = score.fields(msg)
        if msg.startswith("battle.unit "):
            score.require(who not in units, "unexpected additional unit")
            units[who] = row
        elif msg.startswith("battle.cross "):
            score.require(who == seat and start is None, "unexpected lane entry")
            start = t
        elif msg.startswith("battle.motion ") and start is not None and t < start + WINDOW:
            score.require(who == seat, "wrong moving side")
            positions.append((int(row["x"]), int(row["y"])))
        elif msg.startswith("combat hit "):
            score.require(who != seat and row["source"] == units[who]["id"]
                          and row["victim"] == units[seat]["id"], "unexpected hit")
            hits.append((t, int(row["hp"])))
    score.require(start is not None and start + WINDOW <= SECONDS * 1000, "missing or late lane entry")
    tower = units[3-seat]
    x, y, reach = (int(tower[k]) for k in ("x", "y", "range"))
    score.require(positions and all(((u-x)**2 + (v-y)**2)*10000 <= reach**2 for u, v in positions),
                  "missing target or outside tower range")
    hp = int(units[seat]["hp"]) - sum(n for t, n in hits if t < start)
    damage = [n for t, n in hits if start <= t < start + WINDOW]
    left = hp - sum(damage)
    score.require(0 <= left <= hp and hp > 0, "invalid health at lane entry or finish")
    return dict(entry_ms=start, hp=hp, damage=sum(damage), hits=len(damage),
                remaining=left, samples=len(positions), tiles=len(set(positions)))


def compare(root):
    cases = list(schedule())
    actual = [s.Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    setup = json.loads((root / "setup.json").read_text())
    score.require(actual == cases and setup["seconds"] == SECONDS, "unexpected schedule or duration")
    results = []
    for i, (case, capture) in enumerate(zip(cases, score.score(root, quiet=True), strict=True)):
        with (root / f"{i:05}" / "trace").open() as lines:
            trial = measure(lines, case.seat)
        if i % 2:
            score.require(all(results[-1][k] == trial[k] for k in ("entry_ms", "hp")),
                          "approaches differ")
            score.require(trial["tiles"] > 1, "moving target did not move")
        else:
            score.require(trial["tiles"] == 1, "stationary target moved")
        results.append(dict(index=i, seed=case.seed, seat=case.seat, gap=case.gap,
                            target=case.attack[0], tower=case.defense[0], order=case.order,
                            **trial, replay=capture["replay"]))
    return results


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--score", type=Path)
    args = p.parse_args()
    if args.score:
        score.csv_file(args.out, compare(args.score))
    else:
        args.out.write_text(json.dumps([b.record() for b in schedule()]))


if __name__ == "__main__":
    main()
