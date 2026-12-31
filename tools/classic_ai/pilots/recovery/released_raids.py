"""Follow land raiders for two minutes after their commander disbands."""
import argparse
import csv
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_parties as raid

WINDOW = 120_000
MESSAGES = ("party.sent ", "party.release ", "army.raid ", "group id=", "group gone ", "army.roster ",
            "party.swap ", "army.swap ", "push.swap ", "push.sent ")


def released(lines, seat, end=None, *, all_handoffs=False):
    """Charge deaths once to the most recent raid. Do not infer arrival from back."""
    active = escape = place = roster = None
    watch, reports = {}, []
    last = 0
    for line in lines:
        event = raid.worker_orders.EVENT.match(line)
        if not event:
            continue
        ms, player, verb = int(event[1]), int(event[2]), event[4]
        if end is not None and ms > end:
            continue
        last = max(ms, last)
        if player != seat:
            continue
        if verb in ("unit.death", "next.death"):
            d = raid.game_log.kv(event[5])
            uid = d.get("id")
            if active:
                active.members.discard(uid)
            previous = watch.pop(uid, None)
            if previous and ms - previous["released_ms"] <= WINDOW:
                death(previous, seat, ms, d)
            continue
        if verb != "next.print":
            continue
        body = event[5].partition(" | ")[0].removeprefix("classic_lua ")
        if not body.startswith(MESSAGES):
            continue
        d = raid.game_log.kv(body)
        if body.startswith("party.sent "):
            if active is None:
                active = raid.Party(ms, d, "")
                escape = place = roster = None
            active.add(ms, d)
            for uid in d["members"].split(","):
                if old := watch.pop(uid, None):
                    if ms - old["released_ms"] <= WINDOW:
                        old["another_raid"] += 1
        elif body.startswith(("party.swap ", "army.swap ", "push.swap ")):
            old, new = d["old"], d["new"]
            if active and old in active.members:
                active.members.remove(old)
                active.members.add(new)
            if old in watch:
                report = watch.pop(old)
                if old in report["reassigned"]:
                    report["reassigned"].remove(old)
                    report["reassigned"].add(new)
                watch[new] = report
        elif body.startswith(("army.roster ", "push.sent ")):
            for uid in d["units" if body.startswith("army.") else "members"].split(","):
                if uid in watch:
                    row = watch[uid]
                    if ms - row["released_ms"] <= WINDOW:
                        row["reassigned"].add(uid)
        elif active and body.startswith("army.raid sent="):
            active.launch(ms, d)
        elif active and body.startswith("party.release "):
            if roster is None:
                roster = raid.Party(ms, dict(d, phase=active.phase), "")
            if d["id"] != active.group:
                raise ValueError(f"wrong group at release {ms}")
            place = d if all(int(d[k]) >= 0 for k in ("x", "y", "tx", "ty")) else None
            roster.add(ms, dict(d, phase=active.phase))
        elif active and body.startswith("army.raid done "):
            if ms - active.at != int(d["ms"]) or active.sent != int(d["sent"]):
                raise ValueError(f"unmatched release at {ms}")
            if roster and (ms != roster.at or len(roster.members) != roster.expected
                           or roster.expected != int(d["back"])):
                raise ValueError(f"incomplete release at {ms}")
            withdrawing = escape is not None and d.get("task") == "retreat"
            if withdrawing or all_handoffs:
                members = roster.members if roster else active.members
                gap = None
                if place and (withdrawing or roster):
                    gap = round(math.hypot(int(place["tx"]) - int(place["x"]),
                                           int(place["ty"]) - int(place["y"])), 2)
                row = dict(seat=seat, group=active.group, age=active.phase, sent_ms=active.at,
                           departed=active.sent, escape_ms=escape, released_ms=ms,
                           retreat_ms=ms-escape if withdrawing else None,
                           reported=int(d["back"]), inferred=len(active.members), tracked=len(members),
                           roster="recorded" if roster else "inferred", last_distance=gap,
                           another_raid=0, reassigned=set(), lost=0, first_minute=0, towers=0,
                           attacking=0, after_assignment=0)
                if all_handoffs:
                    row.update(task=d.get("task"), reason=d.get("why"))
                reports.append(row)
                for uid in members:
                    watch[uid] = row
            active = None
        elif active and d.get("id") == active.group:
            if body.startswith("group gone "):
                active = None
            elif body.startswith("army.raid escape "):
                escape = ms
            elif body.startswith("group id=") and d.get("task") == "retreat":
                place = d

    for row in reports:
        row["other_assignment"] = len(row.pop("reassigned"))
        row["observed_ms"] = min(WINDOW, (last if end is None else end) - row["released_ms"])
        yield row


