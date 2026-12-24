"""Check Bronze relief purchases and compare the position before and after each trial first acts."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_depletion as supply
import copper_stability as stats
from copper_recruits import fleet, orders, panel

MARKER = "next next.print classic_lua "
TRIALS = {"landguard": "guard.land", "standin": "guard.other", "second": "guard.second"}
IDENTITY = ("seed", "seat", "offset", "policy", "sample_ms")


def catalog(path):
    with path.open() as f:
        rows = csv.DictReader(line for line in f if not line.startswith("#"))
        return {int(r["mID"]): (r["mUnitClass"], sum(int(r["mCost"+str(k)]) for k in range(2, 7)))
                for r in rows if r["mMakesUnit"] == "1"}


def purchase(ms, name, data, batch, classes):
    extra = name in ("standin", "second")
    if len(batch) < (1 if extra else 2):
        raise ValueError("missing purchase")
    text = batch[-1 if extra else -2]
    train = orders.TRAIN.match(text)
    if not train or (train[1], train[3], train[4]) != ("1", "1", "ok"):
        raise ValueError("expected one accepted order")
    tech = int(train[2])
    cls, price = classes[tech]
    if cls != data["class"] or int(data["age"]) != 3:
        raise ValueError("wrong era or class")
    record = {k: int(data[k]) for k in ("army", "queued", "threat", "strength")}
    if (record["threat"] <= record["strength"] or record["queued"] < int(not extra)
            or not 0 <= record["army"] < (4 if extra else 8)):
        raise ValueError("invalid threat or queue")
    if extra:
        if int(data["tech"]) != tech or int(data["paid"]) != price or data["blocked"] == cls:
            raise ValueError("unexpected substitution")
        if name == "second":
            record.update(land=int(data["land"]), active=int(data["active"]))
            if record["active"] != 1 or not 1 <= record["land"] <= record["queued"]:
                raise ValueError("expected a single producer training a land soldier")
    else:
        detail = panel.audit.LOG.kv(batch[-1])
        if (not batch[-1].startswith(MARKER+"relief.train ") or detail["class"] != cls
                or int(detail["tech"]) != tech or detail["army"] != data["army"]
                or int(detail["income"]) < 2*int(detail["cost"])):
            raise ValueError("invalid relief receipt")
    stock = orders.STOCK.search(text)
    if not stock:
        raise ValueError("missing balance")
    return dict(ms=ms, tech=tech, unit=cls, price=price, blocked=data.get("blocked"),
                after="/".join(stock.groups()), producer=int(panel.audit.LOG.kv(text)["first"]), **record)


def orders_paid(lines, seat, arm, end, classes):
    batch, last, last_paid = [], -1, -1
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, t, player, body = line.split(" ", 3)
        ms = int(t)
        if player != f"p{seat}" or ms > end:
            continue
        if ms != last:
            batch.clear()
            last = ms
        for trial, marker in TRIALS.items():
            if body.startswith(MARKER + marker + " "):
                if arm != trial or ms <= last_paid:
                    raise ValueError("unexpected extra defender")
                yield purchase(ms, arm, panel.audit.LOG.kv(body), batch, classes)
                last_paid = ms
        batch.append(body)


def exposure(lines, seat, start, stop):
    """Measure all subsequent Classic views and local iron reports up to one shared boundary."""
    views, totals, previous = [], [], -1
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.view " not in line:
            continue
        ms = int(line.split(" ", 2)[1])
        if not start < ms <= stop:
            continue
        match = fleet.temple.SOLDIERS.search(line)
        if not match or ms <= previous:
            raise ValueError("bad view")
        previous = ms
        views.append(tuple(map(int, match.groups())))
    for report in supply.iron_jobs(lines, seat):
        if start < report["ms"] <= stop and report["sites"] and not report["omitted"]:
            totals.append(report)
    return dict(views=len(views), soldiers=sum(n for n, power, threat in views),
                power=sum(power for n, power, threat in views), pressure=sum(threat for n, power, threat in views),
                exposed=sum(not n and threat > 0 for n, power, threat in views),
                outmatched=sum(power < threat for n, power, threat in views),
                last_n=views[-1][0] if views else None,
                mines=len(totals), vacant=sum(not r["workers"] for r in totals),
                crews=sum(r["full"] >= 2 for r in totals), miners=sum(r["workers"] for r in totals))


def windows(root, rows, original, policies, classes):
    """Score matched periods. Short games without a changed order still have outcome rows."""
    games = {}
    for row in rows:
        key = tuple(int(row[f]) for f in IDENTITY[:3])
        arm = row["policy"]
        group = games.setdefault(key, {})
        if arm in group:
            raise ValueError("duplicate run")
        group[arm] = row
    paid, effects = [], []
    for (seed, seat, off), group in games.items():
        if set(group) != {original, *policies} or len({r["sample_ms"] for r in group.values()}) != 1:
            raise ValueError("different arms or clocks")
        stop = int(group[original]["sample_ms"])
        baseline = None
        for arm in policies:
            game = group[arm]
            when = int(game.get("order_ms") or 0)
            if not 0 < when < stop:
                continue
            source = root / f"rng{arm}{off:02d}" / str(seed) / "game.log"
            trial = list(panel.audit.LOG.path_lines(source))
            if arm in TRIALS:
                orders = list(orders_paid(trial, seat, arm, stop, classes))
                if not orders or orders[0]["ms"] != when:
                    raise ValueError(f"first payment does not match the first order on {source}")
                paid.extend({k: game[k] for k in IDENTITY} | row for row in orders)
            if baseline is None:
                base = root / f"rng{original}{off:02d}" / str(seed) / "game.log"
                baseline = list(panel.audit.LOG.path_lines(base))
            short = min(when + 600_000, stop)
            if short-when != int(game["effect_ms"]):
                raise ValueError("inconsistent intervention window")
            for label, log in ((original, baseline), (arm, trial)):
                key = {k: group[label][k] for k in IDENTITY}
                prefix = "before" if label == original else "after"
                fields = {k: game[f"{prefix}_{k}"] for k in ("dead", "kills", "deposits", "enemy_deposits")}
                for phase, start, end in (("first", when, short), ("later", short, stop)):
                    if start >= end:
                        continue
                    effects.append(key | dict(trial=arm, phase=phase, begin=start, end=end) |
                                   exposure(log, seat, start, end) | (fields if phase == "first" else {}))
    return paid, effects


def differences(games, effects, original, change):
    """Keep the full map design. An intervention outside the shared clock contributes zero difference."""
    pairs = stats.blocks(games, original, change)
    windows = {}
    for r in effects:
        if r["trial"] != change:
            continue
        key = tuple(r[k] for k in IDENTITY) + (r["phase"],)
        if key in windows:
            raise ValueError("repeated effect")
        windows[key] = r
    values = ("views", "exposed", "outmatched", "soldiers", "power", "pressure", "vacant", "miners")
    keys = dict(first=(*values, "dead", "kills", "deposits", "enemy_deposits"), later=values)
    result = []
    for group in pairs:
        block = []
        for control, trial in group:
            start = int(trial["order_ms"] or 0)
            cutoff = int(trial["sample_ms"])
            pair = []
            for source in (control, trial):
                base = tuple(source[k] for k in IDENTITY)
                entry = {}
                for phase, fields in keys.items():
                    record = windows.pop(base+(phase,), {})
                    after = 600_000 if phase == "later" else 0
                    if bool(record) != (start > 0 and start+after < cutoff):
                        raise ValueError("missing or unexpected outcome window")
                    entry.update({phase+"_"+k: int(record[k]) if record else 0 for k in fields})
                pair.append(entry)
            block.append(tuple(pair))
        result.append(block)
    if windows:
        raise ValueError("effect without game")
    for phase, fields in keys.items():
        for field in fields:
            yield dict(trial=change, **stats.summarize(result, phase+"_"+field))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("original")
    parser.add_argument("arms", nargs="+")
    parser.add_argument("--tree", type=Path, default=Path("data/db/dbtechtree.csv"))
    parser.add_argument("--spread", action="store_true")
    args = parser.parse_args()
    if len(set(args.arms)) != len(args.arms) or args.original in args.arms:
        parser.error("duplicate policy")
    with (args.folder/"games.csv").open() as f:
        games = list(csv.DictReader(f))
    paid, results = windows(args.root, games, args.original, args.arms, catalog(args.tree))
    if any(a in TRIALS for a in args.arms):
        panel.write(args.folder/"defenders.csv", paid, (*IDENTITY, "ms", "tech", "unit"))
    panel.write(args.folder/"exposure.csv", results, (*IDENTITY, "trial", "phase"))
    if args.spread:
        summary = [r for name in args.arms for r in differences(games, results, args.original, name)]
        panel.write(args.folder/"effects.csv", summary)
