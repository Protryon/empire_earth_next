"""Check decisions during a Stone iron shortage independently of the Copper roll experiment."""
import argparse
import csv
from pathlib import Path
import re
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_scores as audit

WAIT = re.compile(r"shortage\.wait class=(\w+) army=(\d+) strength=(\d+) threat=(\d+)")
RESEARCH = re.compile(r"next\.cmd research n=1 a=2 b=1 .*result=ok ")


def orders(lines, seat, end):
    """Track queue requests, paid units, the Copper purchase and the first affected order."""
    row = dict(request_ms=None, wait_ms=None, held_unit=None, army_at_wait=None, threat_at_wait=None,
               pay_ms=None, spear_pre=0, raft_pre=0, raft_ms=None, boats_paid=0, waits=0)
    prefix = f"p{seat} next "
    for line in lines:
        if prefix not in line or not line.startswith("EE-AI "):
            continue
        _, ms, who, body = line.split(" ", 3)
        ms = int(ms)
        if who != f"p{seat}" or ms > end:
            continue
        if "epoch.advance from=1 to=2 " in body:
            row["request_ms"] = row["request_ms"] or ms
        if "shortage.wait " in body:
            match = WAIT.search(body)
            if not match or row["request_ms"] is None or row["pay_ms"] is not None:
                raise ValueError("unexpected Stone decision")
            row["waits"] += 1
            if row["wait_ms"] is None:
                row.update(wait_ms=ms, held_unit=match[1], army_at_wait=int(match[2]), threat_at_wait=int(match[4]))
        if RESEARCH.search(body):
            row["pay_ms"] = row["pay_ms"] or ms
        if (m := audit.copper_orders.TRAIN.match(body)) and m[4] == "ok":
            unit = int(m[2])
            if unit == 2001:
                row["raft_ms"] = row["raft_ms"] or ms
            if unit == 2000:
                row["boats_paid"] += 1
            if row["request_ms"] is not None and row["pay_ms"] is None:
                row["raft_pre"] += int(unit == 2001)
                row["spear_pre"] += int(unit == 2024)
    return row


def audit_price(reference, observer):
    audit.check_replay(observer, reference.path, observation="advance.price")
    rows = []
    for line in audit.LOG.path_lines(observer.path/"game.log"):
        if f" p{reference.seat} next next.print classic_lua advance.price id=2 " not in line:
            continue
        match = re.search(r"available=(\d+) cost=([\d/]+) ", line)
        stock = audit.copper_orders.STOCK.search(line)
        if not match or not stock:
            raise ValueError("malformed price receipt")
        rows.append((int(line.split()[1]), int(match[1]), tuple(map(int, match[2].split("/"))),
                     tuple(map(int, stock.groups()))))
    if not rows or len({row[2] for row in rows}) != 1 or len(rows[0][2]) != 5:
        raise ValueError("expected a single observed Copper price")
    price = rows[0][2]
    high = max(rows, key=lambda r: r[3][-1])
    print("Copper attempts", len(rows), "available", sum(r[1] for r in rows), "price", price,
          "first", rows[0], "peak iron", high, "affordable",
          sum(all(s >= c for s, c in zip(r[3], price)) for r in rows), file=sys.stderr)


def load_openings(seed, arms, offsets, *, stalled=False, single=()):
    # A Stone decision can change when Copper occurs and which draws are next.
    # Hold each opening fixed across its own offsets. Require all other settings
    # and the opponent's scripts to agree across all policies.
    shared = {}
    groups = {}
    for arm, (folder, modules) in arms.items():
        seen = {}
        games = {}
        for i in ([0] if (stalled and arm == "home") or arm in single else offsets):
            game = audit.load(folder, seed, arm, modules, i, seen, keep_openings=True)
            if i:
                if game.roll_ms is None:
                    audit.check_replay(game, games[0].path)
                else:
                    audit.compare(game, games[0])
            games[i] = game
        for key, value in seen.items():
            if isinstance(key, tuple) and key[1] in ("draw", "transition"):
                continue
            audit.same(shared, key, value, games[0].path)
        groups[arm] = games
    return groups, shared


