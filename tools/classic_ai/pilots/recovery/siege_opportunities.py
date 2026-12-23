"""Account for town attack decisions, defense losses and new construction in a Classic duel."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import building_pressure
import game_log
import push_orders
import territory_rows
import window_pairs
import worker_orders


def balance(rows, seat, end):
    """Compare age, workforce and army gates on every observed look at the target."""
    for line in rows:
        if " push.balance " not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[1]) > end or int(m[2]) != seat or m[4] != "next.print":
            continue
        fields = game_log.kv(m[5])
        keys = "n own army towers citizens seen peak epoch enemy raid threat"
        d = {k: int(fields[k]) for k in keys.split()}
        eligible = d["n"] >= 20
        if ((eligible and min(d["army"], d["towers"]) < 0)
                or (not eligible and (d["army"], d["towers"]) != (-1, -1))
                or d["seen"] > d["peak"] or d["raid"] not in (0, 1)):
            raise ValueError(f"inconsistent attack check at {m[1]}")
        age = d["epoch"] >= d["enemy"]
        ratio = d["own"]*100 // max(1, d["army"]+d["towers"]) if eligible else None
        power = eligible and d["own"] >= 2*(d["army"]+d["towers"])
        yield dict(ms=int(m[1]), **d, ratio=ratio, old_workers=int(d["citizens"] < d["peak"]),
                   age_ok=int(age), enough=int(eligible), strong=int(power),
                   without_peak=int(age and power), without_towers=int(eligible and age and d["own"] >= 2*d["army"]))


def sample(d):
    finished = int(d["buildings"]) - int(d["unfinished"])
    if finished < 0:
        raise ValueError("invalid number of finished buildings")
    return finished, int(d["towers"])


def defense(lines, seat, start, end):
    """The defender's whole base. A new order need not finish or replace the same object."""
    opponent = 3-seat
    samples = {}
    counts, orders = Counter(), {}
    previous = set()
    buildings = building_pressure.production_ids()[0]
    for line in lines:
        if line.startswith("EE-GAME "):
            if f" p{opponent} sample " in line:
                ms = int(line.split()[1])
                if ms in (start, end):
                    samples[ms] = sample(game_log.kv(line))
            continue
        if " building.lost " not in line and " next.cmd build " not in line and " push.column " not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or not start < int(m[1]) <= end:
            continue
        d = game_log.kv(m[5])
        if int(m[2]) == seat:
            if m[4] == "next.print" and " push.column " in m[5]:
                power, army, high = (int(d[k]) for k in ("power", "army", "strongest"))
                counts["tested"] += 1
                counts["qualified"] += power >= 2*(army+high)
            continue
        if int(m[2]) != opponent:
            continue
        if m[4] == "building.lost" and int(d["built"]):
            counts["lost"] += 1
            if int(d["last_owner"]) == seat:
                counts["hit"] += 1
                counts["hit_towers"] += "tower" in d["unit"]
                counts["hit_centers"] += d["unit"] in ("b_town_center", "b_capitol")
                previous.add(d["unit"])
        elif m[4] == "next.cmd" and m[5].startswith("build ") and d["result"] == "ok":
            target = int(d["b"])
            if target > 0 and target not in orders:
                unit = buildings[d["a"]]
                orders[target] = unit
                counts["same_class"] += unit in previous
                counts["new_towers"] += "tower" in unit
    first, old_towers = samples[start]
    last, new_towers = samples[end]
    return dict(first_built=first, last_built=last, first_towers=old_towers, last_towers=new_towers,
                starts=len(orders), inferred_additions=last-first+counts["lost"],
                **{k: counts[k] for k in ("tested", "qualified", "lost", "hit", "hit_towers",
                                          "hit_centers", "same_class", "new_towers")})


def rows(folders, observe):
    seen = set()
    for folder in folders:
        cfg, seed, start, end = arrivals.source(folder)
        seat, tag = cfg["candidate_seat"], folder.parent.name
        if (seed, seat, tag) in seen:
            raise ValueError("duplicate comparison")
        seen.add((seed, seat, tag))
        control = territory_rows.control_folder(cfg)
        if observe:
            ticks = (folder / "ticks").read_bytes()
            if not ticks or ticks != (control / "ticks").read_bytes():
                raise ValueError(f"observer changed the game on {seed}")
            records = list(balance(game_log.path_lines(folder / "game.log"), seat, end))
            if not records:
                raise ValueError(f"no attack checks on {seed}")
            for row in records:
                yield dict(seed=seed, seat=seat, **row)
        else:
            for policy, d in (("control", control), (tag, folder)):
                lines = list(game_log.path_lines(d / "game.log"))
                yield dict(seed=seed, seat=seat, trial=tag, policy=policy, through_ms=end,
                           **push_orders.measure(lines, seat, end), **defense(lines, seat, start, end))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--observe", action="store_true")
    p.add_argument("folders", type=Path, nargs="+")
    args = p.parse_args()
    window_pairs.write(sys.stdout, list(rows(args.folders, args.observe)))
