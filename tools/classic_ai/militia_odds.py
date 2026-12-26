"""List Classic militia decisions with local odds and the next minute of worker losses."""
import argparse
from bisect import bisect_right
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

AI = re.compile(r"EE-AI (\d+) p(\d+) ")
ORDER = re.compile(r"\S+ next\.print classic_lua militia( fight|\.hold) ([^|\n]+)")
ADDED = re.compile(r" assessed=\d+ remote=[01](?= \|)")
SITE = re.compile(r" at=-?\d+,-?\d+$")
FIELDS = ("ms", "time", "seat", "decision", "at", "remote", "visible", "assessed", "odds",
          "soldiers_selected", "citizens_selected", "soldiers_nearby", "workers_nearby",
          "follow_ms", "overlaps_previous", "worker_deaths", "died_fighting")


def previous(line, seat):
    """Undo ONLY the extra fields on the selected player's two existing messages."""
    tag = AI.search(line)
    if not tag or int(tag[2]) != seat or not (order := ORDER.match(line, tag.end())):
        return line
    suffix = ADDED.search(line, order.start(2))
    if not suffix:
        raise ValueError("incomplete defense log")
    start = suffix.start()
    if order[1] == " fight":
        site = SITE.search(line[:start])
        if not site:
            raise ValueError("missing attack site")
        start = site.start()
    return line[:start] + line[suffix.end():]


def verified(before, after, seat):
    """Compare CPU benchmark runs recorded with the same simulator and options."""
    if not (before/"ticks").stat().st_size or (before/"ticks").read_bytes() != (after/"ticks").read_bytes():
        raise ValueError("simulation tick mismatch")
    old, new = [(p/"game.log").read_bytes().splitlines(keepends=True) for p in (before, after)]
    lines = [line.decode() for line in new]
    if not old or old != [previous(line, seat).encode() for line in lines]:
        raise ValueError("different game events")
    return lines


def decisions(lines, seat=None):
    """The follow-up counts all enemy-caused worker deaths for this seat. Windows may overlap."""
    end, pending, deaths = 0, [], {}
    for line in lines:
        tag = AI.search(line)
        if not tag:
            continue
        ms, player = map(int, tag.groups())
        end = max(ms, end)
        if seat is not None and seat != player:
            continue
        if hit := game_log.CITIZEN_DEATH.match(line, tag.start()):
            killer = int(hit[3])
            if killer > 0 and killer != player and not game_log.off_map_citizen(line):
                deaths.setdefault(player, []).append((ms, game_log.kv(line).get("now") == "fight"))
        elif order := ORDER.match(line, tag.end()):
            d = game_log.kv(order[2])
            fight = order[1] == " fight"
            pending.append(dict(ms=ms, time=game_log.clock(ms), seat=player, decision="fight" if fight else "hold",
                                at=d.get("at", ""), remote=d.get("remote", ""), visible=int(d["raiders"]),
                                assessed=int(d["assessed"]) if "assessed" in d else "", odds=d.get("odds", ""),
                                soldiers_selected=int(d["soldiers"]) if fight else "",
                                citizens_selected=int(d["citizens"]) if fight else "",
                                soldiers_nearby="" if fight else int(d["soldiers"]),
                                workers_nearby="" if fight else int(d["workers"])))
    for events in deaths.values():
        events.sort()
    last = {}
    for row in pending:
        events = deaths.get(row["seat"], [])
        player = row["seat"]
        ms = row["ms"]
        until = min(ms + 60_000, end)
        overlap = int(ms < last.get(player, 0))
        last[player] = until
        window = events[bisect_right(events, (ms, True)):bisect_right(events, (until, True))]
        yield dict(row, follow_ms=until-ms, overlaps_previous=overlap,
                   worker_deaths=len(window), died_fighting=sum(v for _, v in window))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--seat", type=int)
    args = parser.parse_args()
    writer = csv.DictWriter(sys.stdout, FIELDS, lineterminator="\n")
    writer.writeheader()
    with args.log.open(errors="replace") as f:
        writer.writerows(decisions(f, args.seat))


if __name__ == "__main__":
    main()
