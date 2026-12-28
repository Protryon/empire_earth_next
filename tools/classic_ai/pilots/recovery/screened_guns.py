"""Read a town defense from a verified local trial, with an optional enemy gun to follow."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defense_reach as reach
import window_pairs as wp

game_log = reach.stops.game_log


def engagement(lines, seat, start, end, target=None):
    """Count accepted attack batches, not unique soldiers or shots fired."""
    stats = dict(first_batch=0, peak_batch=0, buildings_lost=0, towers_lost=0,
                 gun_first_ms=None, gun_batch=None, gun_died_ms=None, gun_hp_lost=None,
                 gun_damage=None, gun_kills=None, gun_buildings=None)
    if target is not None:
        stats.update(gun_batch=0, gun_hp_lost=0, gun_damage=0, gun_kills=0, gun_buildings=0)
    for line in lines:
        parts = line.split(" ", 5)
        if len(parts) < 6 or not parts[1].isdigit() or not start <= int(parts[1]) < end:
            continue
        source, stamp, player, channel, event, body = parts
        elapsed = int(stamp) - start
        own = player == f"p{seat}"
        if source == "EE-GAME" and own and channel == "sample":
            fields = game_log.kv(line)
            stats.update(sample_ms=int(stamp), army=int(fields["army"]), workers=int(fields["citizens"]))
        if source != "EE-AI" or (not own and player != f"p{3 - seat}"):
            continue
        if own and event == "next.cmd" and body.startswith("attack "):
            fields = game_log.kv(body)
            if fields["result"] != "ok":
                continue
            n = int(fields["n"])
            if elapsed < 10000:
                if not stats["first_batch"]:
                    stats["first_batch"] = n
                stats["peak_batch"] = max(stats["peak_batch"], n)
            if target is not None and fields["a"] == target:
                if stats["gun_first_ms"] is None:
                    stats["gun_first_ms"] = elapsed
                stats["gun_batch"] = max(stats["gun_batch"], n)
        elif own and event == "building.lost":
            fields = game_log.kv(body)
            stats["buildings_lost"] += 1
            stats["towers_lost"] += int("tower" in fields["unit"])
            if target is not None and fields.get("last") == target:
                stats["gun_buildings"] += 1
        elif target is not None and event == "unit.death":
            fields = game_log.kv(body)
            if not own and fields.get("id") == target:
                stats["gun_died_ms"] = elapsed
            if own and fields.get("last") == target:
                stats["gun_kills"] += 1
        elif target is not None and event == "hit":
            fields = game_log.kv(body)
            if own and fields.get("victim") == target:
                stats["gun_hp_lost"] += int(fields["hp"])
            if not own and fields.get("source") == target:
                stats["gun_damage"] += int(fields["hp"])
    if "sample_ms" not in stats:
        raise ValueError("no player sample during engagement")
    return stats


def validate(control, trial, seat, start, end, target):
    """The enemy ID is meaningful only if the initial position is shared."""
    if seat not in (1, 2) or start >= end:
        raise ValueError("expected an active seat and a nonempty interval")
    ticks = [(p / "ticks").read_bytes().splitlines() for p in (control, trial)]
    if any(not rows or not rows[0].startswith(b"LOADED ") for rows in ticks) or ticks[0][0] != ticks[1][0]:
        raise ValueError("mismatched loads")
    # An early difference must not hide an incomplete trial recording.
    for rows in ticks:
        for _ in reach.clock(rows, end):
            pass
    tick = reach.boundary(*ticks, end)
    logs = [list(game_log.path_lines(p / "game.log")) for p in (control, trial)]
    order, _ = reach.first_order(*(reach.target_windows.commands(log, seat, end) for log in logs))
    if any(t is not None and t < start for t in (tick, order)):
        raise ValueError("positions diverged before the engagement")
    if target is not None:
        for ms, command in reach.target_windows.commands(logs[0], seat, start + 1):
            if ms == start and command.startswith("attack "):
                fields = game_log.kv(command)
                if fields["a"] == target and fields["result"] == "ok":
                    break
        else:
            raise ValueError("control did not attack this target at the specified time")
    return logs, tick, order


def measure(folder, seconds, prices, *, at=None, target=None, changed=("trial_groups.lua",)):
    config, seed, first, last = wp.arrivals.source(folder)
    control = wp.territory_rows.control_folder(config)
    source = Path(config["source"])
    seat = config["candidate_seat"]
    for pl in (seat, 3 - seat):
        wp.granary_pairs.check_modules(wp.territory_rows.modules(source, pl),
                                       wp.territory_rows.modules(folder, pl),
                                       changed if pl == seat else [])
    save = config["checkpoint"]["at_ms"]
    start = save if at is None else at
    end = start + 1000 * seconds
    # Orders and hits continue after the last 30-second census. Require
    # a common sample in the interval and both tick streams through its end.
    if start < save or start > last or end <= first:
        raise ValueError(f"outside shared recording in {folder}")
    logs, tick, order = validate(control, folder, seat, start, end, target)
    for label, lines in zip(("control", "trial"), logs, strict=True):
        row = dict(seed=seed, seat=seat, trial=folder.name, policy=label, save_ms=save, start_ms=start,
                   seconds=seconds, order_ms=order, tick_ms=tick, target=target)
        row.update(engagement(lines, seat, start, end, target))
        row.update(reach.stops.town.window(lines, seat, start, end, prices))
        row.update(reach.positions(lines, seat, start, end, prices))
        yield row


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("trials", type=Path, nargs="+", help="folders from local_trial.py")
    parser.add_argument("--at-ms", type=int, help="default to the actual checkpoint time")
    parser.add_argument("--target", help="enemy unit ID attacked at the selected time")
    parser.add_argument("--seconds", type=int, required=True)
    parser.add_argument("--changed", nargs="+", default=["trial_groups.lua"],
                        help="exact set of changed modules in the tested seat, opponent must be unchanged")
    args = parser.parse_args()
    prices = reach.exchange.prices()
    rows = [row for trial in args.trials
            for row in measure(trial, args.seconds, prices, at=args.at_ms, target=args.target, changed=args.changed)]
    with args.output.open("x", newline="") as output:
        wp.write(output, rows)
