"""Test predeclared indicators against later outcomes of the earlier-mining panel."""
import argparse
from collections import defaultdict
import csv
from hashlib import sha256
from pathlib import Path
from statistics import mean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_confirm as confirm

panel = confirm.panel
audit = panel.audit
PLAYERS = (1, 2)
POLICIES = ("home", "paymine")
MINUTES = (90, 120, 150)
RESOURCES = ("food", "wood", "stone", "gold", "iron")
SAMPLE_FIELDS = ("epoch", "workers", "army", "strength")
SIGNALS = ("deliveries", "net", "net_used", "metal", "recent", "recent_metal", "exchange", *SAMPLE_FIELDS)
RESULT = {"win": 1, "loss": -1}


def key(row):
    return int(row["seed"]), int(row["seat"]), int(row["offset"]), row["policy"]


def indexed(rows):
    data = {}
    for row in rows:
        k = key(row)
        if k in data:
            raise ValueError(f"duplicate game {k}")
        data[k] = row
    return data


def read(path):
    with path.open() as source:
        yield from csv.DictReader(source)


def opposite(result):
    return {"win": "loss", "loss": "win", "cap": "cap", "draw": "draw"}[result]


def unused(initial, now):
    """Subtract only increases in each resource. Spending starting stores gives no credit."""
    return sum(max(0, now["stock_"+resource] - initial["stock_"+resource]) for resource in RESOURCES)


def indicators(own, enemy, own_stored, enemy_stored, current, past):
    """Use the same endpoints and valuation for both players."""
    def gap(data, name):
        return data[name] - data["enemy_"+name]
    def metal(data):
        return gap(data, "deposited_gold") + gap(data, "deposited_iron")
    net = current["deposit_net_advantage"]
    return dict(deliveries=gap(current, "deposited"), net=net, net_used=net-own_stored+enemy_stored,
                metal=metal(current), recent=gap(current, "deposited")-gap(past, "deposited"),
                recent_metal=metal(current)-metal(past), exchange=current["military_exchange"],
                **{k: own[k]-enemy[k] for k in SAMPLE_FIELDS})


def snapshots(run, outcome):
    series = run.game[2]
    costs = audit.prices()[0]
    seat = run.seat
    log = run.path/"game.log"
    traces = [s for s in audit.LOG.path_lines(log)
              if " - deposit " in s or " cp start " in s or s.startswith("EE-GAME ")]
    for minute in MINUTES:
        index = 2*minute
        if index not in series[seat]:
            if minute*60000 < outcome["end_ms"]-1000:
                raise ValueError(f"missing {minute} minute sample in {run.path}")
            continue
        now = {p: series[p][index] for p in PLAYERS}
        at = now[1]["ms"]
        if now[2]["ms"] != at or not 0 <= at-minute*60000 < 1000:
            raise ValueError(f"inconsistent sample on {run.path}")
        if outcome["result"] != "cap" and at >= outcome["end_ms"]:
            continue
        sides = audit.bank.events(log, at, now, costs)
        values = audit.bank.exchange.balance(sides[seat], sides[3-seat])
        values.update(gathered=now[seat]["gathered"], enemy_gathered=now[3-seat]["gathered"])
        current = values | audit.territory.deliveries(traces, seat, at, values)
        earlier = {p: series[p][index-20] for p in PLAYERS}
        past = audit.territory.deliveries(traces, seat, earlier[seat]["ms"], dict(
            gathered=earlier[seat]["gathered"], enemy_gathered=earlier[3-seat]["gathered"], net_advantage=0))
        stored = {p: unused(series[p][0], now[p]) for p in PLAYERS}
        scores = indicators(now[seat], now[3-seat], stored[seat], stored[3-seat], current, past)
        yield dict(minute=minute, at=at, **scores, own_deposits=current["deposited"],
                   enemy_deposits=current["enemy_deposited"], own_unused=stored[seat], enemy_unused=stored[3-seat])


