"""Trace incoming citizens and soldiers together after a Bronze reserve exception."""
import argparse
import csv
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import recruit_followup as follow
import worker_chase as workers
from defender_rolls import SLOT, TRIALS

recruits = follow.recruits
CITIZENS = """    local initial = not um.hires
    um.hires = um.hires or {}
    for _, id in ipairs(ai.units{category="citizen"}) do
        if not um.hires[id] then
            local s = ai.unit(id)
            if s then
                print(string.format("classic_lua recruits.worker unit=%d x=%d y=%d initial=%d",
                    id, s.x, s.y, initial and 1 or 0))
                um.hires[id] = true
            end
        end
    end
"""


def observe(source):
    data = follow.observe(source)
    hook = follow.SEEN.encode()
    return data.replace(hook, hook + CITIZENS.encode(), 1)


def scripts(folder, trial=SLOT):
    if trial not in TRIALS:
        raise ValueError("unknown recruiting trial")
    for label, source in (("home", "source"), (trial, trial)):
        yield label, observe((folder / (source + ".lua")).read_bytes())


def prepare(folder, arms, trial=SLOT):
    main = (arms / "rnghome00/main.lua").read_bytes()
    for label, src in scripts(folder, trial):
        dest = arms / f"rng{label}Hires00"
        dest.mkdir(exist_ok=True)
        for name, data in (("main.lua", main), ("units.lua", src)):
            path = dest / name
            if path.exists() and path.read_bytes() != data:
                raise ValueError(f"unexpected overlay at {path}")
            path.write_bytes(data)


def worker_positions(lines, seat, start, end):
    """A new ID records an arrival. It may have been paid for before the decision."""
    arrived = {}
    for t, verb, body in workers.metal_crews.events(lines, seat, end):
        if t < start or t >= end or verb != "next.print" or not body.startswith("classic_lua recruits.worker "):
            continue
        data = workers.orders.game_log.kv(body)
        if int(data["initial"]):
            continue
        unit = int(data["unit"])
        if unit in arrived:
            raise ValueError("duplicate arrival")
        arrived[unit] = dict(unit=unit, seen_ms=t-start, x=int(data["x"]), y=int(data["y"]),
                             first_order_ms=None, order=None, target=None, first_return_ms=None, deposits=0,
                             amount=0, first_attack_ms=None, dealt=0, death_ms=None, job=None, killer=None,
                             death_x=None, death_y=None)
    return arrived


def follow_workers(arrived, events, start):
    for t, verb, data, ids in events:
        if t < start:
            continue
        delta = t-start
        for uid in arrived.keys() & set(ids):
            row = arrived[uid]
            # A projectile can land after the worker who fired it died.
            if verb == "hit":
                row["dealt"] += int(data["hp"])
                continue
            if row["death_ms"] is not None:
                raise ValueError("event after death")
            if verb == "death":
                if delta < row["seen_ms"]:
                    raise ValueError("death before arrival")
                row.update(death_ms=delta, job=data["doing"], killer=data["killer"],
                           death_x=int(data["x"]), death_y=int(data["y"]))
            elif verb == "deposit":
                if row["first_return_ms"] is None:
                    row["first_return_ms"] = delta
                row["deposits"] += 1
                row["amount"] += int(data["amount"])
            elif verb in workers.orders.COMMANDS:
                # The economy can act before the observer on the same tick.
                if row["first_order_ms"] is None:
                    row.update(first_order_ms=delta, order=verb, target=data["a"])
                if verb == "attack" and row["first_attack_ms"] is None:
                    row["first_attack_ms"] = delta
    return list(arrived.values())


def score(path, seat, start, end):
    names = recruits.m.budget_orders.priority.units()
    window = end - start
    if window <= 0:
        raise ValueError("empty follow-up")

    def lines():
        return recruits.m.economy.log.path_lines(path)

    summary, troops = recruits.roster(lines(), seat, start, names, window)
    frames = follow.snapshots(lines(), seat, start, window)
    troops = [row | follow.support(frames, row) for row in troops]
    civilians = follow_workers(worker_positions(lines(), seat, start, end),
                              workers.commands(lines(), seat, end), start)
    return summary, troops, civilians


def pages(roots, folder, games, trial=SLOT):
    totals, soldiers, citizens, seen = [], [], [], {}
    tagged = list(scripts(folder, trial))
    for a, b in zip(games[::2], games[1::2], strict=True):
        if ((a["policy"], b["policy"]) != ("home", trial) or a["order_ms"] or int(a["offset"]) or
                any(a[k] != b[k] for k in ("seed", "seat", "sample_ms", "offset"))):
            raise ValueError("need unshifted paired games")
        if not b["order_ms"]:
            continue
        seed, seat, start, end = (int(b[k]) for k in ("seed", "seat", "order_ms", "sample_ms"))
        if seat not in (1, 2):
            raise ValueError("invalid seat")
        root = roots[seat-1]
        for label, data in tagged:
            run = recruits.m.cf.audit.load(root, seed, label+"Hires", ("units.lua",), 0, seen.setdefault(seat, {}))
            modules = recruits.m.cf.audit.verified_modules(run.path / "scripts", seat)
            if run.seat != seat or run.seconds != 9000 or modules["units.lua"] != sha256(data).hexdigest():
                raise ValueError("wrong observer")
            recruits.exact(root / f"rng{label}00" / str(seed), run.path, seat, places=True, workers=True)
            tag = dict(seed=seed, seat=seat, policy=label, order_ms=start, end_ms=end)
            summary, troops, crew = score(run.path / "game.log", seat, start, end)
            totals.append(tag | summary | dict(new_workers=len(crew), deliveries=sum(x["amount"] for x in crew),
                                               lost_workers=sum(x["death_ms"] is not None for x in crew)))
            soldiers.extend(tag | row for row in troops)
            citizens.extend(tag | row for row in crew)
    return totals, soldiers, citizens


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scripts", type=Path)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--prepare", type=Path)
    action.add_argument("--score", type=Path)
    parser.add_argument("--games", type=Path)
    parser.add_argument("--banks", nargs=2, type=Path)
    parser.add_argument("--trial", choices=TRIALS, default=SLOT)
    args = parser.parse_args()
    if args.prepare:
        prepare(args.scripts, args.prepare, args.trial)
        return
    if not args.banks or not args.games:
        parser.error("score requires both banks and paired games")
    with args.games.open() as f:
        tables = pages(args.banks, args.scripts, list(csv.DictReader(f)), args.trial)
    for rows, suffix in zip(tables, (".csv", ".soldiers.csv", ".workers.csv"), strict=True):
        recruits.m.cf.panel.write(args.score.with_suffix(suffix), rows)
        print(len(rows), suffix)


if __name__ == "__main__":
    main()