def comparison(root, control, seed, choices, offsets, *, stalled=False, price=False):
    arms = {"home": (control, ())}
    arms.update({arm: (root, ("units.lua",)) for arm in choices})
    groups, shared = load_openings(seed, arms, offsets, stalled=stalled)
    ordinary = groups["home"]
    if stalled and ordinary[0].roll_ms is not None:
        raise ValueError("a single control is invalid after reaching Copper")
    if price:
        passive = audit.load(root, seed, "invoice", ("research.lua",), 0, shared, keep_openings=True)
        audit_price(ordinary[0], passive)
    end = min(max(g.game[2][g.seat]) for group in groups.values() for g in group.values())
    clock = ordinary[0].game[2][ordinary[0].seat][end]["ms"]
    for arm, games in groups.items():
        for i, game in games.items():
            base = ordinary[0 if stalled else i]
            row = audit.position(game, end)
            if row["sample_ms"] != clock:
                raise ValueError("unequal cutoffs")
            lines = audit.LOG.path_lines(game.path / "game.log")
            info = orders(lines, game.seat, row["end_ms"])
            t = info["wait_ms"]
            if t is None and arm != "home":
                audit.check_replay(game, base.path)
            change = audit.compare(game, base, earliest=t if t is not None else clock)
            if t is not None and t >= min(game.roll_ms or row["end_ms"], base.roll_ms or row["end_ms"]):
                raise ValueError("no pre-Copper decision")
            sample = game.game[2][game.seat][end]
            yield row | change | info | dict(boats=sample["boats"], got_copper_ms=game.game[3][game.seat].get(2),
                                             got_bronze_ms=game.game[3][game.seat].get(3))


def unfinished(rows, stalled, reference="home", *, all_caps=False):
    """Match an unfinished game to a decision on the same map and nominal draw count."""
    ordinary = {(r["seed"], r["offset"]): r for r in rows if r["policy"] == reference}
    needed = set()
    for r in rows:
        if r["policy"] == reference:
            continue
        base = ordinary[(r["seed"], 0 if stalled else r["offset"])]
        if all_caps or base["result"] != r["result"]:
            for item in (base, r):
                if item["result"] == "cap":
                    needed.add((item["seed"], item["seat"], item["offset"], item["policy"]))
    return sorted(needed)


def output(rows, folders, *, stalled=False, reference="home", plan=False, longer=None, all_caps=False):
    pending = unfinished(rows, stalled, reference, all_caps=all_caps)
    if plan:
        for case in pending:
            print(*case)
        return
    if longer:
        lookup = {(r["seed"], r["seat"], r["offset"], r["policy"]): r for r in rows}
        for seed, seat, offset, arm in pending:
            run = SimpleNamespace(seed=seed, seat=seat, arm=arm,
                                  path=folders[arm]/f"rng{arm}{offset:02d}"/str(seed))
            lookup[seed, seat, offset, arm].update(audit.follow(run, longer))
    fields = list(dict.fromkeys(name for row in rows for name in row))
    writer = csv.DictWriter(sys.stdout, fieldnames=fields, lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("control", type=Path)
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--trial", action="append", required=True)
    parser.add_argument("--offsets", nargs="+", type=int, default=[0])
    parser.add_argument("--stalled", action="store_true", help="one control that never reached Copper")
    parser.add_argument("--price", action="store_true", help="verify the passive price observer")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true", help="show divergent time limits to extend")
    group.add_argument("--longer", type=Path, help="verify all required extensions")
    args = parser.parse_args()
    if (len(set(args.seeds)) != len(args.seeds) or len(set(args.trial)) != len(args.trial)
            or "home" in args.trial or sorted(set(args.offsets)) != args.offsets
            or args.offsets[0] != 0 or args.offsets[-1] > 10):
        parser.error("expected unique seeds and trials, and increasing offsets from zero through ten")
    rows = [row for n in args.seeds for row in comparison(
        args.root, args.control, n, args.trial, args.offsets, stalled=args.stalled, price=args.price)]
    folders = dict.fromkeys(args.trial, args.root)
    output(rows, dict(folders, home=args.control), stalled=args.stalled, plan=args.plan, longer=args.longer)
