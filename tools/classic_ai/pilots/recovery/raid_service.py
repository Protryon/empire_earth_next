"""Track the original raiders after a breach, including later assignments and upgrades."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_follow as breach


def service(lines, seat, start, periods):
    """Follow a raid from an uninterrupted game. Count each member and victim once."""
    _, order, team, sent = breach.assignment(lines, seat, start)
    if order["task"] != "raid":
        raise ValueError("expected a raid")
    _, members = breach.march.members_after_upgrades(lines, seat, None, sent, team)
    released, later = None, {}
    for ms, tag, d in breach.messages(lines, seat):
        if ms <= sent:
            continue
        # The completion message has no ID. Match the recorded departure
        # clock and strength, and reject an ambiguous second completion.
        if tag == "army.raid" and "back" in d and ms - int(d["ms"]) == sent:
            if released is not None or ms <= start or int(d["sent"]) != len(team):
                raise ValueError("inconsistent raid completion")
            released = ms
        elif tag in ("army.march", "party.sent", "push.sent"):
            roster = d["ids"] if tag == "army.march" else d["members"]
            for item in roster.split(","):
                member = members.get(item.partition(":")[0])
                if member:
                    if released is None:
                        raise ValueError("dispatched again before release")
                    later.setdefault(member, ms)

    fallen, kills, workers, towers = {}, {}, {}, {}
    for ms, player, tag, _, d in breach.march.escort.events(lines, start + 1000 * max(periods)):
        if ms < sent or tag not in ("unit.death", "next.death") or d["unit"] == "pathpoint":
            continue
        if player == seat and d["id"] in members:
            original = members[d["id"]]
            if original in fallen or (original in later and later[original] >= ms):
                raise ValueError("duplicate death or dispatch of a fallen member")
            fallen[original] = ms
            if d["killer"].startswith(f"{3-seat}:b_guard_tower_"):
                towers[original] = ms
        elif player == 3-seat:
            if d["id"] in kills:
                raise ValueError("duplicate credited death")
            if d.get("last") not in members:
                continue
            kills[d["id"]] = ms
            if d["unit"] in breach.march.cf.play.pressure.CITIZENS:
                workers[d["id"]] = ms

    for seconds in periods:
        stop = start + 1000 * seconds

        def after_breach(records):
            return sum(start < ms < stop for ms in records.values())

        yield dict(seat=seat, group=order["group"], members=len(team), sent_ms=sent, breach_ms=start,
                   raid_end_ms=released if released is not None and released < stop else None,
                   seconds=seconds, standing=len(team)-sum(ms <= start for ms in fallen.values()),
                   dead=after_breach(fallen), by_tower=after_breach(towers),
                   deployed_again=after_breach(later), deaths_inflicted=after_breach(kills),
                   citizens=after_breach(workers))


def compare(bank, runs, start, periods):
    """Accept one map and attacking seat from breach_duels.py, with the same opening roster."""
    seen, anchor = set(), None
    # Worker deaths require the killer's ID from the hit on the same tick.
    keep = (" army.march ", " party.sent ", " push.sent ", ".swap ", " army.raid done ", " combat hit ",
            " cp unit.death ", " next.death ", " fort.volley ", " cp building.lost ")
    for row in runs:
        seed, seat, policy = int(row["seed"]), int(row["seat"]), row["policy"]
        if not policy.isascii() or not policy.isalnum() or policy in seen or seat not in (1, 2):
            raise ValueError("invalid or duplicate participant")
        seen.add(policy)
        folder = bank / f"rng{policy}00" / str(seed)
        cfg = json.loads((folder / "config.json").read_text())
        end = breach.panel.replay.copper.read_result(folder)["game_ms"]
        if cfg["seeds"] != [seed] or end != int(row["end_ms"]) or end < start + 1000 * max(periods):
            raise ValueError("wrong game or incomplete observation")
        lines = [s for s in breach.panel.replay.log.path_lines(folder / "game.log")
                 if any(what in s for what in keep)]
        current = seed, seat, breach.assignment(lines, seat, start)
        if anchor is not None and current != anchor:
            raise ValueError("different breach, departure or seat")
        anchor = current
        for result in service(lines, seat, start, periods):
            yield dict(seed=seed, policy=policy, count=int(row["count"]), **result)
    if not seen:
        raise ValueError("no games")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("duels", type=Path, nargs="+")
    parser.add_argument("--start", type=int, required=True, help="shared breach time in ms")
    parser.add_argument("--periods", type=int, nargs="+", default=[90, 260, 600])
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if min(args.periods) < 1 or len(set(args.periods)) != len(args.periods):
        parser.error("periods must be unique positive seconds")
    records = []
    for path in args.duels:
        with path.open(newline="") as stream:
            records.extend(csv.DictReader(stream))
    rows = list(compare(args.bank, records, args.start, args.periods))
    breach.march.cf.panel.write(args.output, rows)
