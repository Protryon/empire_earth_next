"""Join raid rosters to home alerts, orders to return, and civilian losses in a duel."""
import argparse
from bisect import bisect_left, bisect_right
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as cover
import raid_parties

game_log = raid_parties.game_log


def launches(lines, seat, end):
    """Rosters begin in Copper. Keep dispatch's order separate from the final group state."""
    lines = list(lines)
    alerts, cleared, deaths = [], [], []
    opened = None
    lengths = []
    releases = defaultdict(list)
    sent = {}
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.print":
            if body.startswith("classic_lua dispatch.defend "):
                if opened is not None:
                    raise ValueError(f"nested home alarms at {ms}")
                alerts.append(ms)
                opened = ms
            elif body == "classic_lua dispatch.clear":
                # A continuation can start in an alarm that began before the save.
                lengths.append(ms - opened if opened is not None else None)
                opened = None
                cleared.append(ms)
            elif body.startswith("classic_lua dispatch.release "):
                f = cover.kv(body)
                if f["task"] == "raid":
                    releases[f["id"]].append((ms, f["why"]))
            elif body.startswith("classic_lua army.raid sent="):
                if ms in sent:
                    raise ValueError(f"multiple raids launched at {ms}")
                sent[ms] = cover.kv(body)
        elif verb == "next.death" and body.startswith(("unit=citizen ", "unit=female_citizen ")):
            f = cover.kv(body)
            if (int(f["x"]) >= 0 and int(f["y"]) >= 0 and f["killer"].startswith(f"{3 - seat}:")):
                deaths.append(ms)
    for party in raid_parties.measure(lines, seat, end, participation=True):
        ms = party["at_ms"]
        launch = sent[ms]
        if party["members"] != party["sent"] or int(launch["enemy"]) != 3 - seat:
            raise ValueError(f"incomplete roster or wrong opponent at {ms}")
        back = ms + party["duration_ms"]
        calls = [(t, why) for t, why in releases[party["group"]] if ms <= t <= back]
        if len(calls) > 1:
            raise ValueError(f"multiple recalls of the same raid at {ms}")
        last = bisect_right(cleared, ms)
        following = bisect_right(alerts, ms)
        before = bisect_left(deaths, ms)
        # Keep the full three minutes even when a raid ends after five seconds.
        # Nearby launches may share a loss. These windows must not be added as town totals.
        yield dict(pool=int(launch["pool"]), guns=int(launch["guns"]),
                   cleared_ms=ms - cleared[last - 1] if last else None,
                   previous_alarm_ms=lengths[last - 1] if last else None,
                   alarm_ms=alerts[following] - ms if following < len(alerts) else None,
                   cut=calls[0][1] if calls else None, cut_ms=calls[0][0] - ms if calls else None,
                   prior_land=before - bisect_left(deaths, ms - 180000) if ms >= 180000 else None,
                   next_land=bisect_left(deaths, ms + 180000) - before if ms + 180000 <= end else None,
                   **party)


def read(folder):
    seat, policy = folder.name.split("-", 1)
    seed, seat = int(folder.parent.name), int(seat)
    ticks = (folder / "ticks").read_text().splitlines()
    if seat not in (1, 2) or not ticks or ticks[0].startswith("LOADED "):
        raise ValueError(f"expected a full duel in {folder}")
    end = int(cover.kv(ticks[-1])["ms"])
    lines = game_log.path_lines(folder / "game.log")
    for row in launches(lines, seat, end):
        yield dict(seed=seed, seat=seat, policy=policy, end_ms=end, **row)


def interval(parties, start):
    group = [r for r in parties if r["at_ms"] >= start]
    return dict(parties=len(group), delay_ms=group[0]["at_ms"] - start if group else None,
                first_size=group[0]["sent"] if group else 0,
                cut=sum(r["cut"] == "home" for r in group),
                silent=sum(not r["hits"] and not r["incoming"] for r in group),
                sent=sum(r["sent"] for r in group), hits=sum(r["hits"] for r in group),
                strikers=sum(r["strikers"] for r in group))


def window(trial, start, seconds, prices):
    """Use the original launch time, even if a candidate never orders a raid."""
    import screened_guns as guns

    cfg = guns.wp.arrivals.source(trial)[0]
    control = guns.wp.territory_rows.control_folder(cfg)
    results = guns.measure(trial, seconds, prices, at=start, changed=["dispatch.lua", "strategy.lua"])
    for path, result in zip((control, trial), results, strict=True):
        lines = game_log.path_lines(path / "game.log")
        parties = launches(lines, result["seat"], start + seconds * 1000 - 1)
        added = interval(parties, start)
        if path == control and added["delay_ms"] != 0:
            raise ValueError(f"expected a launch at {start} in the control")
        yield dict(**result, **added)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("games", type=Path, nargs="+", help="full runs under SEED/SEAT-POLICY or local trials")
    parser.add_argument("--at-ms", type=int, help="for trials, time of the control's raid order")
    parser.add_argument("--seconds", type=int, nargs="+", help="trial window lengths")
    args = parser.parse_args()
    if args.at_ms is not None:
        if not args.seconds or min(args.seconds) <= 0:
            parser.error("positive trial window lengths required")
        prices = raid_parties.prices()
        rows = [record for folder in args.games for seconds in args.seconds
                for record in window(folder, args.at_ms, seconds, prices)]
    else:
        if args.seconds:
            parser.error("specify a trial start with --at-ms")
        rows = [record for folder in sorted(args.games) for record in read(folder)]
    if not rows:
        parser.error("no raids with rosters")
    with args.output.open("x", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
