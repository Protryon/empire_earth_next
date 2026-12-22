"""Check short, matched timber replays against both full-game references."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tree_choices as trees
import arrivals
import copper
import game_log
import granary_pairs
import sim_oracle
import territory_rows
import worker_orders


def covered(lines, seat, end):
    for line in lines:
        if " crew.bypass " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if event and int(event[2]) == seat and int(event[1]) <= end:
            yield trees.home_site(game_log.kv(event[5]))


def matches(reference, trial):
    """A short replay has to match the full game's checksums through its own time limit."""
    until = copper.read_result(trial)["game_ms"]
    result = copper.compare(reference, trial, allow_drift=True, trial_end_ms=until)
    if not isinstance(result, int) or not result:
        raise ValueError(f"replay {trial} drifted against {reference}: {result}")
    return result


def compare(root, full, seed):
    labels = ("zonemark", "zonewood", "homewood")
    folders = [root / tag / str(seed) for tag in labels]
    config, original, first, end = arrivals.source(folders[0])
    seat = config["candidate_seat"]
    source = Path(config["source"])
    if original != seed:
        raise ValueError("incorrect save")
    for folder in folders:
        other, n, start, stop = arrivals.source(folder)
        if (n, start, stop) != (seed, first, end) or any(other[k] != config[k] for k in (
                "source", "checkpoint", "seconds", "candidate_seat")):
            raise ValueError(f"unmatched sample window on {seed}")
        for p in (1, 2):
            granary_pairs.check_modules(territory_rows.modules(source, p), territory_rows.modules(folder, p),
                                        ["econ.lua"] if p == seat else [])
    logs = [folder / "game.log" for folder in folders]
    ticks = [sim_oracle.tick_lines(folder / "ticks") for folder in folders]
    verified = [matches(full / tag / str(seed), folder)
                for tag, folder in zip(("selfplan", "zonewood"), folders[:2], strict=True)]
    if any(not t or sim_oracle.tick_gap(f / "ticks", t) for f, t in zip(folders, ticks, strict=True)):
        raise ValueError(f"incomplete replay trace on {seed}")
    if verified[0] != verified[1] or any(len(t) != verified[0] for t in ticks):
        raise ValueError(f"different replay lengths on {seed}")

    at_home = list(covered(game_log.path_lines(logs[0]), seat, end))
    original = None
    for i, (label, log) in enumerate(zip(labels, logs, strict=True)):
        changes = list(trees.redirects(game_log.path_lines(log), seat, end, local=True, bypass=i == 0, home=i == 2))
        accepted = [move for move in changes if move[-1]]
        move = next(iter(accepted), None)
        first_ms = move[0] if move else None
        if i == 0:
            if len(at_home) != len(changes):
                raise ValueError(f"unmatched choices on {seed}")
            original = move
        else:
            if i == 1 and move != original:
                raise ValueError(f"first choice differs on {seed}")
            alerts = list(trees.zone_checks(game_log.path_lines(log), seat, end))
            if len(alerts) != len(changes) or any(not r["inside"] for r in alerts):
                raise ValueError(f"no recent evacuation along the original trip on {seed}")
            diff = sim_oracle.first_tick_difference(ticks[0], ticks[i])
            tick = int(ticks[i][diff[0]][1]["ms"]) if diff else None
            trees.check_first_command(game_log.path_lines(logs[0]), game_log.path_lines(log), seat, move, tick)
        summary = dict(seed=seed, seat=seat, policy=label, start_ms=first, end_ms=end, ticks=verified[0],
                       first_ms=first_ms, initial_home=at_home[0] if i == 0 and at_home else None,
                       choices=len(changes), accepted=len(accepted), near_home=sum(at_home) if i == 0 else None)
        for minutes in (2, 5):
            summary.update(trees.follow_cutters(game_log.path_lines(log), seat, end, accepted,
                                                bypass=i == 0, minutes=minutes))
        yield summary


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trials", type=Path)
    parser.add_argument("full", type=Path)
    parser.add_argument("seeds", nargs="+", type=int)
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("duplicate seed")
    rows = [row for n in args.seeds for row in compare(args.trials, args.full, n)]
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