def analyze(root, seat, seeds, catalog, longer=None):
    """Replay each supplied prefix, once per physical game. Require the original manifest."""
    reference = indexed(read(catalog))
    seen = {}
    for seed in seeds:
        for draw in confirm.OFFSETS:
            originals = [reference[seed, seat, draw, arm] for arm in POLICIES]
            double = all(old["result"] == "cap" for old in originals)
            if longer and not double:
                continue
            for arm, old in zip(POLICIES, originals, strict=True):
                run = audit.load(root, seed, arm, ("research.lua",) if arm != "home" else (), draw,
                                 seen, keep_openings=True)
                identity = dict(seed=seed, seat=seat, offset=draw, policy=arm)
                if run.seat != seat or run.seconds != 9000:
                    raise ValueError(f"wrong seat or cap in {run.path}")
                report = audit.bank.duel.copper.read_result(run.path)
                result = audit.bank.outcome(report)
                original = dict(result=result if seat == 1 else opposite(result), end_ms=report["game_ms"])
                if (old["result"] != original["result"] or int(old["end_ms"]) != original["end_ms"]
                        or (old["roll_ms"] or "") != (str(run.roll_ms) if run.roll_ms is not None else "")):
                    raise ValueError(f"saved row differs from game {identity}")
                if double and old["final_result"]:
                    raise ValueError("unexpected existing extension of a double timeout")
                if longer:
                    yield identity | checked_finish(run, longer)
                    continue
                final = {}
                if not double and old["result"] == "cap":
                    final = checked_finish(run, root.with_name(root.name+"_long"))
                    for field, value in final.items():
                        if str(value) != old[field]:
                            raise ValueError(f"earlier continuation differs in {field} on {run.path}")
                stamp = sha256((run.path/"ticks").read_bytes()).hexdigest()
                yield identity | original | dict(double=int(double), stamp=stamp) | final, [
                    identity | info for info in snapshots(run, original)]


def checked_finish(run, root):
    follow = audit.follow(run, root)
    if (not 9_000_000 <= follow["final_ms"] <= 18_001_000 or
            follow["final_result"] == "cap" and follow["final_ms"] < 18_000_000 or
            min(follow["verified_events"], follow["verified_ticks"]) <= 0):
        raise ValueError(f"unexpected continuation of {run.path}")
    return {k: follow[k] for k in ("final_result", "final_ms", "verified_events", "verified_ticks")}


def collect(args):
    records = analyze(args.bank, args.seat, args.seeds, args.catalog, args.longer)
    args.out.mkdir(exist_ok=True, parents=True)
    if args.longer:
        panel.write(args.out/"extensions.csv", list(records))
    else:
        games, sample = zip(*records, strict=True)
        panel.write(args.out/"originals.csv", games)
        panel.write(args.out/"positions.csv", [s for group in sample for s in group],
                    ["seed", "seat", "offset", "policy", "minute", "at", *SIGNALS])


def combine(games, positions, extensions, seeds, *, interim=False):
    originals, later = indexed(games), indexed(extensions)
    expected = {(int(n), s, i, a) for n in seeds for s in PLAYERS for i in confirm.OFFSETS for a in POLICIES}
    if set(originals) != expected:
        raise ValueError("incomplete or extra game")
    pending = {k for k, r in originals.items() if int(r["double"])}
    if (not interim and set(later) != pending) or set(later)-pending:
        raise ValueError("missing or extra continuation")
    for k, r in originals.items():
        pair = [originals[k[:3]+(a,)] for a in POLICIES]
        if (k in pending) != all(x["result"] == "cap" for x in pair):
            raise ValueError("wrong cutoff classification")
        if k in later:
            r.update(later[k])
        if r.get("final_result"):
            if (r["result"] != "cap" or int(r["final_ms"]) < int(r["end_ms"])
                    or min(int(r["verified_ticks"]), int(r["verified_events"])) < 1):
                raise ValueError("unverified finish")
        elif r["result"] == "cap" and k not in pending:
            raise ValueError("missing earlier continuation")
        r.update(outcome=r.get("final_result") or r["result"], duration_ms=r.get("final_ms") or r["end_ms"])
    data = {}
    for point in positions:
        k, minute = key(point), int(point["minute"])
        if (k not in expected or minute not in MINUTES or (k, minute) in data or
                not 0 <= int(point["at"])-minute*60000 < 1000 or
                int(point["at"]) > int(originals[k]["end_ms"])):
            raise ValueError(f"invalid or duplicate sample at {k} minute {minute}")
        data[k, minute] = point
    for n, s, i, p in sorted(expected):
        k = n, s, i, p
        r = originals[k]
        for minute in MINUTES:
            if (k, minute) not in data and int(r["end_ms"]) >= minute*60000+1000:
                raise ValueError(f"missing sample at {k} minute {minute}")
            if (k, minute) not in data and r["result"] == "cap":
                raise ValueError(f"time limit without sample at {k} minute {minute}")
    return originals, data


