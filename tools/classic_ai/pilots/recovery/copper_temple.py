"""Compare Copper payments, deliveries and defense after the first changed order."""
import argparse
from collections import Counter
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_gold as gold
import copper_orders as orders
import copper_panel as panel
import copper_relief as relief
import copper_scores as audit

BRONZE = re.compile(r"next next\.cmd research n=1 a=3 b=1 .*result=ok ")
SOLDIERS = re.compile(r" army=(\d+)/(-?\d+) threat=(-?\d+) ")
TEMPLE = {1040: "emissary", 1076: "priest", 1077: "prophet"}
TROOPS = {2009: "slinger", 2024: "spear", 3011: "mace", 3018: "bow", 3020: "horse"}


def account(lines, seat, end):
    """Payments through the shared sample, retaining every accepted training receipt."""
    bronze = None
    paid = []
    last = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next " not in line:
            continue
        _, ms, who, body = line.split(" ", 3)
        ms = int(ms)
        if who != f"p{seat}" or ms > end:
            continue
        if BRONZE.match(body):
            bronze = bronze or ms
        stock = orders.STOCK.search(body)
        if body.startswith("next next.cmd train "):
            match = orders.TRAIN.match(body)
            if not stock or not match:
                raise ValueError("missing balances or training result")
            if match[4] == "ok":
                # Citizens may be bought in batches. Temple and ordinary
                # troop orders use one receipt per recruit.
                tech = int(match[2])
                if tech in (TEMPLE | TROOPS) and (match[1] != "1" or match[3] != "1"):
                    raise ValueError("unexpected group payment")
                before = last[1] if last and last[0] == ms else None
                paid.append((ms, tech, before, int(stock[4])))
        if stock:
            last = ms, int(stock[4])
    return bronze, paid


def purchases(paid, start, limit):
    """Separate the entire first update from the ten minutes that start there."""
    first = [p for p in paid if p[0] == start]
    update = Counter(p[1] for p in first)
    window = [(ms, tech) for ms, tech, *_ in paid if start <= ms < limit]
    before = [a for _, tech, a, _ in first if tech in TEMPLE]
    if any(a is None or a < b for _, tech, a, b in first if tech in TEMPLE):
        raise ValueError("no same-update gold balance for a Temple order")
    result = dict(gold_at_temple=before[0] if before else None,
                  temple_gold=sum(a-b for _, tech, a, b in first if tech in TEMPLE),
                  gold_after_train=first[-1][3] if first else None,
                  troop_ms=next((ms for ms, tech in window if tech in TROOPS), None),
                  temple_orders=sum(tech in TEMPLE for _, tech in window),
                  troop_orders=sum(tech in TROOPS for _, tech in window))
    result.update({"batch_"+name: update[k] for k, name in (TEMPLE | TROOPS).items()})
    return result


def records(run, row):
    lines = list(audit.LOG.path_lines(run.path/"game.log"))
    end = row["sample_ms"]
    checks = [r for r in gold.gates(lines, run.seat) if r[0] <= end]
    bronze, paid = account(lines, run.seat, end)
    defender = relief.payments(lines, run.seat, age=2, end=end)
    if "castle" in run.arm or "templeguard" in run.arm:
        if defender["copper_defenders"] > 4:
            raise ValueError("too many capped Copper exceptions")
    if checks and bronze and checks[0][0] > bronze:
        raise ValueError("gold gate after payment for Bronze")
    row.update(bronze_paid_ms=bronze, slot_checks=len(checks),
               slot_ms=checks[0][0] if checks else None, **defender)
    return lines, paid


def defense(lines, seat, start, end):
    """Classic counts soldiers separately from the broader game sample."""
    troops = []
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.view " not in line:
            continue
        ms = int(line.split(" ", 2)[1])
        if start <= ms < end:
            view = SOLDIERS.search(line)
            if not view:
                raise ValueError("missing view of defenders")
            troops.append((ms, *map(int, view.groups())))
    return dict(views=len(troops), no_soldiers=sum(n == 0 for _, n, _, _ in troops),
                exposed=sum(n == 0 and threat > 0 for _, n, _, threat in troops),
                outmatched=sum(power < threat for _, _, power, threat in troops),
                first_soldier_ms=next((ms for ms, n, _, _ in troops if n), None),
                soldiers_last=troops[-1][1] if troops else None)


def window(run, record, row, start):
    end = min(start+600_000, row["sample_ms"])
    lines, paid = record
    soldiers = [r["army"] for r in run.game[2][run.seat].values() if start <= r["ms"] < end]
    info = orders.observations(lines, run.seat, start, end, start)
    return dict(seed=run.seed, seat=run.seat, offset=run.offset, policy=run.arm, start_ms=start, span_ms=end-start,
                bronze_paid_ms=row["bronze_paid_ms"], bronze_ms=row["bronze_ms"],
                samples=len(soldiers), empty=sum(n == 0 for n in soldiers),
                army_last=soldiers[-1] if soldiers else None,
                dead=info["dead"], kills=info["kills"], deposits=info["deposits"], gold=info["gold_30"],
                **purchases(paid, start, end), **defense(lines, run.seat, start, end))


def study(root, seed, arms, offsets):
    original = arms[0].partition(":")[0]
    seen = {}
    runs = [audit.load(root, seed, name, modules, i, seen, keep_openings=True)
            for name, modules, _ in map(audit.arm, arms) for i in offsets]
    rows, extra = panel.score(runs, original, observation="reserve.slots")
    if extra:
        raise ValueError("compare each candidate separately when the shared clocks differ")
    cases, detail = {}, []
    for g, row in zip(runs, rows, strict=True):
        record = records(g, row)
        if g.arm == original:
            cases[g.offset] = g, record, row
            continue
        start = row.get("order_ms")
        if start is None or start >= row["sample_ms"]:
            continue
        for side in (cases[g.offset], (g, record, row)):
            detail.append(dict(comparison=g.arm, **window(*side, start)))
    return rows, detail


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("seeds", type=int, nargs="+")
    p.add_argument("--arm", action="append", required=True)
    p.add_argument("--offsets", type=int, nargs="+", default=[0, 1, 5, 10])
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        p.error("repeated seed")
    rows, details = [], []
    for n in args.seeds:
        a, b = study(args.root, n, args.arm, args.offsets)
        rows.extend(a)
        details.extend(b)
    args.output.mkdir(parents=True, exist_ok=True)
    panel.write(args.output/"games.csv", rows)
    panel.write(args.output/"decisions.csv", details, ["comparison", "seed", "seat", "offset", "policy"])
