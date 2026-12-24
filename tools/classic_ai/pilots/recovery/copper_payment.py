"""Replay research budget cases, including a save during each delayed purchase."""
import argparse
from hashlib import sha256
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_guided as guided
import copper_mining as mining
import copper_mining_replay as replay

# (seed, seat, extra draws, previous rule, live rule, command spending the margin)
CASES = (
    (1643, 2, 0, "mining", "paymine", "build"),
    (1645, 1, 1, "mining", "paymine", "train"),
    (1645, 1, 1, "dual", "payboth", "train"),
    (1641, 1, 0, "mining", "paymine", None),
    (1641, 1, 0, "dual", "payboth", None),
)
CHISEL = (1663, 2, 10, "mining", "paymine", "build")
TRAIN = (1628, 2, 10, "mining", "paymine", "train")


def first_difference(left, right, seat, action, tech=4091):
    """Compare the whole prefix. The skipped payment must follow another purchase in that same turn."""
    previous = None
    for i, (a, b) in enumerate(zip_longest(left, right), 1):
        if a != b:
            if not action or not previous or not a or not b:
                raise ValueError("unexpected action or truncated game")
            ms = int(a.split()[1])
            prefix = f"EE-AI {ms} p{seat} next next.cmd "
            balance = mining.funds(previous)
            # Skipping a payment can end this seat's turn. Accept the same
            # balance on the next hit before another one-second decision.
            later = int(b.split()[1])
            retained = b.startswith(prefix+"move ") or (
                ms < later < ms + 1000 and b.startswith(f"EE-AI {later} p{seat} combat hit "))
            if (not previous.startswith(prefix+action+" ") or " result=ok " not in previous
                    or not a.startswith(prefix+"research ") or f" a={tech} " not in a or " result=ok " not in a
                    or not retained or balance != mining.funds(b)):
                raise ValueError(f"unexpected first change in gameplay at event {i}")
            food, wood, *other = balance
            if mining.funds(a) != (food-150, wood-100, *other) or wood >= 200:
                raise ValueError("expected a 100 wood purchase leaving under 100 wood")
            return ms, wood
        if a.startswith("EE-AI ") and f" p{seat} next next.cmd " in a:
            previous = a
    if action:
        raise ValueError("expected a delayed purchase")
    return None, None


def audit(folder, seat, seed, offset, build):
    info, events, saves = replay.replay(folder, seed, seat, build, True, offset=offset)
    config, _, report, *_ = guided.inputs(folder)
    stop = max(int(line.split()[1]) for line in mining.LOG.path_lines(folder/"game.log")
               if line.startswith("EE-GAME ") and f" p{seat} sample " in line)
    purchases = []
    for wood in (False, True):
        h = mining.history(mining.LOG.path_lines(folder/"game.log"), seat, stop, wood=wood)
        purchases.extend(mining.ledger(h))
    return info, events, saves, config["candidate"]["research.lua"], report, purchases


def check(original, trial, reloads, builds, case, tech=4091):
    seed, seat, offset, base, target, action = case
    before, after = (Path(f"rng{arm}{offset:02d}")/str(seed) for arm in (base, target))
    exes, result = guided.comparison(original/before, trial/before)
    if exes != builds:
        raise ValueError("unexpected executable")
    a, script_a, saves_a, old_hash, old_report, old = audit(trial/before, seat, seed, offset, builds[1])
    b, script_b, saves_b, new_hash, new_report, new = audit(trial/after, seat, seed, offset, builds[1])
    if a != b or saves_a or saves_b or old_hash == new_hash:
        raise ValueError("expected only the tested seat's research module to change")
    start, wood = first_difference(script_a, script_b, seat, action, tech)
    identity = dict(seed=seed, seat=seat, offset=offset, base=base, policy=target)
    details = [dict(identity, script=arm, **item) for arm, purchases in ((base, old), (target, new))
               for item in purchases]
    row = dict(identity, ticks=result["ticks"], events=result["events"], action=action,
               wood_before=wood, first_ms=start)
    if not action:
        if (old != new or old_report != new_report
                or (trial/before/"ticks").read_bytes() != (trial/after/"ticks").read_bytes()):
            raise ValueError("changed a negative control")
        return row, details
    old_buy, = [p for p in old if p["paid_ms"] == start and p["tech"] == tech]
    new_buy, = [p for p in new if p["tech"] == tech]
    if (not old_buy["below_margin"] or old_buy["request_ms"] is None
            or any(old_buy[k] != new_buy[k] for k in ("request_ms", "request_stock", "workers"))
            or not new_buy["paid_ms"] or new_buy["paid_ms"] <= start
            or any(p["below_margin"] != 0 for p in new if p["request_ms"] is not None)):
        raise ValueError("new rule failed to defer, pay or preserve the reserve")
    c, resumed, saves, same_hash, _, repeated = audit(reloads/after, seat, seed, offset, builds[1])
    save, = saves
    if (c != b or same_hash != new_hash or repeated != new
            or (trial/after/"ticks").read_bytes() != (reloads/after/"ticks").read_bytes()
            or not start < save["at_ms"] < new_buy["paid_ms"]):
        raise ValueError("different rerun or checkpoint outside payment delay")
    for i, (x, y) in enumerate(zip_longest(replay.engine.checks.events(trial/after), resumed), 1):
        if x != y:
            raise ValueError(f"save changed event {i}")
    row.update(paid_ms=new_buy["paid_ms"], delay_ms=new_buy["paid_ms"]-start,
               old_wood=int(old_buy["after"].split("/")[1]), new_wood=int(new_buy["after"].split("/")[1]),
               saved_ms=save["at_ms"], resumed_ticks=save["ticks"])
    return row, details


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    single = parser.add_mutually_exclusive_group()
    single.add_argument("--chisel", action="store_true", help="check the independent Hardened Chisel replay")
    single.add_argument("--train", action="store_true", help="check Metal Working after training on 1628")
    for arg in ("original", "trial", "reloads", "old_exe", "new_exe", "out"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    builds = tuple(sha256(p.read_bytes()).hexdigest() for p in (args.old_exe, args.new_exe))
    rows, ledger = [], []
    cases = (CHISEL,) if args.chisel else (TRAIN,) if args.train else CASES
    for case in cases:
        row, records = check(args.original, args.trial, args.reloads, builds, case, 4092 if args.chisel else 4091)
        rows.append(row)
        ledger.extend(records)
    args.out.mkdir(exist_ok=True, parents=True)
    mining.panel.write(args.out/"cases.csv", rows)
    mining.panel.write(args.out/"ledger.csv", ledger)


if __name__ == "__main__":
    main()
