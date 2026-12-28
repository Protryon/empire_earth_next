"""Compare the same assault roster on both sides of a decision to pursue or withdraw."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march
import defense_reach as reach

stops = reach.stops


def events(lines, seat, end):
    for ms, text, data in march.decisions(lines, seat, prefixes=("push.sent ", "push.press ", "army.push ")):
        if ms >= end:
            return
        yield ms, text.split()[0], data


def first(notes):
    return next(((ms, d) for ms, tag, d in notes if tag == "push.press"), (None, None))


def roster(notes, at, press):
    latest, team = None, {}
    for ms, tag, d in notes:
        if ms > at:
            break
        if tag == "push.sent" and d["id"] == press["id"]:
            if int(d["n"]) != int(press["sent"]) or (latest is not None and ms != latest):
                raise ValueError("ambiguous departure for the continuing assault")
            latest = ms
            for uid in d["members"].split(","):
                if not uid.isdecimal() or int(uid) <= 0 or uid in team:
                    raise ValueError("invalid or repeated member of a push")
                team[uid] = ""
    if latest is None or len(team) != int(press["sent"]):
        raise ValueError("incomplete original roster")
    return latest, team


def withdrawal(notes, at, departed):
    for ms, tag, d in notes:
        if ms >= at and tag == "army.push" and "why" in d and "alive" in d and ms - int(d["ms"]) == departed:
            return ms, d
    return None, {}


def match(notes, at, press):
    left, right = (roster(stream, at, press) for stream in notes)
    if left != right:
        raise ValueError("different original rosters")
    departed, team = left
    ms, back = withdrawal(notes[0], at, departed)
    if (ms != at or back.get("why") != "bled" or
            any(back[k] != press[k] for k in ("sent", "alive", "own", "foe", "at"))):
        raise ValueError("the original column did not withdraw at the matched strength and position")
    return departed, team


def measure(root, a, b, prices):
    end, seat = int(a["sample_ms"]), int(a["seat"])
    paths = [root / r["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    notes = [list(events(lines, seat, end)) for lines in logs]
    if first(notes[0])[0] is not None:
        raise ValueError("first policy must use ordinary withdrawals")
    at, press = first(notes[1])
    tick = reach.boundary(*[(p / "ticks").read_bytes().splitlines() for p in paths], end)
    if tick is not None and (at is None or tick < at):
        raise ValueError("games changed before the decision to continue")
    if at is not None:
        departed, team = match(notes, at, press)
    for r, lines, stream in zip((a, b), logs, notes, strict=True):
        result = dict(seed=r["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                      policy=r["policy"], end_ms=end, at_ms=at, decisions=sum(t == "push.press" for _, t, _ in stream))
        if at is not None:
            back, why = withdrawal(stream, at, departed)
            result.update(departed=departed, group=press["id"], sent=len(team), alive=press["alive"],
                          own=press["own"], foe=press["foe"], xy=press["at"], back_ms=back, reason=why.get("why"))
            for seconds in (120, 300):
                stop = at + 1000 * seconds
                if stop > end:
                    continue
                party = march.fight(lines, seat, team, at, stop, prices, follow=True,
                                    departed=departed, structures=True)
                # Push logs give IDs only. Skip counters that require a weapon class.
                for k in ("dead", "lost", "killed", "exchange", "citizens", "buildings", "towers", "barriers",
                          "farms", "other_buildings", "by_tower", "shooters", "dealt", "taken"):
                    result[f"{k}_{seconds}"] = party[k]
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
