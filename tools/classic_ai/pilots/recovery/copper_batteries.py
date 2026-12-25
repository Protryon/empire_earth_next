"""Check every land attack roster and follow its own members in a duel or a playtest."""
import argparse
from collections import defaultdict
import csv
from itertools import zip_longest
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march

cf = march.cf


def teams(lines, seat):
    """Require a type for each ordered ID, in the same order across arbitrary log chunks."""
    sizes, typed, listed = {}, defaultdict(dict), defaultdict(list)
    for ms, body, fields in march.decisions(lines, seat):
        if not body.startswith(("army.march ", "army.roster ")):
            continue
        key = ms, int(fields["id"])
        if body.startswith("army.roster "):
            listed[key].extend(fields["units"].split(","))
            continue
        size, first = int(fields["n"]), int(fields["at"])
        if size <= 0 or sizes.setdefault(key, size) != size or first != len(typed[key])+1:
            raise ValueError("invalid roster chunk")
        for item in fields["ids"].split(","):
            uid, name = item.split(":")
            if not uid.isdecimal() or uid in typed[key] or not re.fullmatch("[a-zA-Z0-9_]+", name):
                raise ValueError("missing or duplicate soldier")
            typed[key][uid] = name
    if listed.keys() != typed.keys():
        raise ValueError("need a matching army.march and army.roster for every departure")
    for key, members in typed.items():
        if list(members) != listed[key] or len(members) != sizes[key]:
            raise ValueError("different members in typed and issued roster")
    return typed


def observe(reference, marked, seat, record="army.march"):
    """All non-observer records must still match, including the other player."""
    marker = f" p{seat} next next.print classic_lua {record} "
    count = 0
    for a, b in zip_longest(reference, (line for line in marked if marker not in line)):
        if a != b:
            raise ValueError(f"log changed at record {count+1}")
        count += 1
    if not count:
        raise ValueError("empty logs")
    return count


def assess(lines, seat, opponents, seconds, end, prices):
    if seconds <= 0 or seat < 1 or not opponents or min(opponents) < 1 or seat in opponents:
        raise ValueError("need a positive horizon and distinct sides")
    for (ms, group), members in teams(lines, seat).items():
        stop = min(end+1, ms+seconds*1000)
        result = march.fight(lines, seat, members, ms, stop, prices, opponents, group=group)
        yield dict(group=group, march_ms=ms, observed_ms=stop-ms, size=len(members),
                   guns=sum(u in march.GUNS for u in members.values()),
                   phalanxes=sum(u == "inf04_phalanx" for u in members.values()), **result,
                   members="/".join(f"{uid}:{u}" for uid, u in members.items()))


def panel(roots, rows, seconds, observer):
    loaded, seen, prices = {1: {}, 2: {}}, set(), march.escort.exchange.prices()
    modules = ("army.lua", "build.lua", "units.lua")
    for row in rows:
        if row["policy"] != "battery":
            continue
        key = seed, seat, offset = tuple(int(row[k]) for k in ("seed", "seat", "offset"))
        if key in seen or seat not in loaded or observer == "battery":
            raise ValueError("duplicate game or invalid seat or treatment")
        seen.add(key)
        runs = [cf.audit.load(roots[seat-1], seed, name, modules, offset, loaded[seat], keep_openings=True)
                for name in ("battery", observer)]
        if any(g.seat != seat or g.seconds != 9000 for g in runs):
            raise ValueError("different seat or duration")
        cf.check_reference(modules[1:], *(cf.audit.verified_modules(g.path/"scripts", seat) for g in runs))
        original, marked = (g.path for g in runs)
        ticks = march.escort.duel.copper.compare(original, marked)
        lines = list(cf.audit.LOG.path_lines(marked/"game.log"))
        events = observe(cf.audit.LOG.path_lines(original/"game.log"), lines, seat)
        stats = list(assess(lines, seat, {3-seat}, seconds, int(row["end_ms"]), prices))
        yield dict(seed=seed, seat=seat, offset=offset, ticks=ticks, events=events, groups=len(stats),
                   with_guns=sum(bool(g["guns"]) for g in stats), guns=sum(g["guns"] for g in stats)), stats
    if not seen:
        raise ValueError("no battery games")


def playtest(path, seat, opponents, seconds):
    lines, end = [], -1
    for raw in cf.audit.LOG.path_lines(path):
        _, header, data = raw.partition("EE-AI ")
        if not header:
            continue
        line = header + data
        event = cf.play.pressure.EVENT.match(line)
        if event:
            ms = int(event[1])
            if ms < end:
                raise ValueError("choose one uninterrupted game log")
            end = ms
            lines.append(line)
    return list(assess(lines, seat, set(opponents), seconds, end, march.escort.exchange.prices()))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--seconds", type=int, default=300)
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument("--banks", type=Path, nargs=2)
    source.add_argument("--playtest", type=Path)
    p.add_argument("--seat", type=int)
    p.add_argument("--opponents", type=int, nargs="+")
    p.add_argument("--comparison", type=Path, help="verified home versus battery comparison")
    p.add_argument("--observer", default="receipt")
    args = p.parse_args()
    if args.playtest:
        if not args.seat or not args.opponents or args.comparison:
            p.error("a playtest requires --seat and --opponents, without --comparison")
        rows = playtest(args.playtest, args.seat, args.opponents, args.seconds)
        if not rows:
            p.error("no typed land departures logged for this player")
        cf.panel.write(args.output, rows)
        print(len(rows), "departures")
    else:
        if not args.comparison or args.seat is not None or args.opponents:
            p.error("bank mode requires --comparison without --seat or --opponents")
        with args.comparison.open(newline="") as file:
            matched = list(panel(args.banks, csv.DictReader(file), args.seconds, args.observer))
        cf.panel.write(args.output, [game for game, _ in matched])
        details = [{k: game[k] for k in ("seed", "seat", "offset")} | r
                   for game, groups in matched for r in groups]
        if details:
            cf.panel.write(args.output.with_suffix(".groups.csv"), details)
        print(len(matched), "verified games,", len(details), "departures")


if __name__ == "__main__":
    main()
