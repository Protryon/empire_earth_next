"""Replay one mine hit with the same dodge and different defender funding."""
import argparse
import csv
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_rolls as m

TRIALS = {"oreStep": "raiseStep", "idleStep": "raiseIdle"}


def before_order(left, right, seat, start, order, *, same_tick=False):
    """The first affordability exception must follow the step and immediately fund a recruit."""
    if (order != start if same_tick else not start < order <= start+1100):
        raise ValueError("the first train must follow the mine step")
    probe = f"EE-AI {order} p{seat} next next.print classic_lua defense.thin "
    command = f"EE-AI {order} p{seat} next next.cmd train "
    for a, b in zip(left, right):
        if a != b:
            if b.startswith(probe):
                paid = next(right, "")
                if paid.startswith(command) and " result=ok " in paid:
                    return
            raise ValueError("different game history before the purchase")
    raise ValueError("no defender funding")


def paired(root, seed, seat, folder, points, n, seen, history, trial):
    original = root/f"rng{m.TOWER}00"/str(seed)
    point = points[seed, seat]
    src = m.instrument((folder/f"{m.TOWER}.lua").read_text(), points, n)
    expected = {"militia.lua": sha256(src.encode()).hexdigest()}
    runs = []
    for name in (m.variant(m.TOWER, n), TRIALS[trial]+str(n) if n else trial):
        if runs:
            expected["units.lua"] = sha256((folder/f"{trial}.lua").read_bytes()).hexdigest()
        run = m.cf.audit.load(root, seed, name, tuple(expected), 0, seen)
        actual = m.cf.audit.verified_modules(run.path/"scripts", seat)
        if run.seat != seat or run.seconds != 9000 or any(actual[k] != v for k, v in expected.items()):
            raise ValueError("wrong seat, clock or intervention")
        values = m.same_prefix(run.path, original, point, n, seat, history)
        runs.append(run)
    rows = m.cf.opening_rows(runs)
    order = rows[1]["order_ms"]
    if order is None or rows[0]["order_ms"]:
        raise ValueError("missing first changed command")
    paths = [r.path/"game.log" for r in runs]
    with paths[0].open() as left, paths[1].open() as right:
        before_order(left, right, seat, point[0], order)
    return paths, rows, order, values


def study(root, seed, seat, folder, points, draws, trial):
    t, worker, mine, guard = points[seed, seat]
    names = m.budget_orders.priority.units()
    seen, history = {}, {}
    for n in draws:
        paths, rows, order, values = paired(root, seed, seat, folder, points, n, seen, history, trial)
        end = int(rows[0]["sample_ms"])
        data = [m.mine_contacts.read(m.economy.log.path_lines(path), seat, end, towers=True) for path in paths]
        if not all(d[-1] for d in data):
            raise ValueError("missing tower step")
        first = data[0][-1][0]
        if first[:4] != (t, worker, guard, mine) or first != data[1][-1][0]:
            raise ValueError("different first tower step")
        fields = ("sample_ms", "result", "deposited", "military_exchange", "land_combat_deaths",
                  "workers", "army", "deposit_net_advantage")
        for arm, row, path, events in zip((m.TOWER, trial), rows, paths, data, strict=True):
            sample = m.economy.log.read(path)[2][seat]
            _, details = m.record(events, first, row, sample)
            details.update(m.training(m.economy.log.path_lines(path), t, seat, names))
            yield dict(seed=seed, seat=seat, policy=arm, step_ms=t, order_ms=order, count=n,
                       draws="/".join(map(str, values))) | details | {k: row[k] for k in fields}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("scripts", type=Path)
    parser.add_argument("bank", type=Path)
    parser.add_argument("seed", type=int)
    parser.add_argument("seat", type=int, choices=(1, 2))
    parser.add_argument("output", type=Path)
    parser.add_argument("--trial", choices=TRIALS, default="oreStep")
    args = parser.parse_args()
    with args.first.open() as f:
        points = m.contacts(list(csv.DictReader(f)))
    if (args.seed, args.seat) not in points:
        parser.error("no tower contact selected")
    rows = list(study(args.bank, args.seed, args.seat, args.scripts, points, range(11), args.trial))
    m.cf.panel.write(args.output, rows)
    print(len(rows)//2, "matched funding branches")


if __name__ == "__main__":
    main()
