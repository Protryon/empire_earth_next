"""Trace the army available after local losses and the first emergency purchase."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import force_supply
import game_log
import metal_crews
import militia_decisions
import sim_oracle
import territory_rows
import window_pairs


def supply(sample, choices, *, urgent=False):
    """Observations within the spending limits, before checking the live producer."""
    if sample["size"] >= 8 or sample["threat"] <= sample["strength"]:
        return ()
    stages = ["outmatched"]
    if sample["queued"]:
        return stages
    stages.append("empty")
    if sample["share"] != 1000:
        return stages
    stages.append("saving")
    idle = [u for u in choices if u["free"] and u["requests"] and u["production"] and u["cash"] and not u["budget"]]
    if not idle:
        return stages
    stages.append("blocked")
    stock, rate, goal = (sample[k] for k in ("stock", "rate", "goal"))
    if not any(s + 3*y < g for s, y, g in zip(stock, rate, goal, strict=True)):
        return stages
    extra = False
    for u in idle:
        costs = list(zip(stock, rate, goal, u["cost"], strict=True))
        if not any(c and s-c < g for s, _, g, c in costs):
            continue
        if all(c <= s and (not c or s-c >= g or y >= max(2*c, g-s+c)) for s, y, g, c in costs):
            stages.append("income")
            return stages
        if (urgent and sample["epoch"] >= 3 and sample["size"] < 4
                and all(c <= s and (not c or s-c >= g or y >= 2*c) for s, y, g, c in costs)):
            extra = True
    if extra:
        stages.append("urgent")
    return stages


def observe(watch, supply_watch):
    seed, seat = window_pairs.check(watch, supply_watch, ["army.lua"])
    cfg, _, _, end = arrivals.source(watch)
    baseline = (territory_rows.control_folder(cfg) / "ticks").read_bytes()
    ticks = (watch / "ticks").read_bytes()
    if (not ticks or not baseline.startswith(ticks) or (supply_watch / "ticks").read_bytes() != ticks
            or arrivals.source(supply_watch)[3] != end):
        raise ValueError(f"observer drift or unequal cutoffs on {seed}")
    losses = []
    for _, verb, body in metal_crews.events(game_log.path_lines(watch / "game.log"), seat, end):
        if verb == "next.print" and body.startswith("classic_lua loss.area "):
            losses.append(game_log.kv(body))
    alarms = [d for d in losses if int(d["count"]) == 21]
    stages = Counter()
    for sample, choices in force_supply.options(game_log.path_lines(supply_watch / "game.log"), seat, end):
        stages["samples"] += 1
        stages.update(supply(sample, choices))
    return dict(seed=seed, seat=seat, end_ms=end, losses=len(losses),
                ready=sum(int(d["ready"]) > 0 for d in losses), near=sum(int(d["close"]) > 0 for d in losses),
                alarms=len(alarms), available=sum(int(d["ready"]) > 0 for d in alarms),
                **{k: stages[k] for k in ("samples", "outmatched", "empty", "saving", "blocked", "income")})


def orders(lines, seat, end, *, urgent=False):
    """Pair each extra unit with the preceding training receipt on this step."""
    last = None
    prefix = "classic_lua urgent.train " if urgent else "classic_lua relief.train "
    for t, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.cmd":
            last = (t, game_log.kv(body)) if body.startswith("train ") else None
        elif verb == "next.print" and body.startswith(prefix):
            d = game_log.kv(body)
            if (not last or last[0] != t or last[1]["a"] != d["tech"] or last[1]["result"] != "ok"
                    or last[1]["b"] != "1" or last[1]["n"] != "1"):
                raise ValueError(f"missing training receipt at {t}")
            if ((not urgent and d["draw"] == d["slow"]) or int(d["income"]) < 2 * int(d["cost"])
                    or (urgent and int(d["age"]) < 3) or not 0 <= int(d["army"]) < (4 if urgent else 8)
                    or int(d["cost"]) <= 0):
                raise ValueError(f"ineligible relief order at {t}")
            yield t, d
            last = None


def consequences(lines, seat, ms, end):
    records = list(lines)
    town = militia_decisions.nearby_results(records, seat, ms, end, set())
    sizes = [int(game_log.kv(body)["army"].split("/")[0])
             for t, verb, body in metal_crews.events(records, seat, end) if t >= ms and verb == "next.view"]
    return dict(citizens=town["losses"], deposits=town["deposits"], views=len(sizes),
                empty=sizes.count(0), peak=max(sizes, default=None), army=sizes[-1] if sizes else None)


def follow(old, new, seed, seat, end, changed, *, urgent=False):
    paid = list(orders(game_log.path_lines(new / "game.log"), seat, end, urgent=urgent))
    ms, first = paid[0] if paid else (None, {})
    if (changed is None) != (ms is None) or (ms is not None and not 0 <= changed-ms <= 1000):
        raise ValueError(f"first change disagrees with purchase on {seed} at {ms}, {changed}")
    short = min(ms + 600_000, end) if ms is not None else None
    row = dict(seed=seed, seat=seat, policy=new.parent.name, end_ms=end, changed_ms=changed, first_ms=ms,
               orders=len(paid), units=" ".join(f"{name}:{n}" for name, n in sorted(Counter(
                   d["class"] for _, d in paid).items())), follow_ms=short-ms if ms else None)
    row.update({k: first.get(k) for k in ("class", "tech", "age", "army", "slow", "draw", "cost", "income")})
    for role, folder in (("old", old), ("new", new)):
        metrics = dict.fromkeys(("citizens", "deposits", "views", "empty", "peak", "army"))
        if ms is not None:
            metrics = consequences(game_log.path_lines(folder / "game.log"), seat, ms, short)
        row.update({role+"_"+k: v for k, v in metrics.items()})
    return row


def saved(folder, *, urgent=False):
    cfg, seed, _, end = arrivals.source(folder)
    if urgent:
        for seat in (1, 2):
            window_pairs.granary_pairs.check_modules(
                territory_rows.modules(Path(cfg["source"]), seat), territory_rows.modules(folder, seat),
                ["units.lua"] if seat == cfg["candidate_seat"] else [])
    control = territory_rows.control_folder(cfg)
    a, b = [sim_oracle.tick_lines(d / "ticks") for d in (control, folder)]
    if not b or len(a) < len(b) or int(b[-1][1]["ms"]) < end-1000 or sim_oracle.tick_gap(folder / "ticks", b):
        raise ValueError(f"incomplete game on {seed}")
    first = next((int(y[1]["ms"]) for x, y in zip(a, b) if x != y and int(y[1]["ms"]) <= end), None)
    return follow(control, folder, seed, cfg["candidate_seat"], end, first, urgent=urgent)


def games(scores, before, after, pairs=(), *, urgent=False):
    with scores.open(newline="") as source:
        for r in csv.DictReader(source):
            if r["policy"] == "control":
                continue
            if r["policy"] != after.name:
                raise ValueError("unexpected training rule")
            seed = r["seed"]
            found = [(a / seed, b / seed) for a, b in [(before, after), *pairs]
                     if b.name == after.name and (a / seed).is_dir() and (b / seed).is_dir()]
            if len(found) != 1:
                raise ValueError(f"expected one pair for seed {seed}")
            change = int(r["first_changed_tick_ms"]) if r["first_changed_tick_ms"] else None
            yield follow(*found[0], int(seed), int(r["seat"]), int(r["last_sample_ms"]), change, urgent=urgent)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    group = p.add_mutually_exclusive_group(required=True)
    group.add_argument("--observe", type=Path, nargs=2, action="append", metavar=("WATCH", "SUPPLY"))
    group.add_argument("--saved", type=Path, nargs="+")
    p.add_argument("--urgent", action="store_true", help="trace the extra orders in the lastfour trial")
    group.add_argument("--games", type=Path, nargs=3, metavar=("SCORES", "BEFORE", "AFTER"))
    p.add_argument("--also", nargs=2, action="append", type=Path, metavar=("BEFORE", "AFTER"))
    args = p.parse_args()
    if args.also and not args.games:
        p.error("--also requires --games")
    if args.urgent and args.observe:
        p.error("--urgent requires --saved or --games")
    if args.observe:
        rows = [observe(*pair) for pair in args.observe]
    elif args.saved:
        rows = [saved(d, urgent=args.urgent) for d in args.saved]
    else:
        rows = list(games(*args.games, args.also or [], urgent=args.urgent))
    if not rows or len(rows) != len({(r["seed"], r["seat"]) for r in rows}):
        p.error("missing or repeated comparison")
    window_pairs.write(sys.stdout, rows)
