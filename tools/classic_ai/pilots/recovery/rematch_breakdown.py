"""Inspect building losses and verify extended games in a two-seat Classic rematch."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import granary_pairs
import sim_oracle
import window_pairs
import worker_orders


def records(lines, seat, end):
    """Keep removals with no enemy last hit separate, including gate replacements."""
    counts = Counter()
    for line in lines:
        if " building.lost " not in line:
            continue
        ev = worker_orders.EVENT.match(line)
        if not ev or ev[4] != "building.lost" or int(ev[1]) > end or int(ev[2]) != seat:
            continue
        d = game_log.kv(ev[5])
        category = "wall_or_gate" if crew_losses.wall(d["unit"]) else d["unit"]
        built = int(d["built"])
        if built not in (0, 1):
            raise ValueError("unknown construction state")
        counts[category, built, int(d["last_owner"]) == 3-seat] += 1
    return counts


def losses(inputs):
    for pair in granary_pairs.score_pairs(inputs):
        for row, path in pair:
            seat, end = int(row["seat"]), int(row["last_sample_ms"])
            counts = records(game_log.path_lines(path), seat, end)
            for unit in sorted({k[0] for k in counts}):
                yield dict(seed=row["seed"], seat=seat, policy=row["policy"], through_ms=end, unit=unit,
                           sites_hit=counts[unit, 0, True], sites_other=counts[unit, 0, False],
                           built_hit=counts[unit, 1, True], built_other=counts[unit, 1, False])


def result(report, seat):
    if seat not in (1, 2) or report["exit_code"] or len(report["players"]) != 2 or report["no_human_defeat_hits"]:
        raise ValueError("invalid duel")
    if report["outcome"] == "time-cap" and not report["winners"]:
        return "cap"
    if report["outcome"] == "game-end" and report["winners"] in ([1], [2]):
        return "win" if report["winners"] == [seat] else "loss"
    raise ValueError("unexpected result")


def same_start(a, b):
    if b["seconds"] <= a["seconds"]:
        raise ValueError("extension must raise the time limit")
    if {k: v for k, v in a.items() if k != "seconds"} != {k: v for k, v in b.items() if k != "seconds"}:
        raise ValueError("changed settings or opponent")


def at_end(folder, seed, seat):
    cfg = json.loads((folder / "config.json").read_text())
    report = json.loads((folder / "report.json").read_text())
    if cfg["seeds"] != [int(seed)] or report["setup"]["seed"] != int(seed) or cfg.get("candidate_seat", 1) != seat:
        raise ValueError(f"unexpected seat or map in {folder}")
    if report["setup"]["game_seconds"] != cfg["seconds"]:
        raise ValueError(f"wrong time limit in {folder}")
    ticks = sim_oracle.tick_lines(folder / "ticks")
    if not ticks or sim_oracle.tick_gap(folder / "ticks", ticks) or abs(int(ticks[-1][1]["ms"])-report["game_ms"]) > 1000:
        raise ValueError(f"incomplete run in {folder}")
    return cfg, report, ticks


def continuation(cfg, prefix, new, ticks, seconds):
    same_start(cfg, new)
    extra = len(ticks)-len(prefix)
    if not prefix or new["seconds"] != seconds or extra <= 0 or ticks[:len(prefix)] != prefix:
        raise ValueError("extension does not repeat the original ticks at the expected time limit")
    return extra


def later(inputs, directory, seconds):
    seen = set()
    for _, (row, path) in granary_pairs.score_pairs(inputs):
        tag, seed, seat = row["policy"], row["seed"], int(row["seat"])
        if (seed, seat) in seen or path.parent.parent.name != tag:
            raise ValueError("duplicate seat or wrong version")
        seen.add((seed, seat))
        cfg, old, prefix = at_end(path.parent, seed, seat)
        current = 3-seat  # In these trials the old version is the candidate.
        if row["result"] != result(old, seat) or int(row["end_ms"]) != old["game_ms"]:
            raise ValueError(f"incorrect initial outcome on {seed}")
        extra = 0
        final = old
        if row["result"] == "cap":
            new, final, ticks = at_end(directory / tag / seed, seed, seat)
            extra = continuation(cfg, prefix, new, ticks, seconds)
        out = dict(seed=seed, current_seat=current, first_ms=old["game_ms"], first=result(old, current),
                   result=result(final, current), end_ms=final["game_ms"], original_ticks=len(prefix), extra_ticks=extra)
        for label, index in (("current", current), ("earlier", seat)):
            player, = (a for a in final["players"] if a["index"] == index)
            times = final["epoch_ms"][str(index)]
            for age, name in ((2, "copper"), (3, "bronze"), (4, "dark")):
                out[f"{label}_{name}_ms"] = times[age] if len(times) > age else None
            for key in ("citizens", "army", "strength", "buildings", "epoch"):
                out[f"{label}_{key}"] = player[key]
        yield out
    if not seen or any((n, 3-s) not in seen for n, s in seen):
        raise ValueError("need both seats for every map")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--scores", action="append", nargs=3, required=True, type=Path, metavar=("SCORES", "BASE", "EARLIER"))
    p.add_argument("--extended", type=Path, help="directory of longer games for the original time limits")
    p.add_argument("--seconds", type=int, help="time limit of the longer games")
    args = p.parse_args()
    if (args.extended is None) != (args.seconds is None):
        p.error("supply --extended and --seconds together")
    rows = list(later(args.scores, args.extended, args.seconds) if args.extended else losses(args.scores))
    if not rows:
        p.error("no observations")
    window_pairs.write(sys.stdout, rows)