def held(lines, seat, end=None):
    """Track the explicit roster for two minutes from the decision to keep control."""
    reports = []
    active = []
    last = 0
    for line in lines:
        event = raid.worker_orders.EVENT.match(line)
        if not event:
            continue
        ms = int(event[1])
        if end is not None and ms > end:
            continue
        last = max(last, ms)
        if int(event[2]) != seat:
            continue
        verb = event[4]
        note = verb == "next.print"
        body = event[5].partition(" | ")[0].removeprefix("classic_lua ")
        if note:
            if not body.startswith(MESSAGES + ("cover.sent ",)):
                continue
        elif verb not in ("unit.death", "next.death"):
            continue
        d = raid.game_log.kv(body)
        active = [item for item in active if ms - item[0].at <= WINDOW]
        if note and body.startswith("cover.sent "):
            if not active or active[-1][0].group != d["id"]:
                party = raid.Party(ms, d, "")
                row = dict(seat=seat, group=party.group, age=party.phase, held_ms=ms,
                           held=party.expected, released_ms=None, back=None, lost=0,
                           before_release=0, after_release=0, after_raid=0, towers=0)
                active.append((party, row, set(), set()))
                reports.append((party, row))
            active[-1][0].add(ms, d)
            active[-1][2].update(d["members"].split(","))
            continue
        for party, row, live, reused in active:
            if note and body.startswith(("party.swap ", "army.swap ", "push.swap ")):
                for ids in (live, reused):
                    if d["old"] in ids:
                        ids.remove(d["old"])
                        ids.add(d["new"])
            elif note and body.startswith("party.sent "):
                reused.update(live.intersection(d["members"].split(",")))
            elif note and body.startswith("army.raid done "):
                if row["released_ms"] is None and row["held_ms"] >= ms - int(d["ms"]):
                    row.update(released_ms=ms, back=int(d["back"]))
            elif not note and d.get("id") in live:
                live.remove(d["id"])
                owner, _, source = d.get("killer", "").partition(":")
                if owner.isdecimal() and int(owner) not in (0, seat):
                    row["lost"] += 1
                    row["towers"] += source.startswith("b_guard_tower")
                    if d["id"] in reused:
                        row["after_raid"] += 1
                    elif row["released_ms"] is None:
                        row["before_release"] += 1
                    else:
                        row["after_release"] += 1

    for party, row in reports:
        if len(party.members) != party.expected:
            raise ValueError(f"incomplete held roster at {party.at}")
        row["observed_ms"] = min(WINDOW, (last if end is None else end) - party.at)
        yield row


def death(row, seat, ms, fields):
    owner, _, source = fields.get("killer", "").partition(":")
    if owner.isdecimal() and int(owner) not in (0, seat):
        row["lost"] += 1
        row["towers"] += source.startswith("b_guard_tower")
        row["attacking"] += fields.get("goal") == "attack"
        row["first_minute"] += ms - row["released_ms"] <= 60_000
        row["after_assignment"] += fields["id"] in row["reassigned"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("seat", type=int)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--all-handoffs", action="store_true",
                      help="also follow parties disbanded without a withdrawal and include the reason")
    mode.add_argument("--holds", action="store_true",
                      help="follow the explicit cover.sent roster from an extended withdrawal")
    args = parser.parse_args()
    with args.log.open(encoding="latin1") as stream:
        writer = None
        rows = (held(stream, args.seat) if args.holds else
                released(stream, args.seat, all_handoffs=args.all_handoffs))
        for row in rows:
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=list(row))
                writer.writeheader()
            writer.writerow(row)


if __name__ == "__main__":
    main()
