"""Trace the same returning raid members through the main army's open class requests."""
import argparse
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import copper_scouts as scouts
import metal_crews

NOTES = ("party.need", "party.filled", "party.pool")


def append_chunk(group, data, field, length):
    if len(group)+1 != int(data["k"]):
        raise ValueError("missing or duplicated roster chunk")
    items = data[field].split(",")
    if not all(items) or len(items) + len(group) > int(data[length]):
        raise ValueError("bad roster")
    group.extend(items)


def trace(lines, seat, epoch_ms, end):
    members, filled, need = defaultdict(list), defaultdict(list), defaultdict(list)
    size, total, available, raids = {}, {}, [], []
    releases, roster = [], {}
    for ms, verb, text in metal_crews.events(lines, seat, end):
        if verb != "next.print" or not text.startswith("classic_lua "):
            continue
        msg = text.removeprefix("classic_lua ")
        fields = metal_crews.game_log.kv(msg)
        if msg.startswith("party.need "):
            key = (ms, int(fields["id"]))
            append_chunk(need[key], fields, "classes", "slots")
            size[key] = int(fields["slots"])
        elif msg.startswith("party.filled "):
            key = (ms, int(fields["id"]), int(fields["mission"]), int(fields["slots"]))
            append_chunk(filled[key], fields, "ids", "n")
            total[key] = int(fields["n"])
        elif msg.startswith("party.pool "):
            if int(fields["min"]) != 16:
                raise ValueError("unexpected raid size")
            available.append((ms, fields))
        elif msg.startswith("party.sent "):
            if roster.setdefault(ms, int(fields["n"])) != int(fields["n"]):
                raise ValueError("inconsistent roster size")
            members[ms].extend(fields["members"].split(","))
        elif ms >= epoch_ms and msg.startswith("army.raid sent="):
            # G.add checks for missing and converted units. The requested
            # count in army.raid can exceed the final roster in party.sent.
            if (not 0 < len(members[ms]) == roster.get(ms) <= int(fields["sent"])
                    or len(set(members[ms])) != len(members[ms])):
                raise ValueError("incomplete raid")
            raids.append(ms)
        elif ms >= epoch_ms and msg.startswith("army.raid done "):
            releases.append((ms, int(fields["ms"]), int(fields["back"])))
    if any(size[k] != len(v) for k, v in need.items()) or any(
            total[k] != len(v) or len(set(v)) != len(v) for k, v in filled.items()):
        raise ValueError("incomplete army trace")
    return members, filled, need, available, raids, releases


def follow(lines, seat, epoch_ms, end, index=1):
    members, filled, need, available, raids, releases = trace(lines, seat, epoch_ms, end)
    at = raids[index]
    party = set(members[at])
    (back, alive), = [(t, n) for t, dt, n in releases if t-dt == at]
    if alive != len(party):
        raise ValueError("expected all members to return")
    (encounter, group, remaining, ids), = [(t, gid, left, ids) for (t, gid, mission, left), ids in filled.items()
                                          if t == back and mission == 2 and party.intersection(ids)]
    (request, choices), = [(t, slots) for (t, gid), slots in need.items() if gid == group]
    if not at <= request < back or len(choices) < len(ids) + remaining:
        raise ValueError("unmatched requests during the raid")
    wait = [(t, row) for t, row in available if t > back and t >= int(row["next"]) and row["push"] == "0"]
    first, pool = wait[0]
    next_at = raids[index+1] if len(raids) > index+1 else None
    if next_at and first > next_at:
        raise ValueError("unobserved raid check")
    later = set(members[next_at]) if next_at else set()
    count = Counter(choices)
    return dict(at_ms=at, sent=len(party), return_ms=back, requested_ms=request, group=group,
                slots=len(choices), classes="/".join(f"{k}={v}" for k, v in sorted(count.items())),
                transfer_ms=encounter, filled=len(ids), from_raid=len(party.intersection(ids)), left=remaining,
                ready_ms=first, pool=int(pool["id"]), available=int(pool["available"]), threat=int(pool["threat"]),
                next_ms=next_at, next_units=len(later), repeated=len(later.intersection(party)),
                delay_ms=next_at-back if next_at else None,
                also_transferred=len(later.intersection(party, ids)))


def measure(root, probe, seed, offsets):
    full, brief = {}, {}
    for arm, watcher, modules in (("home", "retake", ()), ("cluster", "squad", ("lib/groups.lua",))):
        for i in offsets:
            game = panel.audit.load(root, seed, arm, modules, i, full)
            study = panel.audit.load(probe, seed, watcher, (*modules, "army.lua"), i, brief)
            if game.draws != study.draws or game.roll_ms != study.roll_ms:
                raise ValueError("different Copper roll")
            checked = scouts.verify_survey(study, game, offset=i, seconds=4500, observation=NOTES)
            # Trace group transfers on the probe, then look up the next raid
            # even when it did not depart until after minute 75.
            lines = list(panel.audit.LOG.path_lines(study.path/"game.log"))
            lines.extend(line for line in panel.audit.LOG.path_lines(game.path/"game.log")
                         if " next next.print classic_lua " in line and line.startswith("EE-AI ")
                         and int(line.split(" ", 2)[1]) > 4500000)
            yield dict(seed=seed, seat=study.seat, policy=arm, offset=i, verified_events=checked,
                       verified_ticks=len((study.path/"ticks").read_bytes().splitlines()),
                       **follow(lines, study.seat, study.roll_ms, 9000000))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    panel.write(args.output, list(measure(args.root, args.probe, 895, [5, 10])))
