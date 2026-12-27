"""Estimate exit risk on the original timeline, before changing a hiring decision."""
import argparse
import csv
from hashlib import sha256
from itertools import groupby
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import center_exits as exits


def observe(source):
    before = "local function start_production(view, memory, q, count, idle_only)\n"
    done = "    um.waiting[q.class] = math.max(0, (um.waiting[q.class] or 0) - made)\n"
    step = exits.training_step(source)
    current = step.startswith("function P.")
    if current:
        before = before.replace("idle_only)", "idle_only, reason)")
    if "labor.outlook" in source or any(source.count(token) != 1 for token in (before, done, step)):
        raise ValueError("expected unique hooks on an uninstrumented training module")
    code = Path(__file__).with_suffix(".lua").read_text()
    if current:
        code = code.replace("M.hire_for_jobs(", "U.hire_for_jobs(")
    log = "    if count == made then watch_order(view, memory, um, q, units, count) end\n"
    return (source.replace(before, code+"\n"+before).replace(done, done+log)
            .replace(step, step+"    revisit_orders(view, memory, um)\n").encode())


def prepare(arms, label, code):
    target = arms / f"rng{label}Outlook00"
    target.mkdir(exist_ok=True)
    for name, data in (("main.lua", (arms / "rnghome00/main.lua").read_bytes()), ("units.lua", code)):
        path = target / name
        if path.exists() and path.read_bytes() != data:
            raise ValueError(f"different file at {path}")
        path.write_bytes(data)


def readings(lines, seat, end):
    """Columns follow the original queue order, independent of the danger score."""
    tests, receipts = {}, []
    for ms, verb, body in exits.metal_crews.events(lines, seat, end):
        if verb == "next.cmd" and body.startswith("train "):
            cmd = exits.arrivals.game_log.kv(body)
            if cmd["result"] == "ok" and cmd["n"] == "1" and cmd["a"] == "1074":
                receipts.append((ms, int(cmd["first"])))
        if verb != "next.print" or not body.startswith("classic_lua labor.outlook "):
            continue
        data = exits.arrivals.game_log.kv(body)
        key, count, delay = (int(data[k]) for k in ("check", "count", "after"))
        items = [tuple(map(int, item.split(":"))) for item in data["sites"].split("/")]
        ids = [b for b, _ in items]
        if (not 0 < count < len(ids) or ids != sorted(set(ids)) or
                any(flag not in range(5 if delay else 4) for _, flag in items)):
            raise ValueError("expected a partial round of tied, idle centers")
        if delay == 0:
            if key != len(tests)+1 or receipts[-count:] != [(ms, b) for b in ids[:count]]:
                raise ValueError("missing or inconsistent purchase")
            receipts.clear()
            tests[key] = [dict(check=key, order_ms=ms, count=count, rank=i+1, building=b,
                               selected=int(i < count), signal=flag,
                               ms26=None, signal26=None, ms60=None, signal60=None)
                          for i, (b, flag) in enumerate(items)]
            continue
        sites = tests.get(key)
        if not sites or delay not in (26, 60) or [x["building"] for x in sites] != ids:
            raise ValueError("follow-up on different centers")
        for row, (_, flag) in zip(sites, items, strict=True):
            elapsed = ms - row["order_ms"]
            if (row["count"] != count or elapsed < delay*1000 or row[f"ms{delay}"] is not None
                    or (delay == 60 and (row["ms26"] is None or row["ms26"] > elapsed))):
                raise ValueError("invalid revisit")
            row[f"ms{delay}"], row[f"signal{delay}"] = elapsed, flag
    for sites in tests.values():
        yield from sites


def panel(games, roots, label, code):
    seen, keys = {}, set()
    for row in games:
        if row["policy"] != label:
            continue
        seed, seat = int(row["seed"]), int(row["seat"])
        if (seed, seat) in keys or seat not in (1, 2) or int(row["offset"]):
            raise ValueError("expected a unique, unshifted control")
        keys.add((seed, seat))
        root = roots[seat-1]
        # An opening can end before Copper. It must still reproduce in full.
        sim = exits.cf.audit.load(root, seed, label+"Outlook", ("units.lua",), 0,
                                  seen.setdefault(seat, {}), keep_openings=True)
        files = exits.cf.audit.verified_modules(sim.path / "scripts", seat)
        if sim.seat != seat or sim.seconds != 9000 or files["units.lua"] != sha256(code).hexdigest():
            raise ValueError("different training observer")
        exits.verify(root / f"rng{label}00" / str(seed), sim.path, seat, ("outlook",))
        lines = exits.arrivals.game_log.path_lines(sim.path / "game.log")
        for info in readings(lines, seat, int(row["end_ms"])):
            yield dict(seed=seed, seat=seat, policy=label) | info
    if not keys:
        raise ValueError("no controls found")


def switches(records):
    """Try both tie breakers against the same original queue and future observations."""
    for _, order in groupby(records, key=lambda x: (x["seed"], x["seat"], x["check"])):
        group = list(order)
        for trial, mask in (("visible", 2), ("either", 3), ("recent", 1)):
            selected = [x for x in reversed(group) if x["selected"] and x["signal"] & mask]
            open_sites = [x for x in group if not x["selected"] and not (x["signal"] & mask)]
            for old, new in zip(selected, open_sites):
                header = {k: old[k] for k in ("seed", "seat", "policy", "check", "order_ms",
                                               "count", "ms26", "ms60")}
                yield header | dict(trial=trial) | {
                    prefix + name: row[name] for prefix, row in (("from_", old), ("to_", new))
                    for name in ("building", "signal", "signal26", "signal60")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scripts", type=Path)
    parser.add_argument("--control", choices=("home", "oreSingle"), default="home")
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--prepare", type=Path)
    action.add_argument("--score", type=Path)
    parser.add_argument("--games", type=Path)
    parser.add_argument("--banks", nargs=2, type=Path)
    args = parser.parse_args()
    code = observe((args.scripts / (exits.RULES[args.control]+".lua")).read_text())
    if args.prepare:
        prepare(args.prepare, args.control, code)
        return
    if not args.banks or not args.games:
        parser.error("score requires games and both banks")
    with args.games.open() as stream:
        results = list(panel(csv.DictReader(stream), args.banks, args.control, code))
    exits.cf.panel.write(args.score, results)
    choices = list(switches(results))
    exits.cf.panel.write(args.score.with_suffix(".choices.csv"), choices)
    print(len(results), "center observations,", len(choices), "possible switches")


if __name__ == "__main__":
    main()
