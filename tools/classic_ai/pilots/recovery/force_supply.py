"""Measure idle training choices against current requests and available resources."""
from collections import Counter
import argparse
import csv
from fractions import Fraction
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import priority
import territory_rows
import window_pairs
import worker_orders


def amounts(s):
    values = tuple(map(int, s.split("/")))
    if len(values) != 5 or min(values) < 0:
        raise ValueError("expected five nonnegative amounts")
    return values


def choice(s):
    name, waiting, built, idle, possible, cash, budget, price = s.split(":")
    counts = tuple(map(int, (waiting, built, idle, possible, cash, budget)))
    waiting, built, idle, possible, cash, budget = counts
    if not name or min(counts) < 0 or idle > built or max(possible, cash, budget) > 1:
        raise ValueError("invalid unit options")
    return dict(name=name, requests=waiting, free=idle, exists=built, production=possible, cash=cash,
                budget=budget, cost=amounts(price))


def options(lines, seat, end):
    sample = None
    slots = []
    for line in lines:
        if " forces." not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end or event[4] != "next.print":
            continue
        ms = int(event[1])
        body = event[5].partition(" | ")[0]
        d = game_log.kv(body)
        if body.startswith("classic_lua forces.supply "):
            if sample or slots:
                raise ValueError("missing unit options")
            sample = dict(ms=ms, **{k: int(d[k]) for k in ("epoch", "size", "queued", "threat", "strength",
                                                          "share", "options")})
            sample.update({k: amounts(d[k]) for k in ("goal", "stock", "rate")})
        elif body.startswith("classic_lua forces.options "):
            if not sample or ms != sample["ms"] or int(d["start"]) != len(slots) + 1:
                raise ValueError(f"unmatched options at {ms}")
            slots.extend(choice(s) for s in d["choices"].split(","))
        else:
            continue
        if len(slots) > sample["options"] or len({u["name"] for u in slots}) != len(slots):
            raise ValueError(f"inconsistent options at {ms}")
        if len(slots) == sample["options"]:
            yield sample, slots
            sample, slots = None, []
    if sample or slots:
        raise ValueError("incomplete options at end of trace")


def observations(folder, reference=None):
    cfg, seed, start, end = arrivals.source(folder)
    seat = cfg["candidate_seat"]
    observed = (folder / "ticks").read_bytes()
    if reference is None:
        if folder.parent.name not in ("forcewatch", "campwatch", "bladealtwatch", "seensparewatch"):
            raise ValueError(f"expected an observer of the control on {seed}")
        reference = territory_rows.control_folder(cfg)
    else:
        window_pairs.check(reference, folder, ["army.lua"])
    if not observed or not (reference / "ticks").read_bytes().startswith(observed):
        raise ValueError(f"unexpected observer drift on {seed}")
    samples = options(game_log.path_lines(folder / "game.log"), seat, end)
    return dict(seed=seed, seat=seat, start_ms=start, end_ms=end, **summary(samples))


def replacement_choice(options, rates):
    """Compare total price with the longest wait to replace one resource at current income."""
    def price(u):
        return sum(u["cost"]), u["name"]

    def time(u):
        waits = [Fraction(c, rate) if rate else float("inf")
                 for c, rate in zip(u["cost"], rates, strict=True) if c > 0]
        return max(waits, default=0), price(u)

    cheapest = min(options, key=price)
    quickest = min(options, key=time)
    return cheapest["name"], quickest["name"]


def summary(samples):
    tally, first, classes = Counter(), None, Counter()
    last = -1
    for r, units in samples:
        if (r["ms"] <= last or not 0 <= r["size"] <= 24 or r["queued"] < 0
                or not 0 <= r["share"] <= 1000 or r["epoch"] < 2):
            raise ValueError("unexpected production sample")
        last = r["ms"]
        tally["checks"] += 1
        if r["queued"]:
            continue
        tally["no_training"] += 1
        threatened = r["threat"] > r["strength"]
        tally["threatened"] += threatened
        ready = [u for u in units if u["free"] and u["production"] and u["cash"]]
        allowed = [u for u in ready if u["budget"]]
        requested = [u for u in units if u["requests"]]
        tally["requested_in_stock"] += any(u["requests"] for u in ready)
        if any(u["requests"] for u in allowed):
            tally["requested_in_budget"] += 1
            continue
        if not allowed or not requested:
            continue
        tally["alternative"] += 1
        tally["all_gold"] += all(u["cost"][3] > 0 for u in requested)
        if r["size"] >= 12 or not threatened:
            continue
        tally["weak"] += 1
        cheapest, quickest = replacement_choice(allowed, r["rate"])
        tally["multiple"] += len(allowed) > 1
        tally["different"] += cheapest != quickest
        classes.update(u["name"] for u in allowed)
        if first is None:
            first = dict(first_ms=r["ms"], size=r["size"], requests=sum(u["requests"] for u in requested),
                         stock="/".join(map(str, r["stock"])), goal="/".join(map(str, r["goal"])),
                         choices="/".join(u["name"] for u in allowed))
    order = ("checks", "no_training", "threatened", "requested_in_stock", "requested_in_budget",
             "alternative", "all_gold", "weak", "multiple", "different")
    if not tally["checks"]:
        raise ValueError("no supply observations")
    empty = dict.fromkeys(("first_ms", "size", "requests", "stock", "goal", "choices"))
    return dict(**{k: tally[k] for k in order}, **(first or empty),
                available="/".join(f"{name}={count}" for name, count in sorted(classes.items())))


