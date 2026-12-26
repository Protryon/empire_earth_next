"""Trace wood paid, food delivered and losses after Classic requests an extra granary."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_rolls as rolls
import economy_windows as windows
import counter_pressure

log, supply = windows.game_log, windows.supply


def requests(lines, seat):
    prefix = f" p{seat} next next.print classic_lua granary.more "
    for line in lines:
        if prefix in line and line.startswith("EE-AI "):
            yield int(line.split()[1]), int(log.kv(line)["spare"])


def proposal(pair, seat):
    """Date the first additional request, which can precede payment by several minutes."""
    for old, new in zip_longest(*(requests(lines, seat) for lines in pair)):
        if old == new:
            continue
        if not new or (old and old[0] <= new[0]) or new[1] < 10:
            raise ValueError("expected a new granary request from spare workers")
        return new
    return None


def sites(lines, seat, start, end):
    """Charge an accepted order immediately and credit only food unloaded at its own ID."""
    if seat not in (1, 2) or start >= end:
        raise ValueError("invalid player or observation window")
    before = None
    paid = {}
    starts = 0
    for line in lines:
        if " next." not in line or not (event := windows.worker_orders.EVENT.match(line)):
            continue
        ms, who, verb, body = int(event[1]), int(event[2]), event[4], event[5]
        if who != seat or not start <= ms < end:
            continue
        if verb == "next.print" and body.startswith("classic_lua granary.site "):
            data = log.kv(body)
            before = ms, int(data["x"]), int(data["y"]), int(data["w"])
        elif verb == "next.print" and body.startswith("classic_lua build.start b_granary "):
            starts += 1
        elif verb == "next.cmd" and body.startswith("build "):
            data = log.kv(body)
            if data.get("a") == "52" and data["result"] == "ok":
                if not before or before[0] != ms or data["n"] != "1":
                    raise ValueError("no matching granary site")
                _, x, y, wood = before
                store = int(data["b"])
                spent = wood - int(data["w"])
                if store in paid or store <= 0 or spent <= 0:
                    raise ValueError("invalid granary payment")
                paid[store] = dict(ms=ms, store=store, x=x, y=y, wood=spent)
            before = None
    if starts != len(paid):
        raise ValueError("granary starts and payments differ")
    stores = {row["store"]: row for row in supply.stores(lines, seat, start=start, stop=end-1)}
    if not stores.keys() <= paid.keys():
        raise ValueError("granary planted without payment")
    for store, order in paid.items():
        actual = stores.get(store, {})
        if actual and any(order[k] != actual[k] for k in ("ms", "x", "y")):
            raise ValueError("granary site changed")
        yield order | {k: actual.get(k) for k in ("planted", "first_ms", "carriers", "food")}


def summary(lines, seat, start, end):
    buildings = list(sites(lines, seat, start, end))
    receipts = windows.deliveries(lines, seat, start, end)
    if receipts["delivered"] is None:
        raise ValueError("benchmark needs deposit tracing")
    mature = [b for b in buildings if b["ms"] + 300000 <= end]
    early = sum(b["first_ms"] is not None and b["first_ms"] < b["ms"] + 300000 for b in mature)
    # The first deposit may go to a later site. Keep the time of the
    # first investment separate from when any of the new stores paid off.
    first = min((b["first_ms"] for b in buildings if b["first_ms"] is not None), default=None)
    return dict(first_paid_ms=buildings[0]["ms"] if buildings else None, first_deposit_ms=first,
                orders=len(buildings), spent=sum(b["wood"] for b in buildings),
                planted=sum(b["planted"] or 0 for b in buildings),
                used=sum(bool(b["food"]) for b in buildings),
                new_food=sum(b["food"] or 0 for b in buildings), mature=len(mature),
                used_5m=early, **receipts)


def military_budget(lines, seat, start, end):
    """Include full spending intervals through the last report before the cutoff."""
    totals = Counter()
    clock = []
    for line in lines:
        if " cp spend " not in line or not (e := windows.worker_orders.EVENT.match(line)):
            continue
        if int(e[2]) != seat or int(e[1]) >= end:
            continue
        t = int(e[1])
        if t < start:
            clock = [t]
            continue
        if not clock or not 0 < t - clock[-1] <= 32000:
            raise ValueError("missing spending sample")
        clock.append(t)
        fields = log.kv(e[5].partition(" |")[0])
        for category in ("soldiers", "citizens", "epochs", "buildings", "techs"):
            cost = log.five(fields[category])
            if len(cost) != 5:
                raise ValueError("missing cost fields")
            totals["spent_" + category] += sum(cost)
            if category == "soldiers":
                totals["army_wood"] += cost[1]
                totals["army_food"] += cost[0]
    if len(clock) < 2 or end - clock[-1] > 32000:
        raise ValueError("incomplete spending window")
    return dict(from_ms=clock[0], through_ms=clock[-1], **totals)


def deaths(lines, seat, start, through, expected):
    """Explain combat deaths through the same closing sample as the full-game comparison."""
    prefix = f" p{seat} next next.death unit=citizen "
    tally = Counter()
    victims = set()
    for line in lines:
        if not line.startswith("EE-AI ") or prefix not in line or f" killer={3-seat}:" not in line:
            continue
        at = int(line.split()[1])
        if at > through or log.off_map_citizen(line):
            continue
        d = log.kv(line)
        unit = int(d["id"])
        if unit in victims:
            raise ValueError("duplicate citizen death")
        victims.add(unit)
        if at < start:
            tally["prior"] += 1
            continue
        # 'doing' is the job at the first hit of the latest attack.
        # Soldier counts describe the ten tiles around the final hit.
        role = d["doing"]
        tally[role if role in ("farm", "wood", "build", "gold", "iron") else "other"] += 1
        tally["unguarded"] += d["own"] == "0"
        tally["raiders10"] += int(d["foes"].split("/")[0]) >= 10
        tally["late"] += at >= start + 1800000
    if len(victims) != expected:
        raise ValueError("incomplete combat death breakdown")
    return {"dead_" + key: tally[key] for key in
            ("prior", "farm", "build", "wood", "iron", "gold", "other", "unguarded", "raiders10", "late")}


def facts(lines, seat, start, stop):
    """Read losses exactly. Off-map workers and unfinished buildings stay out of the totals."""
    losses = counter_pressure.engagement(lines, seat, start, stop, counter_pressure.march.escort.exchange.prices())
    sample = None
    at = 0
    label = f" p{seat} sample "
    for line in lines:
        if label not in line or not line.startswith("EE-GAME "):
            continue
        time = int(line.split()[1])
        if time >= stop:
            break
        sample = log.kv(line)
        at = time
    if not sample or stop - at > 31000:
        raise ValueError("missing closing sample")
    return dict(sample_at=at, army=int(sample["army"]), workers=int(sample["citizens"])-int(sample["boats"]),
                strength=int(sample["strength"]), age=int(sample["epoch"]),
                **{k: losses[k] for k in ("military", "enemy_military", "exchange", "sites", "towers")},
                dead=losses["citizens"])


def windows_for_pair(records, seed, seat, start, spare, cutoff, order, policies, count, draws):
    # The first request can move a tower, delay a soldier or fail to find a site.
    # Every outcome is retained, including no payment at all.
    if tuple(policies) == ("safePlots", "spacedPlots"):
        # The longer wait can leave this request untouched and block a later one.
        # Retain the full panel, including identical games.
        one, three = (list(requests(lines, seat)) for lines in records)
        valid = ((start, spare) in one
                 and [r for r in one if r[0] < start] == [r for r in three if r[0] < start])
    else:
        valid = proposal(records, seat) == (start, spare)
    if not valid or (order and order < start):
        raise ValueError("the original demand decision was not repeated")
    for seconds in (300, 900, 1800):
        stop = start + 1000 * seconds
        if stop > cutoff:
            continue
        rows = []
        for name, lines in zip(policies, records, strict=True):
            budget = military_budget(lines, seat, start, stop)
            status = facts(lines, seat, start, stop)
            rows.append(dict(seed=seed, seat=seat, policy=name, count=count, draws=draws,
                             request_ms=start, spare=spare, order_ms=order, seconds=seconds,
                             **summary(lines, seat, start, stop), **budget, **status))
        for key in ("from_ms", "through_ms", "sample_at"):
            if rows[0][key] != rows[1][key]:
                raise ValueError("mismatched spending or army samples")
        yield from rows


def anchors(games, roots, only, *, compare_waits=False):
    for seed, seat, at, a, b in rolls.cases(games, only):
        root = roots[seat-1]
        if a["policy"] != "home" or b["policy"] not in ("safePlots", "spacedPlots"):
            raise ValueError("expected a farm-capacity trial")
        records = [list(log.path_lines(root / f"rng{row['policy']}00" / str(seed) / "game.log"))
                   for row in (a, b)]
        change = proposal(records, seat)
        if change is None or change[0] > at:
            raise ValueError("no additional granary request before the first order change")
        if compare_waits:
            if b["policy"] != "safePlots":
                raise ValueError("anchor the two waits at the ordinary safe count")
            a, b = b, {"policy": "spacedPlots"}
        yield root, seed, seat, *change, a, b


def measure(root, seed, seat, start, spare, a, b, counts):
    pairs = rolls.load_pairs(root, seed, seat, start, a, b, counts, decision="demand")
    for n, pair in pairs.items():
        names, runs, values = zip(*pair, strict=True)
        rows = rolls.cf.opening_rows(runs)
        if not n and a["policy"] == "home":
            rolls.first_change(rows[1], b, int(b["order_ms"]))
        order = rows[1]["order_ms"]
        draws = "/".join(map(str, values[0]))
        records = [list(log.path_lines(run.path / "game.log")) for run in runs]
        windows = list(windows_for_pair(records, seed, seat, start, spare, rows[0]["sample_ms"],
                                        order, names, n, draws))
        outcomes = [dict(seed=seed, seat=seat, policy=name, count=n, draws=draws, request_ms=start,
                         spare=spare, order_ms=order, **{k: row[k] for k in
                         ("sample_ms", "end_ms", "result", "army", "workers", "land_combat_deaths",
                          "enemy_land_combat_deaths", "military_exchange", "deposited", "deposit_net_advantage",
                          "deposited_gold", "deposited_iron", "copper_ms", "bronze_ms", "dark_ms")})
                    for name, row in zip(names, rows, strict=True)]
        for lines, row in zip(records, outcomes, strict=True):
            row.update(deaths(lines, seat, start, row["sample_ms"], row["land_combat_deaths"]))
        if outcomes[0]["dead_prior"] != outcomes[1]["dead_prior"]:
            raise ValueError("losses changed before the granary decision")
        yield windows, outcomes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path, help="verified copper_counterfire.py table")
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    parser.add_argument("--compare-waits", action="store_true",
                        help="compare both waits at the first extra safePlots request relative to home")
    parser.add_argument("--only", type=int, nargs=2, metavar=("SEED", "SEAT"), action="append", default=[])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", type=Path, help="write matched branches at the first extra request")
    mode.add_argument("--score", type=Path, help="output file prefix")
    args = parser.parse_args()
    ns = sorted(args.counts)
    if ns[0] != 0 or ns[-1] > 10 or len(set(ns)) != len(ns):
        parser.error("supply unique draw counts from zero to ten including zero")
    with args.games.open() as f:
        jobs = list(anchors(list(csv.DictReader(f)), args.roots, set(map(tuple, args.only)),
                            compare_waits=args.compare_waits))
    if not jobs:
        parser.error("no altered orders")
    periods, games = [], []
    for root, seed, seat, start, spare, a, b in jobs:
        print(seed, seat, start, spare, flush=True)
        if args.prepare:
            rolls.prepare(args.prepare, rolls.plan(root, seed, seat, start, a, b, ns, decision="demand"))
        else:
            for early, late in measure(root, seed, seat, start, spare, a, b, ns):
                periods.extend(early)
                games.extend(late)
    if args.score:
        rolls.cf.panel.write(Path(str(args.score)+"-windows.csv"), periods)
        rolls.cf.panel.write(Path(str(args.score)+"-games.csv"), games)


if __name__ == "__main__":
    main()
