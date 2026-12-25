"""Verify launch count corrections against deaths, commands and full simulation checks."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf


def records(lines, seat):
    """Join the roster chunks belonging to the same departure."""
    marker = f" p{seat} next next.print classic_lua army.roster "
    previous = None
    for line in lines:
        if marker in line:
            head, sep, rest = line.partition(" units=")
            ids, tail = rest.split(" ", 1)
            if not sep or not all(i.isdecimal() for i in ids.split(",")):
                raise ValueError("invalid roster chunk")
            if previous:
                prefix, old, stock = previous
                if prefix != head or stock != tail or len(old.split(",")) % 24:
                    raise ValueError("inconsistent roster chunks")
                ids = old + "," + ids
            previous = head, ids, tail
        else:
            if previous:
                yield "{} units={} {}".format(*previous)
                previous = None
            yield line
    if previous:
        yield "{} units={} {}".format(*previous)


def changes(base, trial, seat):
    """This check is for games with identical orders. Retain every unrelated field."""
    dead, tasks, losses = {}, {}, []
    stats = Counter()
    tag = f" p{seat} next next.print classic_lua army"
    for old, new in zip(records(base, seat), records(trial, seat), strict=True):
        stats["events"] += 1
        if old == new:
            if f" p{seat} cp unit.death " in old:
                dead[cf.play.KV(old)["id"]] = int(old.split()[1])
            continue
        if tag not in old or tag not in new:
            raise ValueError("unrelated log change")
        a, b = map(cf.play.KV, (old, new))
        ms = int(old.split()[1])
        key = (ms, a.get("id"))
        if tag+".task " in old:
            if key in tasks or int(a["units"]) <= int(b["units"]):
                raise ValueError("invalid changed task size")
            tasks[key] = int(a["units"]), int(b["units"])
            fields = ("units",)
        elif tag+".roster " in old:
            before, after = a["units"].split(","), b["units"].split(",")
            if (tasks.pop(key, None) != (len(before), len(after)) or len(set(before)) != len(before)
                    or int(b["lost"])-int(a["lost"]) != len(before)-len(after)):
                raise ValueError("task or casualty count disagrees with roster")
            if [u for u in before if u not in dead] != after:
                raise ValueError("removed a living member or kept a dead one")
            for u in before:
                if u in dead:
                    if dead[u] > ms:
                        raise ValueError("future casualty")
                    losses.append(f"{key[1]}/{u}/{dead[u]}/{ms}")
            stats.update(departures=1, listed=len(before), live=len(after))
            fields = ("lost", "units")
        elif tag+" groups=" in old:
            units = int(a["units"])-int(b["units"])
            allowance = int(b["allowance"])-int(a["allowance"])
            if min(units, allowance) < 0 or not units + allowance:
                raise ValueError("reversed report correction")
            stats.update(reports=1, removed=units, allowance=allowance)
            fields = ("units", "allowance")
        else:
            raise ValueError("unrelated army change")
        for name in fields:
            new = re.sub(rf" {name}=\S+", f" {name}={a[name]}", new, count=1)
        if old != new:
            raise ValueError("unexpected additional log change")
    if tasks:
        raise ValueError("missing changed roster")
    return {k: stats[k] for k in ("events", "departures", "listed", "live", "reports", "removed", "allowance")} | {
        "group_unit_death_departure": " ".join(losses)}


def verify(banks, games, trial):
    seen, keys = {1: {}, 2: {}}, set()
    for g in games:
        key = n, seat, d = tuple(int(g[k]) for k in ("seed", "seat", "offset"))
        if seat not in (1, 2) or d < 0 or key in keys:
            raise ValueError("invalid game coordinate")
        keys.add(key)
        a, b = [cf.audit.load(banks[seat-1], n, arm, modules, d, seen[seat], keep_openings=True)
                for arm, modules in (("home", ()), (trial, ("army.lua",)))]
        if any(r.seat != seat or r.seconds != 9000 for r in (a, b)):
            raise ValueError("wrong seat or duration")
        ticks = cf.escort.duel.copper.compare(a.path, b.path)
        if (a.path/"ticks").read_bytes() != (b.path/"ticks").read_bytes():
            raise ValueError("different tick logs")
        diff = changes(*(cf.audit.LOG.path_lines(r.path/"game.log") for r in (a, b)), seat)
        yield dict(seed=n, seat=seat, offset=d, ticks=ticks, **diff)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("banks", type=Path, nargs=2)
    p.add_argument("coordinates", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--trial", default="allLive")
    args = p.parse_args()
    with args.coordinates.open(newline="") as f:
        rows = list(verify(args.banks, csv.DictReader(f), args.trial))
    if not rows:
        p.error("empty game list")
    cf.panel.write(args.output, rows)
    print(len(rows), "identical simulations,", sum(r["departures"] for r in rows), "corrected departures")


if __name__ == "__main__":
    main()
