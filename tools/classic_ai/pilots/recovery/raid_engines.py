"""Match a raid's actual siege escort and retreat decision with nearby army departures."""
from collections import defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import center_exits
import copper_army_march as march
import raid_parties


def rosters(lines, seat):
    """Read all chunks of each column in order, with its raid observations."""
    teams, sizes = defaultdict(dict), {}
    launches, withdrawals = {}, {}
    for t, body, d in march.decisions(lines, seat, prefixes=("army.march ", "raid.engines ", "raid.balance ")):
        group = d["id"]
        if body.startswith("army.march "):
            key = t, group
            if sizes.setdefault(key, int(d["n"])) != int(d["n"]) or int(d["at"]) != 1 + len(teams[key]):
                raise ValueError("inconsistent march roster")
            for member in d["ids"].split(","):
                uid, unit = member.split(":")
                if uid in teams[key]:
                    raise ValueError("duplicate marching unit")
                teams[key][uid] = unit
        else:
            table = launches if body.startswith("raid.engines ") else withdrawals
            if group in table:
                raise ValueError("duplicate raid observation")
            table[group] = t, d
    for (time, group), team in teams.items():
        if len(team) != sizes[time, group]:
            raise ValueError("partial march roster")
    return teams, launches, withdrawals


def departures(lines, seat):
    """Count only columns with a known class for every member."""
    teams, launches, withdrawals = rosters(lines, seat)
    columns = []
    for (time, group), team in teams.items():
        guns = sum(name in march.GUNS for name in team.values())
        if guns and "-" not in team.values():
            columns.append((time, group, len(team), guns))
    return columns, launches, withdrawals


def match(trip, stamp, balance, columns):
    t, roster = stamp
    if t != trip["at_ms"] or int(roster["n"]) != trip["members"] or trip["sent"] != trip["members"]:
        raise ValueError("observation differs from the raid roster")
    guns, left, free = (int(roster[key]) for key in ("guns", "left", "free"))
    if not 0 <= guns <= trip["members"] or not 0 <= free <= left:
        raise ValueError("impossible siege counts")
    out = {key: trip[key] for key in ("strikers", "duration_ms", "why", "back", "after_citizens")}
    out.update(guns=guns, left=left, free=free)
    if columns:
        # Ties go to the earlier group. This is a timing comparison.
        # Troops that have already left are not available to this raid.
        when, group, size, engines = min(columns, key=lambda m: (abs(m[0]-t), m[0], int(m[1])))
        out.update(march_delta=when-t, march_id=group, march_size=size, march_guns=engines)
    if balance is None:
        if trip["flee_ms"] != "":
            raise ValueError("missing retreat observation")
        return out
    ms, details = balance
    if ms-t != trip["flee_ms"] or trip["own"] != int(details["own"]) or trip["foe"] != int(details["enemy"]):
        raise ValueError("strength or clock differs from retreat command")
    own, enemy, fixed, sites, towers = (int(details[k]) for k in ("own", "enemy", "fixed", "sites", "towers"))
    remaining, near, committed, n = (int(details[k]) for k in ("guns", "near", "committed", "n"))
    if (own < 0 or enemy * 2 <= own * 3 or not 0 <= fixed <= enemy or not 0 <= towers <= sites
            or not 0 <= near <= remaining <= n or not 0 <= committed <= remaining):
        raise ValueError("invalid retreat balance")
    out.update(turn=ms, mobile_enough=int((enemy-fixed)*2 > own*3))
    out.update({"back_"+key: value for key, value in details.items() if key != "id"})
    return out


def observe(control, replay, seat, end):
    """Prove the logger left ticks and the entire pre-existing event stream unchanged."""
    center_exits.verify(control, replay, seat, tags=("engines", "balance"), group="raid")
    lines = list(raid_parties.game_log.path_lines(replay/"game.log"))
    columns, launches, withdrawals = departures(lines, seat)
    observed = {}
    for trip in raid_parties.measure(lines, seat, end, participation=True, returns=True):
        group = trip["group"]
        launch = launches.pop(group, None)
        balance = withdrawals.pop(group, None)
        if trip["phase"] < 3:
            continue
        if not launch:
            raise ValueError("missing raid observation")
        observed[trip["at_ms"], group] = match(trip, launch, balance, columns)
    if launches or withdrawals:
        raise ValueError("observation without a raid")
    return observed