def signals(games, points, minute, *, interim=False):
    """Collapse repeated games, including the two views of a zero-draw control."""
    seen = {}
    for k, r in sorted(games.items()):
        n, side, offset, policy = k
        if (k, minute) not in points:
            continue
        point = points[k, minute]
        index = policy, n, r["stamp"]
        direction = 1 if side == 1 else -1
        label = r["outcome"] if side == 1 else opposite(r["outcome"])
        scores = tuple(int(point[name])*direction for name in SIGNALS)
        if index in seen:
            other, same = seen[index]
            if same != scores or (other != label and not (interim and "cap" in (other, label))):
                raise ValueError(f"inconsistent mirrored result or scores for {k}")
            continue
        seen[index] = label, scores
        yield dict(seed=n, seat=side, offset=offset, policy=policy, minute=minute, outcome=r["outcome"],
                   **{name: int(point[name]) for name in SIGNALS})


def reversals(games, points, minute):
    for k, base in sorted(games.items()):
        if k[-1] != "home":
            continue
        other = k[:3]+("paymine",)
        trial = games[other]
        if not all(r["outcome"] in RESULT for r in (base, trial)) or trial["outcome"] == base["outcome"]:
            continue
        if (k, minute) not in points or (other, minute) not in points:
            continue
        before, after = points[k, minute], points[other, minute]
        if int(before["at"]) != int(after["at"]):
            raise ValueError("mismatched policy checkpoint")
        yield dict(seed=k[0], seat=k[1], offset=k[2], policy="switch", minute=minute, outcome=trial["outcome"],
                   **{name: int(after[name])-int(before[name]) for name in SIGNALS})


def evaluate(group, field):
    scores = defaultdict(list)
    correct = ties = unknown = 0
    for r in group:
        if r["outcome"] not in RESULT:
            unknown += 1
            continue
        product = int(r[field])*RESULT[r["outcome"]]
        correct += product > 0
        ties += product == 0
        scores[int(r["seed"])].append(1 if product > 0 else .5 if product == 0 else 0)
    avg = {n: mean(s) for n, s in scores.items()}
    leave = {n: mean(a for i, a in avg.items() if i != n) for n in avg if len(avg)>1}
    count = len(group)-unknown
    return dict(signal=field, games=len(group), unknown=unknown, resolved=count, maps=len(avg),
                right=correct, wrong=count-correct-ties, ties=ties,
                game_pct=round(100*(correct+ties*.5)/count, 3) if count else None,
                map_pct=round(100*mean(avg.values()), 3) if avg else None,
                low=round(100*min(leave.values()), 3) if leave else None,
                low_without=min(leave, key=leave.get) if leave else None,
                high=round(100*max(leave.values()), 3) if leave else None,
                high_without=max(leave, key=leave.get) if leave else None)


def join(args):
    def rows(name):
        return [r for d in args.parts for r in read(d/name) if d.is_dir()]
    games, data = combine(rows("originals.csv"), rows("positions.csv"),
                          [r for d in args.finish for r in read(d/"extensions.csv")],
                          args.seeds, interim=args.interim)
    summaries, predictions = [], []
    for minute in MINUTES:
        current = list(signals(games, data, minute, interim=args.interim))
        current.extend(reversals(games, data, minute))
        predictions.extend(current)
        for mode in (*POLICIES, "switch"):
            group = [r for r in current if r["policy"] == mode]
            summaries.extend(dict(minute=minute, policy=mode, **evaluate(group, field)) for field in SIGNALS)
    args.out.mkdir(parents=True, exist_ok=True)
    panel.write(args.out/"games.csv", [games[k] for k in sorted(games)])
    panel.write(args.out/"positions.csv", [data[k] for k in sorted(data)])
    panel.write(args.out/"predictions.csv", predictions)
    panel.write(args.out/"accuracy.csv", summaries)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_subparsers(dest="command", required=True)
    batch = action.add_parser("collect")
    batch.add_argument("bank", type=Path)
    batch.add_argument("seat", type=int, choices=PLAYERS)
    batch.add_argument("catalog", type=Path)
    batch.add_argument("out", type=Path)
    batch.add_argument("seeds", type=int, nargs="+")
    batch.add_argument("--longer", type=Path, help="verify all double timeouts against these runs")
    summary = action.add_parser("join")
    summary.add_argument("out", type=Path)
    summary.add_argument("seeds", nargs="+", type=int)
    summary.add_argument("--parts", type=Path, nargs="+", required=True)
    summary.add_argument("--finish", type=Path, nargs="+", default=[])
    summary.add_argument("--interim", action="store_true", help="allow pending games, for diagnostics only")
    args = parser.parse_args()
    (collect if args.command == "collect" else join)(args)
