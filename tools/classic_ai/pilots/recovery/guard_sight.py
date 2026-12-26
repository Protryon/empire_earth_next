"""Match the opponent seen when a column was ordered to the first soldiers it encountered."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_escorts as screen

PLANNING = ("held", "want", "now", "half", "two", "five")
MARK = "fort.intel"


def sightings(lines, seat):
    """Chunks carry at most five distinct classes. A zero count is an observation."""
    chunks, sizes, times, ages, contacts = defaultdict(dict), {}, {}, {}, {}
    parts = set()
    for ms, _, d in screen.march.decisions(lines, seat, prefixes=(MARK+" ",)):
        source = d["src"]
        if int(d["player"]) != 3-seat or source not in (*PLANNING, "contact"):
            raise ValueError("invalid scouting event")
        key = (ms, source)
        if source == "contact":
            group = int(d["id"])
            if contacts.setdefault(group, ms) != ms:
                raise ValueError("repeated contact")
            key = (group, source)
        n = int(d["n"])
        if sizes.setdefault(key, n) != n or times.setdefault(key, ms) != ms or n < 0:
            raise ValueError("inconsistent observation")
        if source in PLANNING and ages.setdefault(ms, int(d["era"])) != int(d["era"]):
            raise ValueError("changed era while scouting")
        group = chunks[key]
        part = int(d["part"])
        if (key, part) in parts or part != len(group)+1:
            raise ValueError("missing or repeated class chunk")
        parts.add((key, part))
        if d["types"] == "-":
            if n:
                raise ValueError("missing class list")
            continue
        entries = d["types"].split(",")
        if len(entries) > 5:
            raise ValueError("long class chunk")
        for item in entries:
            unit, count = item.split(":")
            if unit in group or int(count) < 1 or not unit:
                raise ValueError("duplicate or invalid class")
            group[unit] = int(count)
    if any(sum(values.values()) != sizes[key] for key, values in chunks.items()):
        raise ValueError("incomplete observation")
    if any((ms, source) not in chunks for ms in ages for source in PLANNING):
        raise ValueError("incomplete order")
    return chunks, ages, contacts


def pack(values):
    return " ".join(f"{u}:{n}" for u, n in sorted(values.items()))


def attacks(lines, seat):
    records, eras, contacts = sightings(lines, seat)
    for row, members in screen.deployments(lines, seat):
        when, group = row["requested_ms"], row["group"]
        if when not in eras:
            continue
        contact = contacts.get(group)
        if contact is not None and contact < row["march_ms"]:
            raise ValueError("contact before departure")
        known = {src: pack(records[when, src]) for src in PLANNING}
        yield dict(seat=seat, era=eras[when], **row, **known, contact_ms=contact,
                   contact=pack(records.get((group, "contact"), {})), party=" ".join(members.values()))


def games(roots, seeds, seconds=12000):
    if not seeds or len(set(seeds)) != len(seeds):
        raise ValueError("expected distinct seeds")
    seen = {1: {}, 2: {}}
    for seed in seeds:
        seat = 1 + seed % 2
        control, probe = [screen.audit.load(roots[seat-1], seed, name, modules, 0, seen[seat],
                                           keep_openings=True)
                          for name, modules in (("home", ()), ("guardContact", ("army.lua",)))]
        if control.seat != seat or probe.seat != seat or control.seconds != seconds or probe.seconds != seconds:
            raise ValueError("unexpected seat or duration")
        screen.audit.check_replay(probe, control.path, observation=MARK)
        log = [s for s in screen.audit.LOG.path_lines(probe.path/"game.log")
               if "classic_lua army." in s or "classic_lua "+MARK+" " in s]
        for row in attacks(log, seat):
            yield dict(seed=seed, **row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs=2)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--seconds", type=int, default=12000)
    args = parser.parse_args()
    result = list(games(args.root, args.seeds, args.seconds))
    if not result:
        parser.error("no scouted orders")
    writer = csv.DictWriter(sys.stdout, list(result[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(result)


if __name__ == "__main__":
    main()
