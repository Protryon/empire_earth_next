"""Observe which center accepted each hire and the exposure of the arriving workers."""
import argparse
import csv
from hashlib import sha256
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import copper_counterfire as cf
import metal_crews

PAIRS = (("home", "clearHire"), ("home", "visibleHire"),
         ("home", "gateHire"), ("oreSlot", "guardHire"),
         ("oreSingle", "clearSingle"), ("oreSingle", "visibleSingle"),
         ("oreSingle", "visibleFree"))
RULES = {key: key for pair in PAIRS for key in pair}
RULES["home"] = "source"
RECEIPT = """        if q.class == C.citizen or q.class == C.female_citizen then
            local u = units[j]
            local offset = (R.class_of(u.type).size or 0) // 2
            local x, y = u.x + offset, u.y + offset
            local risk = #ai.seen{enemy=true, armed=true, near={x,y,8}, limit=1} > 0
            print(string.format("classic_lua labor.center building=%d risk=%d safe=%d recent=%d at=%d,%d queue=%d",
                u.id, risk and 1 or 0, free_clear, R.danger_at(memory, x, y) and 1 or 0, x, y, u.queue))
        end
"""
COUNTER = """    local free_clear = 0
    if q.class == C.citizen or q.class == C.female_citizen then
        for _, b in ipairs(units) do
            local offset = (R.class_of(b.type).size or 0) // 2
            local x, y = b.x + offset, b.y + offset
            if b.queue == 0 and not R.danger_at(memory, x, y)
                and #ai.seen{enemy=true, armed=true, near={x,y,8}, limit=1} == 0 then
                free_clear = free_clear + 1
            end
        end
    end
"""
CENSUS = """    local initial = not um.hires
    um.hires = um.hires or {}
    for _, id in ipairs(ai.units{category="citizen"}) do
        if not um.hires[id] then
            local u = ai.unit(id)
            if u then
                if not initial then
                    local risk = #ai.seen{enemy=true, armed=true, near={u.x,u.y,8}, limit=1} > 0
                    print(string.format("classic_lua labor.arrival worker=%d at=%d,%d risk=%d recent=%d",
                        id, u.x, u.y, risk and 1 or 0, R.danger_at(memory, u.x, u.y) and 1 or 0))
                end
                um.hires[id] = true
            end
        end
    end
"""


def training_step(source):
    if "function P.train_units(" in source:
        return "function P.train_units(view, memory)\n    local um = U.state(memory)\n"
    return "function M.update(view, memory)\n    local um = M.state(memory)\n"


def observe(source):
    if "classic_lua labor.center " in source:
        raise ValueError("already instrumented")
    for hook, code in (("    if idle_only and units[1].queue ~= 0 then return 0 end\n", COUNTER),
                       ("        R.touch(units[j].id)\n", RECEIPT),
                       (training_step(source), CENSUS)):
        if source.count(hook) != 1:
            raise ValueError("need a unique observer hook")
        source = source.replace(hook, hook+code)
    return source.encode()


def probe(arc, label):
    return observe((arc / (RULES[label]+".lua")).read_text())


def prepare(arc, arms, labels):
    main = (arms / "rnghome00/main.lua").read_bytes()
    for label in labels:
        target = arms / f"rng{label}Exit00"
        target.mkdir(exist_ok=True)
        for name, content in (("main.lua", main), ("units.lua", probe(arc, label))):
            path = target / name
            if path.exists() and path.read_bytes() != content:
                raise ValueError("unrelated file in observer path")
            path.write_bytes(content)


def verify(original, replay, seat, tags=("center", "arrival"), *, group="labor"):
    if (original / "ticks").read_bytes() != (replay / "ticks").read_bytes():
        raise ValueError("observer changed ticks")
    marks = tuple(f" p{seat} next next.print classic_lua {group}.{v} ".encode() for v in tags)
    with (original / "game.log").open("rb") as a, (replay / "game.log").open("rb") as b:
        kept = (line for line in b if not any(m in line for m in marks))
        if any(x != y for x, y in zip_longest(a, kept)):
            raise ValueError("observer changed history")


