"""Check a paired Classic retreat probe and count changes in evacuation orders."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

PROBE = re.compile(r"^EE-AI \d+ p\d+ \S+ next\.print classic_lua (militia\.path|temple\.order) ")
WINDOW_MS = 8000


def check_pair(root):
    """Only the probe lines may differ between the two games."""
    base, trial = root / "control", root / "candidate"
    for name in ("ticks", "economy.json"):
        data = (base / name).read_bytes()
        if not data or data != (trial / name).read_bytes():
            raise ValueError(f"{name} differs or is empty")
    log = trial / "game.log"
    ordinary = (line for line in game_log.path_lines(log) if not PROBE.match(line))
    for n, (a, b) in enumerate(zip(game_log.path_lines(base / "game.log"), ordinary, strict=True), 1):
        if a != b:
            raise ValueError(f"probe changed gameplay at control line {n}")
    return log


def fingerprint(ids):
    # The simulator folds the ordered unit IDs into the move receipt.
    value = 2166136261
    for unit in ids:
        value = ((value ^ unit) * 16777619) & 0xffffffff
    return f"{value:08x}"


def events(lines, player):
    pattern = re.compile(
        rf"^EE-AI (\d+) p{player} \S+ (?:next\.print classic_lua (militia run|militia\.path)|next\.cmd (move)) "
    )
    for line in lines:
        match = pattern.match(line)
        if match:
            yield int(match[1]), match[2] or match[3], game_log.kv(line)


def orders(lines, player):
    """Join each movement receipt to all of its diagnostic roster chunks."""
    stream = events(lines, player)

    def expect(ms, name):
        item = next(stream, None)
        if item is None or item[:2] != (ms, name):
            raise ValueError(f"missing {name} at {ms}")
        return item[2]

    for ms, kind, fields in stream:
        if kind == "move":
            continue  # An ordinary move outside an evacuation.
        if kind != "militia run":
            raise ValueError(f"unmatched retreat chunk at {ms}")
        count = int(fields["citizens"])
        if count == 0:
            continue
        receipt = expect(ms, "move")
        if receipt["result"] != "ok" or int(receipt["n"]) != count:
            raise ValueError(f"unconfirmed retreat at {ms}")
        roster = {}
        while len(roster) < count:
            chunk = expect(ms, "militia.path")
            if (int(chunk["start"]) != len(roster) + 1 or int(chunk["count"]) != count
                    or chunk["x"] != receipt["a"] or chunk["y"] != receipt["b"]):
                raise ValueError(f"inconsistent retreat chunk at {ms}")
            for entry in chunk["units"].split(","):
                unit, x, y, action = entry.split(":")
                if int(unit) in roster or len(roster) == count:
                    raise ValueError(f"invalid retreat roster at {ms}")
                roster[int(unit)] = int(x), int(y), action
        if int(receipt["first"]) != next(iter(roster)) or receipt["ids"] != fingerprint(roster):
            raise ValueError(f"unconfirmed retreat roster at {ms}")
        yield ms, (int(receipt["a"]), int(receipt["b"])), roster


def repeat_kind(last, ms, goal, x, y, action):
    """Compare issued directions from the current tile, not the path walked."""
    if last is None or ms - last[0] > WINDOW_MS:
        return None
    if action != "move":
        return "other_action"
    old = last[1]
    if old == goal:
        return "same_goal"
    if (old[0] - x) * (goal[0] - x) + (old[1] - y) * (goal[1] - y) < 0:
        return "reversal"
    return "redirected"


def summarize(moves, details=False, *, after_ms=None, until_ms=None):
    """Count orders in (after_ms, until_ms], keeping prior movement history."""
    previous, affected, rows = {}, set(), []
    counts = Counter(orders=0, workers=0, repeated=0, moving=0, same_goal=0, reversals=0, max_reversals=0)
    for ms, goal, roster in moves:
        if after_ms is not None and ms <= after_ms:
            previous.update((unit, (ms, goal)) for unit in roster)
            continue
        if until_ms is not None and ms > until_ms:
            continue  # Still validate every receipt through the end of the game.
        counts["orders"] += 1
        counts["workers"] += len(roster)
        turns = 0
        for unit, (x, y, action) in roster.items():
            change = repeat_kind(previous.get(unit), ms, goal, x, y, action)
            previous[unit] = ms, goal
            if change is None:
                continue
            counts["repeated"] += 1
            if change == "other_action":
                continue
            counts["moving"] += 1
            if change == "same_goal":
                counts["same_goal"] += 1
            elif change == "reversal":
                turns += 1
                affected.add(unit)
        counts["reversals"] += turns
        counts["max_reversals"] = max(counts["max_reversals"], turns)
        if details:
            rows.append(dict(ms=ms, goal=goal, workers=len(roster), reversals=turns))
    counts["workers_reversed"] = len(affected)
    result = dict(counts)
    if details:
        result["moves"] = rows
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pair", type=Path, help="seed folder with control and candidate games")
    parser.add_argument("--player", type=int, default=1)
    parser.add_argument("--after-ms", type=int, help="count orders strictly after this game time")
    parser.add_argument("--until-ms", type=int, help="count orders through this game time, inclusive")
    parser.add_argument("--details", action="store_true", help="include each confirmed retreat")
    args = parser.parse_args()
    if args.after_ms is not None and args.until_ms is not None and args.after_ms >= args.until_ms:
        parser.error("--after-ms must be earlier than --until-ms")
    log = check_pair(args.pair)
    moves = orders(game_log.path_lines(log), args.player)
    print(json.dumps(summarize(moves, args.details, after_ms=args.after_ms, until_ms=args.until_ms)))
