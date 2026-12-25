"""Verify and measure the men and weapons available when a formation leaves with vacancies."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_tower_hits as contacts

cf = contacts.siege.cf
OBSERVERS = {"wideStep": "gunFill", "livegun": "traceFill"}


def snapshots(records, group):
    """Require the final class list before early release or the normal deadline."""
    release = started = previous = None
    rows, seen = [], set()
    for r in records:
        if int(r["group"]) != group:
            continue
        ms, elapsed = int(r["ms"]), int(r["elapsed"])
        key = ms, r["unit"]
        if key in seen or r["state"] not in ("wait", "early", "time"):
            raise ValueError("duplicate or invalid observation")
        seen.add(key)
        if started is None:
            started = ms - elapsed
        if ms - elapsed != started or not 0 <= elapsed <= ms:
            raise ValueError("inconsistent formation clock")
        snapshot = ms, r["state"], int(r["pop"]), int(r["max"])
        if previous and (ms < previous[0] or ms == previous[0] and snapshot != previous):
            raise ValueError("conflicting formation observations")
        previous = snapshot
        if r["state"] != "wait":
            release = release or snapshot
        if release and release != snapshot:
            raise ValueError("conflicting release")
        for k in ("have", "open", "free", "requested", "sites", "pop", "max"):
            if int(r[k]) < 0:
                raise ValueError("negative slot count")
        if (not r["unit"] or int(r["tech"]) not in (-1, 0, 1) or int(r["affordable"]) not in (0, 1)
                or not any(int(r[k]) for k in ("have", "open", "free"))):
            raise ValueError("invalid or unobserved class")
        rows.append(r)
    if not release or not any(int(r["ms"]) == release[0] and int(r["open"]) for r in rows):
        raise ValueError("missing release with open slots")
    return rows


def observe(root, seed, seat, offset, group, policy):
    if policy not in OBSERVERS or group <= 0:
        raise ValueError("unknown policy or group")
    files, shared = cf.BASELINES[policy], {}
    pair = ((policy, files), (OBSERVERS[policy], (*files, "army.lua")))
    old, new = (cf.audit.load(root, seed, label, modules, offset, shared, keep_openings=True)
                for label, modules in pair)
    if any(x.seat != seat or x.seconds != 9000 for x in (old, new)):
        raise ValueError("wrong formation observation")
    cf.check_reference(files, *(cf.audit.verified_modules(x.path/"scripts", seat) for x in (old, new)))
    ticks = cf.escort.duel.copper.compare(old.path, new.path)
    count, reports = contacts.trace(*(cf.audit.LOG.path_lines(x.path/"game.log") for x in (old, new)),
                                    seat, "slots")
    for r in snapshots(reports, group):
        yield dict(seed=seed, seat=seat, offset=offset, policy=policy, ticks=ticks, events=count, **r)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", nargs=2, type=Path)
    parser.add_argument("games", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.games.open(newline="") as source:
        cases = list(csv.DictReader(source))
    rows = [r for (n, s, i), case in zip(cf.cases(cases), cases, strict=True)
            for r in observe(args.root[s-1], n, s, i, int(case["group"]), case["policy"])]
    cf.panel.write(args.output, rows)
    print(len(rows), "class observations")