def decisions(lines, seat, start, end):
    cohort, buildings = {}, []
    for t, verb, body in metal_crews.events(lines, seat, end):
        if t < start:
            continue
        if verb == "next.print" and body.startswith("classic_lua labor.center "):
            details = arrivals.game_log.kv(body)
            if t == start:
                buildings.append(details)
        elif verb == "next.print" and body.startswith("classic_lua labor.arrival "):
            details = arrivals.game_log.kv(body)
            uid = int(details["worker"])
            if uid in cohort:
                raise ValueError("duplicate worker arrival")
            cohort[uid] = dict(unit=uid, seen_ms=t-start, position=details["at"], risk=int(details["risk"]),
                               recent=int(details["recent"]), first_ms=None, amount=0, death_ms=None, off_map=None)
        elif verb == "deposit":
            data = arrivals.game_log.kv(body)
            row = cohort.get(int(data["unit"]))
            if row is not None and int(data["amount"]) > 0:
                if row["first_ms"] is None:
                    row["first_ms"] = t-start
                row["amount"] += int(data["amount"])
        elif verb == "next.death" and body.startswith(("unit=citizen ", "unit=female_citizen ")):
            row = cohort.get(int(arrivals.game_log.kv(body)["id"]))
            if row is not None:
                if row["death_ms"] is not None:
                    raise ValueError("duplicate worker death")
                row.update(death_ms=t-start, off_map=int(arrivals.game_log.off_map_citizen(body+" ")))
    return buildings, list(cohort.values())


def outcomes(crew, elapsed):
    """Follow all newly observed citizens, including outstanding orders from earlier steps."""
    early = [r for r in crew if r["seen_ms"] + 60_000 <= elapsed]
    return dict(new_workers=len(crew), new_exposed=sum(r["risk"] for r in crew),
                new_delivered=sum(r["first_ms"] is not None for r in crew),
                new_value=sum(r["amount"] for r in crew),
                new_died_first=sum(r["off_map"] == 0 and r["first_ms"] is None for r in crew),
                new_full_minute=len(early),
                new_died_minute=sum(r["off_map"] == 0 and r["death_ms"] - r["seen_ms"] <= 60_000
                                    for r in early))


def panels(games, roots, arc):
    seen = {}
    totals, hires, workers = [], [], []
    for a, b in zip(games[::2], games[1::2], strict=True):
        if (any(a[k] != b[k] for k in ("seed", "seat", "sample_ms", "offset")) or
                int(a["offset"]) or a["order_ms"] or (a["policy"], b["policy"]) not in PAIRS):
            raise ValueError("expected matched hiring trials")
        if not b["order_ms"]:
            continue
        seed, seat, start, end = (int(b[k]) for k in ("seed", "seat", "order_ms", "sample_ms"))
        if seat not in (1, 2):
            raise ValueError("invalid seat")
        root = roots[seat-1]
        for row in (a, b):
            label = row["policy"]
            run = cf.audit.load(root, seed, label+"Exit", ("units.lua",), 0, seen.setdefault(seat, {}))
            actual = cf.audit.verified_modules(run.path / "scripts", seat)
            if (run.seat != seat or run.seconds != 9000 or
                    actual["units.lua"] != sha256(probe(arc, label)).hexdigest()):
                raise ValueError("mismatched training observer")
            verify(root / f"rng{label}00" / str(seed), run.path, seat)
            game = run.path / "game.log"
            # Include all receipts to account for restores after an epoch jumps the queue.
            stats = arrivals.measure(arrivals.game_log.path_lines(game), seat, end)
            locations, crew = decisions(arrivals.game_log.path_lines(game), seat, start, end)
            tag = dict(seed=seed, seat=seat, policy=label, order_ms=start, sample_ms=end)
            totals.append(tag | stats | outcomes(crew, end-start))
            hires.extend(tag | dict(order=i) | r for i, r in enumerate(locations))
            workers.extend(tag | r for r in crew)
    return totals, hires, workers


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scripts", type=Path)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--prepare", type=Path)
    action.add_argument("--score", type=Path)
    parser.add_argument("--games", type=Path)
    parser.add_argument("--banks", nargs=2, type=Path)
    args = parser.parse_args()
    if args.prepare:
        prepare(args.scripts, args.prepare, RULES)
        return
    if not args.banks or not args.games:
        parser.error("score requires games and both banks")
    with args.games.open() as f:
        tables = panels(list(csv.DictReader(f)), args.banks, args.scripts)
    for rows, suffix in zip(tables, (".csv", ".centers.csv", ".workers.csv"), strict=True):
        cf.panel.write(args.score.with_suffix(suffix), rows)
        print(len(rows), suffix)


if __name__ == "__main__":
    main()
