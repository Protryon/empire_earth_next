"""Follow the same reservists in a verified replay and in alternative defenses."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as cover
import raid_parties
import screened_guns as guns


def attacks(lines, seat, end):
    """A long selection needs several prints. Require the corresponding command."""
    pending = None
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua reserve.attack "):
            fields = cover.kv(body)
            offset = int(fields.pop("offset"))
            members = fields.pop("ids").split(",")
            if pending is None:
                pending = ms, fields, []
            if pending[:2] != (ms, fields) or offset != len(pending[2]) + 1:
                raise ValueError(f"broken selection at {ms}")
            pending[2].extend(members)
        if verb == "next.cmd" and pending:
            time, fields, ids = pending
            pending = None
            cmd = cover.kv(body)
            if (time != ms or not body.startswith("attack ") or fields["target"] != cmd["a"]
                    or len(ids) != len(set(ids)) or len(ids) != int(fields["size"])
                    or len(ids) != int(cmd["n"]) or ids[0] != cmd["first"]
                    or cmd["ids"] != cover.retreat_audit.fingerprint(list(map(int, ids)))):
                raise ValueError(f"unmatched selection at {ms}")
            if cmd["result"] == "ok":
                yield ms, fields, set(ids)
    if pending:
        raise ValueError("missing attack command")


def swap(verb, body):
    if verb == "next.print" and body.startswith(("classic_lua party.swap ", "classic_lua push.swap ",
                                                "classic_lua army.swap ")):
        record = cover.kv(body)
        return record["old"], record["new"]
    return None, None


def last_party(lines, seat, at):
    """Use the latest completed raid only. A second launch can reuse the same soldiers."""
    records = list(raid_parties.measure(lines, seat, at))
    if not records or records[-1]["back"] == "":
        raise ValueError("expected a completed raid")
    raid = records[-1]
    ids = set()
    for ms, verb, body in cover.events(lines, seat, at):
        if ms < raid["at_ms"]:
            continue
        if verb == "next.print" and body.startswith("classic_lua party.sent "):
            fields = cover.kv(body)
            if ms == raid["at_ms"] and fields["id"] == raid["group"]:
                ids.update(fields["members"].split(","))
        old, new = swap(verb, body)
        if old in ids:
            ids.remove(old)
            ids.add(new)
    if len(ids) != raid["members"]:
        raise ValueError("incomplete raid membership")
    return raid, ids


def losses(lines, seat, start, end, members, raiders):
    """Count enemy combat kills through the selected time, including after a new order."""
    live = {unit: unit for unit in members}
    dead = returning = attacking = 0
    for ms, verb, body in cover.events(lines, seat, end):
        if ms < start:
            continue
        old, new = swap(verb, body)
        if old in live:
            if new in live:
                raise ValueError(f"ambiguous replacement at {ms}")
            live[new] = live.pop(old)
        if verb != "unit.death":
            continue
        fields = cover.kv(body)
        unit = live.pop(fields["id"], None)
        if (unit is not None and fields["killer"].startswith(f"{3-seat}:")
                and int(fields["x"]) >= 0 and int(fields["y"]) >= 0):
            dead += 1
            returning += unit in raiders
            attacking += fields["goal"] == "attack"
    return dict(dead=dead, raid_dead=returning, attacking_dead=attacking)


def compare(observer, trials, at, seconds):
    config, seed, _, _ = guns.wp.arrivals.source(observer)
    seat = config["candidate_seat"]
    control = guns.wp.territory_rows.control_folder(config)
    # Match the trace to the unchanged continuation, including the load record.
    ticks = (observer / "ticks").read_bytes()
    if not ticks or not (control / "ticks").read_bytes().startswith(ticks):
        raise ValueError("observer changed play")
    for _ in guns.reach.clock(ticks.splitlines(), at):
        pass
    matches = [(fields, ids) for ms, fields, ids in attacks(
        guns.game_log.path_lines(observer / "game.log"), seat, at) if ms == at]
    if len(matches) != 1:
        raise ValueError("expected one accepted reserve attack at the selected time")
    fields, members = matches[0]
    original = list(guns.game_log.path_lines(Path(config["source"]) / "game.log"))
    raid, raiders = last_party(original, seat, at)
    history = dict(seed=seed, seat=seat, at_ms=at, post=fields["post"], origin=fields["at"],
                   enemies=fields["foes"], target=fields["target"], kind=fields["kind"], to=fields["to"],
                   size=len(members), raid_ms=raid["at_ms"], released_ms=raid["at_ms"] + raid["duration_ms"],
                   sent=raid["sent"], back=raid["back"], citizens=raid["citizens"],
                   joined=len(members & raiders))
    for trial in trials:
        other, n, _, _ = guns.wp.arrivals.source(trial)
        if n != seed or any(config[k] != other[k] for k in ("source", "candidate_seat", "checkpoint")):
            raise ValueError("different starting position")
        duration = max(seconds)
        # Also check the opponent, the exact set of modified files, and the first different order.
        rows = list(guns.measure(trial, duration, guns.reach.exchange.prices(), at=at, target=fields["target"]))
        for root, row in zip((control, trial), rows, strict=True):
            lines = list(guns.game_log.path_lines(root / "game.log"))
            for sec in seconds:
                yield dict(**history, trial=trial.name, policy=row["policy"], seconds=sec,
                           order_ms=row["order_ms"], **losses(lines, seat, at, at + sec*1000, members, raiders))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("observer", type=Path, help="local trial with the rostertrace patch")
    parser.add_argument("trials", type=Path, nargs="+")
    parser.add_argument("--at-ms", type=int, required=True)
    parser.add_argument("--seconds", type=int, nargs="+", default=[60, 180, 300])
    args = parser.parse_args()
    if min(args.seconds) <= 0:
        parser.error("positive follow-up required")
    rows = list(compare(args.observer, args.trials, args.at_ms, args.seconds))
    with args.output.open("x", newline="") as f:
        guns.wp.write(f, rows)