def requests(lines, seat, end, names, allow_idle=False):
    """Count decisions followed within two seconds by a matching accepted purchase."""
    named = Counter()
    ms0 = first_paid = None
    total = paid = empty = views = 0
    pending = None
    for line in lines:
        if not any(w in line for w in (" forces.order ", " next.cmd train ", " next.view ")):
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end:
            continue
        ms, verb, msg = int(event[1]), event[4], event[5]
        d = game_log.kv(msg)
        if verb == "next.view":
            views += 1
            empty += int(d["epoch"]) >= 2 and d["army"].startswith("0/") and int(d["threat"]) > 0
        elif verb == "next.print" and msg.startswith("classic_lua forces.order "):
            size, threat = int(d["army"]), int(d["threat"])
            if ((pending and ms <= pending[0]) or size < 0 or int(d["waiting"]) <= 0
                    or threat < 0 or (not threat and not (allow_idle and size < 6)) or int(d["price"]) <= 0):
                raise ValueError(f"unexpected alternative at {ms}")
            total += 1
            if ms0 is None:
                ms0 = ms
            named[d["class"]] += 1
            pending = ms, d["class"]
        elif (verb == "next.cmd" and pending and msg.startswith("train ") and d["result"] == "ok"
              and 0 < ms - pending[0] <= 2000 and names.get(d["a"]) == pending[1]):
            if first_paid is None:
                first_paid = ms
            paid += 1
            pending = None
    if not views:
        raise ValueError("missing army observations")
    return dict(views=views, exposed=empty, decisions=total, followed=paid, first_ms=ms0, first_paid=first_paid,
                classes="/".join(f"{n}={k}" for n, k in sorted(named.items())))


def pair(watch, trial, names):
    seed, seat = window_pairs.check(watch, trial, ["army.lua"])
    _, _, _, end = arrivals.source(trial)
    _, _, _, observed = arrivals.source(watch)
    end = min(end, observed)
    for f in (watch, trial):
        scores = requests(game_log.path_lines(f / "game.log"), seat, end, names,
                          allow_idle=f.parent.name in ("sparesix", "bladesix"))
        if f == watch and scores["decisions"]:
            raise ValueError("unexpected observer orders")
        yield dict(seed=seed, seat=seat, trial=trial.parent.name, policy=f.parent.name, end_ms=end, **scores)


def full_games(positions, control, candidate, names):
    """Use the matched cutoff and first changed tick from granary_pairs."""
    with positions.open(newline="") as source:
        rows = list(csv.DictReader(source))
    for row in rows:
        if row["policy"] == "control":
            continue
        seed, seat, end = (int(row[k]) for k in ("seed", "seat", "last_sample_ms"))
        old, = (r for r in rows if r["seed"] == row["seed"] and r["policy"] == "control")
        if (any(row[k] != old[k] for k in ("seat", "last_sample_ms", "first_changed_tick_ms"))
                or row["policy"] != candidate.name):
            raise ValueError(f"mismatched orders for seed {seed}")
        first = int(row["first_changed_tick_ms"] or 0)
        for folder in (control, candidate):
            data = requests(game_log.path_lines(folder / str(seed) / "game.log"), seat, end, names)
            if folder == control and data["decisions"]:
                raise ValueError(f"unexpected control orders on {seed}")
            if folder == candidate and first and (not data["decisions"] or data["first_ms"] > first):
                raise ValueError(f"early change on {seed}")
            yield dict(seed=seed, seat=seat, policy=folder.name, end_ms=end, first_change=first or None, **data)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    modes = p.add_mutually_exclusive_group(required=True)
    modes.add_argument("--group", nargs="+", type=Path, action="append",
                       help="forcewatch and any trials from the same checkpoint")
    modes.add_argument("--games", nargs=3, type=Path, metavar=("POSITIONS", "BEFORE", "AFTER"),
                       help="audit the orders in complete games")
    p.add_argument("--orders", type=Path, help="write order evidence for the trials")
    p.add_argument("--against", type=Path, help="check a single observer against an uninstrumented policy trial")
    args = p.parse_args()
    if args.games:
        if args.against or args.orders:
            p.error("--against and --orders apply only to --group")
        window_pairs.write(sys.stdout, list(full_games(*args.games, priority.units())))
        sys.exit(0)
    if args.against and len(args.group) != 1:
        p.error("use --against with one group")
    rows = [observations(group[0], args.against) for group in args.group]
    if len({(r["seed"], r["seat"]) for r in rows}) != len(rows):
        p.error("duplicate observation")
    if args.orders:
        names = priority.units()
        evidence = [r for watch, *trials in args.group for trial in trials for r in pair(watch, trial, names)]
        if not evidence:
            p.error("no trials to audit")
        with args.orders.open("w", newline="") as out:
            window_pairs.write(out, evidence)
    window_pairs.write(sys.stdout, rows)
