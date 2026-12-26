"""Verify matched strategy branches and common observation windows from a saved Classic game."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_rally as history

replay = history.replay


def shared_window(original, trial, until):
    """A win may change the end time after both players finished the observation."""
    if min(original["game_ms"], trial["game_ms"]) < until:
        return False
    if original["game_ms"] == trial["game_ms"]:
        return True
    first = min((original, trial), key=lambda report: report["game_ms"])
    return first["outcome"] == "game-end"


def verify(src, arms, root, full, at, start, seat, policies, counts, periods, draw_at, decision, evaluate,
           *, control_seat=None):
    if control_seat is None:
        control_seat = seat
    control = src / f"resume-{at}"
    cert = json.loads((control / "verified.json").read_text())
    after = cert["at_ms"]
    ticks = replay.copper.compare(src, control)
    if cert != replay.local_duel.checkpoint_record(src, control, src/f"checkpoint-{at}.sav", after, ticks):
        raise ValueError("invalid checkpoint")
    cfg = json.loads((src/"config.json").read_text())
    seed, = cfg["seeds"]
    saved = replay.copper.read_result(control)
    end = saved["game_ms"]
    until = start + 1000 * max(periods)
    if (cfg.get("candidate_seat", 1) != control_seat or not at <= after < start <= draw_at < end
            or until > end):
        raise ValueError("wrong seat or incomplete observation")
    original = list(replay.log.path_lines(control / "game.log"))
    reference = replay.events(original, after)
    original_code = replay.rolls.source(src, seat, replay.rolls.HOOKS[decision][0])
    replay.check_modules(src, full, seat, original_code, decision=decision)
    checked = history.check_history(full, control, after, end)
    for n in counts:
        clocks = {}
        for policy in policies:
            tag, code = replay.module(arms, src, policy, seat, draw_at, n, decision=decision)
            if policy == policies[0] and n == 0:
                if code != original_code:
                    raise ValueError("incorrect baseline script")
                lines = original
            else:
                run = root / f"rng{tag}00" / str(seed)
                config = json.loads((run / "config.json").read_text())
                if (config["checkpoint"] != cert or config.get("candidate_seat", 1) != seat
                        or config.get("control_seat", seat) != control_seat
                        or config["seconds"] != cfg["seconds"]
                        or not shared_window(saved, replay.copper.read_result(run), max(until, draw_at+1))):
                    raise ValueError("unmatched checkpoint, seat or stop")
                replay.check_modules(src, run, seat, code, decision=decision)
                lines = list(replay.log.path_lines(run / "game.log"))
            draws = replay.branch(replay.events(lines, after), reference, seat, draw_at, n)
            if policy == policies[0]:
                baseline, expected = lines, draws
            elif draws != expected:
                raise ValueError("unmatched draws")
            control_lines = None if policy == policies[0] else baseline
            for row in evaluate(lines, control_lines, seat, start, draw_at, periods):
                clock = row["from_ms"], row["through_ms"], row["sample_at"]
                if clocks.setdefault(row["seconds"], clock) != clock:
                    raise ValueError("different observation clocks")
                yield dict(seed=seed, seat=seat, count=n, draws="/".join(map(str, draws)), policy=policy,
                           start_ms=start, draw_ms=draw_at,
                           checked_ticks=checked if policy == policies[0] and not n else 0, **row)


def run(description, decision, evaluate, default_periods, *, context=None):
    parser = argparse.ArgumentParser(description=description)
    for name in ("source", "arms", "replays", "full"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--at", type=int, required=True, help="requested save time in ms")
    parser.add_argument("--start", type=int, required=True, help="common start in ms")
    parser.add_argument("--draw-at", type=int, help="time to draw in ms, defaults to the observation start")
    parser.add_argument("--seat", type=int, required=True, choices=(1, 2))
    parser.add_argument("--control-seat", type=int, choices=(1, 2), help="seat with the saved overlay")
    parser.add_argument("--policies", nargs="+", required=True, help="unmodified control first")
    parser.add_argument("--counts", nargs="+", type=int, default=[0])
    parser.add_argument("--periods", nargs="+", type=int, default=default_periods)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", action="store_true")
    mode.add_argument("--score", type=Path)
    args = parser.parse_args()
    draw_at = args.start if args.draw_at is None else args.draw_at
    if (len(set(args.policies)) != len(args.policies) or len(args.policies) < 2
            or len(set(args.counts)) != len(args.counts) or min(args.counts) != 0 or max(args.counts) > 10
            or min(args.periods) < 60 or len(set(args.periods)) != len(args.periods)):
        parser.error("need distinct policies, distinct periods and unique counts from 0 to 10 including 0")
    if args.prepare:
        for policy in args.policies:
            for n in args.counts:
                if n:
                    replay.prepare(args.arms, args.source, policy, args.seat, draw_at, n, decision=decision)
    else:
        if context is not None:
            evaluate = context(args.full, args.seat, args.start, evaluate)
        rows = list(verify(args.source, args.arms, args.replays, args.full, args.at, args.start, args.seat,
                           args.policies, sorted(args.counts), args.periods, draw_at, decision, evaluate,
                           control_seat=args.control_seat))
        replay.rolls.cf.panel.write(args.score, rows)
        print(len(rows), "verified windows")
