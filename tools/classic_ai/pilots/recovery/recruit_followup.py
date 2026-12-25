"""Trace the first recruits after an order change using passive copies of both opening scripts."""
import argparse
from bisect import bisect_right
import csv
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_rolls as changes
import defense_recruits as recruits

PAID = """        if R.class_of(q.class).category == "soldier" then
            local b = units[j]
            print(string.format("classic_lua recruits.paid class=%s producer=%d x=%d y=%d", q.class, b.id, b.x, b.y))
        end
"""
SEEN = """    local opening = not um.observed
    um.observed = um.observed or {}
    local places = {}
    for _, id in ipairs(ai.units{category="soldier"}) do
        local s = ai.unit(id)
        if s then
            if not um.observed[id] then
                print(string.format("classic_lua recruits.seen class=%s unit=%d x=%d y=%d initial=%d",
                    s.type, id, s.x, s.y, opening and 1 or 0))
                um.observed[id] = true
            end
            if not s.inside then
                places[#places+1] = string.format("%d:%d:%d", id, s.x, s.y)
            end
        end
    end
    print("classic_lua recruits.places units=" .. (#places == 0 and "-" or table.concat(places,"/")))
"""
HOOKS = (("        R.touch(units[j].id)\n", PAID),
         ("function M.update(view, memory)\n    local um = M.state(memory)\n", SEEN))


def observe(source):
    if b"classic_lua recruits." in source:
        raise ValueError("already watching recruits")
    for needle, block in HOOKS:
        if source.count(needle.encode()) != 1:
            raise ValueError("ambiguous observation point")
        source = source.replace(needle.encode(), (needle+block).encode())
    return source


def snapshots(lines, seat, start, window):
    """Use the last decision before combat. A missing soldier may have just left training."""
    frames = {}
    for line in lines:
        if " recruits.places " not in line:
            continue
        event = recruits.m.economy.orders.EVENT.match(line)
        if not event or int(event[2]) != seat or event[4] != "next.print":
            raise ValueError("unexpected soldier positions")
        t = int(event[1]) - start
        if t >= window:
            break
        if t < -12000:
            continue
        if t in frames:
            raise ValueError("duplicate soldier positions")
        row = frames[t] = {}
        data = recruits.m.economy.log.kv(event[5])["units"]
        if data != "-":
            for position in data.split("/"):
                unit, x, y = map(int, position.split(":"))
                if unit in row:
                    raise ValueError("repeated soldier in one frame")
                row[unit] = x, y
    if not frames:
        raise ValueError("missing soldier positions")
    return frames


def support(frames, row):
    """Measure nearby friendly soldiers at the last AI update before the first hit."""
    times = sorted(frames)
    hit = min((row[k] for k in ("first_received_ms", "first_dealt_ms") if row[k] is not None), default=None)
    info = dict(contact_ms=hit, lag_ms=None, prior_x=None, prior_y=None, allies4=None, allies6=None, allies9=None)
    if hit is None:
        return info
    j = bisect_right(times, hit)-1
    if j < 0 or hit-times[j] > 12000:
        return info
    troops = frames[times[j]]
    unit = row["unit"]
    if unit not in troops:
        return info
    x, y = troops[unit]
    d2 = [(x-u)**2+(y-v)**2 for i,(u,v) in troops.items() if i != unit]
    info.update(lag_ms=hit-times[j], prior_x=x, prior_y=y)
    for r in (4, 6, 9):
        info[f"allies{r}"] = sum(d <= r*r for d in d2)
    return info


def panel(root, case, folder, windows):
    seed, seat, start, a, b = case
    if start+max(windows) > int(b["sample_ms"]):
        raise ValueError("incomplete follow-up")
    names = recruits.m.budget_orders.priority.units()
    checked, totals, detail = {}, [], []
    for trial in (a, b):
        policy = trial["policy"]
        original, files, hashes = changes.template(root, seed, seat, policy)
        data = {k:changes.source(original, seat, k) for k in sorted(files | {"units.lua"})}
        data["units.lua"] = observe(data["units.lua"])
        hashes["units.lua"] = sha256(data["units.lua"]).hexdigest()
        arm = policy+"Team"
        if folder:
            changes.write_arm(folder, arm, data)
            continue
        run = changes.cf.audit.load(root, seed, arm, tuple(k for k in data if k != "main.lua"), 0, checked,
                                    keep_openings=True, from_start=True)
        if run.seat != seat or changes.cf.audit.verified_modules(run.path/"scripts", seat) != hashes:
            raise ValueError("wrong soldier observer")
        recruits.exact(original, run.path, seat, places=True)
        frames = snapshots(recruits.m.economy.log.path_lines(run.path/"game.log"), seat, start, max(windows))
        for window in windows:
            tag = dict(seed=seed, seat=seat, trial=b["policy"], policy=policy, order_ms=start, minutes=window//60000)
            summary, rows = recruits.roster(recruits.m.economy.log.path_lines(run.path/"game.log"),
                                           seat, start, names, window)
            soldiers = [row | support(frames, row) for row in rows]
            counts = [row["allies6"] for row in soldiers if row["allies6"] is not None]
            totals.append(tag | summary | dict(located=len(counts), alone=counts.count(0),
                                               supported=sum(c >= 3 for c in counts)))
            detail.extend(tag | row for row in soldiers)
    return totals, detail


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path)
    parser.add_argument("roots", type=Path, nargs=2)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--score", type=Path)
    parser.add_argument("--only", type=int, nargs=2, metavar=("SEED", "SEAT"), action="append", default=[])
    args = parser.parse_args()
    totals, units = [], []
    with args.games.open() as f:
        cases = list(changes.cases(list(csv.DictReader(f)), set(map(tuple, args.only))))
    if not cases:
        parser.error("no changed orders")
    for case in cases:
        summary, rows = panel(args.roots[case[1]-1], case, args.prepare, (300_000, 900_000))
        totals.extend(summary)
        units.extend(rows)
    if args.score:
        changes.cf.panel.write(args.score, totals)
        changes.cf.panel.write(args.score.with_suffix(".units.csv"), units)
    print(len(cases), "decisions,", len(units), "soldier observations")


if __name__ == "__main__":
    main()
