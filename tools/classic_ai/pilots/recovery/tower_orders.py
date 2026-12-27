"""Compare matched Classic military and worker orders, including timing-only changes."""
import argparse
from collections import Counter
import csv
import hashlib
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_battle_losses as losses
import march_support as support

rolls = support.rolls
WATCH = ("military", "tower", "raid_tower", "push_tower", "departed_tower", "workers_lost")
WORKER_ORDERS = {"development": ("repair",), "build": ("repair",), "allocation": ("repair", "stop"),
                 "hire": ("train",)}


def gather_target(command, *, allow_explore=False):
    fields = command.split()
    data = dict(part.split("=", 1) for part in fields[1:] if "=" in part)
    if (allow_explore and fields[:1] == ["explore"] and data.get("n") == "1" and data.get("result") == "ok"
            and int(data.get("first", 0)) > 0 and data.get("a") == data.get("b") == "0"):
        return data["first"], "explore"
    if (not fields or fields[0] != "gather" or data.get("n") != "1" or data.get("result") != "ok"
            or int(data.get("first", 0)) <= 0 or int(data.get("a", 0)) <= 0):
        raise ValueError("expected a successful single-worker gather order")
    return data["first"], data["a"]


def difference(turns, *, decision="march"):
    """The same order one update earlier is a real change. Never pair it with a later turn."""
    for i, (left, right) in enumerate(zip_longest(*turns, fillvalue="")):
        if left != right:
            if decision in ("retarget", "redirect"):
                worker, old = gather_target(left)
                other, new = gather_target(right, allow_explore=decision == "redirect")
                if worker != other or old == new:
                    raise ValueError("expected a new target for the same worker")
            elif decision == "flee":
                if not right.startswith("move ") or "result=ok" not in right.split():
                    raise ValueError("expected a successful recall")
            elif decision == "rally":
                fields = dict(word.split("=", 1) for word in left.split() if "=" in word)
                if not left.startswith("move ") or fields.get("result") != "ok" or int(fields.get("n", 0)) < 14:
                    raise ValueError("expected a full raid departure")
            elif decision in WORKER_ORDERS:
                # The control had to issue the single-worker order the
                # new policy avoids. A later attack is no substitute.
                fields = left.split()
                if (not fields or fields[0] not in WORKER_ORDERS[decision]
                        or (decision == "hire" and not {"a=1074", "b=1"}.issubset(fields))
                        or "n=1" not in fields or "result=ok" not in fields):
                    raise ValueError("unexpected first changed worker order")
            elif not any(c.startswith(("stop ", "attack ", "move ")) and "result=ok" in c.split()
                         for c in (left, right)):
                raise ValueError("unexpected first changed group order")
            return dict(before=left, after=right, shared_orders=i)
    raise ValueError("no changed order on this turn")


def costs(lines, seat, start, score, prices, ships):
    """Use both armies, including Stone raiders dispatched before roster logging begins."""
    finish = int(score["sample_ms"])
    ledger = list(losses.observe(lines, seat, finish, prices, ships))
    for line in lines:
        if ".death unit=citizen " not in line:
            continue
        event = losses.panel.audit.bank.TRACE.match(line)
        if event and int(event[1]) <= finish:
            ms, player, msg = int(event[1]), int(event[2]), event[3]
            if (f" killer={3-player}:" in msg and not losses.panel.audit.LOG.off_map_citizen(msg)
                    and (death := losses.exchange.DEATH.match(msg)) and death[1] == "citizen"):
                ledger.append((ms, seat == player, Counter(workers_lost=1)))
    for own, prefix in ((True, ""), (False, "enemy_")):
        total = Counter()
        for _, side, counts in ledger:
            if side == own:
                total.update(counts)
        losses.check(total, score, prefix)
        if total["workers_lost"] != int(score[prefix+"land_combat_deaths"]):
            raise ValueError("different worker losses")
    return [(ms, side, c) for ms, side, c in ledger if ms >= start]


def window(entries, until):
    sides = {True: Counter(), False: Counter()}
    for ms, own, counts in entries:
        if ms <= until:
            sides[own].update(counts)
    result = {prefix+k: sides[side][k] for side, prefix in ((True, ""), (False, "enemy_")) for k in WATCH}
    return dict(result, exchange=result["enemy_military"]-result["military"])


def checked_pairs(root, seed, seat, at, a, b, counts, *, decision="march"):
    """The same command on the same update must change in every repeat."""
    pairs = rolls.load_pairs(root, seed, seat, at, a, b, counts, 12000, decision=decision)
    initial = None
    for n, pair in pairs.items():
        runs = [run for _, run, _ in pair]
        scores = rolls.cf.opening_rows(runs)
        rolls.first_change(scores[1], b, at)
        order = difference(tuple(rolls.turn_orders(runs, at)), decision=decision)
        if initial is not None and initial != order:
            raise ValueError("the draws changed the decision itself")
        initial = order
        for score, source in zip(scores, (a, b), strict=True):
            if not n and any(str(score[k]) != source[k] for k in support.FINAL):
                raise ValueError("different anchor outcome")
        yield n, pair, scores, order


def history_key(folder, seat, at, draws):
    """Keep both the played game and the full log apart from the verified draw receipt."""
    value = ",".join(map(str, draws))
    markers = tuple(f"EE-AI {at} p{seat} {phase} next.print classic_lua decision.roll draws={value} ".encode()
                    for phase in ("next", "-"))
    log, events = hashlib.sha256(), hashlib.sha256()
    receipts = 0
    with (folder/"game.log").open("rb") as lines:
        for line in lines:
            if draws and line.startswith(markers):
                receipts += 1
            else:
                log.update(line)
                # The AI can reconsider a target on a different turn,
                # yet issue identical orders for the rest of the game.
                if b" next.print " not in line:
                    events.update(line)
    if receipts != int(bool(draws)):
        raise ValueError(f"wrong number of draw receipts in {folder}")
    played = (events.digest(), hashlib.sha256((folder/"ticks").read_bytes()).digest(),
              hashlib.sha256((folder/"economy.csv").read_bytes()).digest())
    return played, log.digest()


def history_row(seen, seed, seat, at, n, pair):
    """Track individual arms as well as pairs. A shared control alone is not a duplicate pair."""
    keys, logs = zip(*(history_key(run.path, seat, at, values) for _, run, values in pair), strict=True)
    return dict(seed=seed, seat=seat, order_ms=at, baseline=pair[0][0], trial=pair[1][0], count=n,
                first_control=seen[0].setdefault(keys[0], n), first_trial=seen[1].setdefault(keys[1], n),
                first_pair=seen[2].setdefault(keys, n), first_with_prints=seen[3].setdefault((keys, logs), n))


def measure(root, seed, seat, at, a, b, counts, periods=(120, 300, 900, 1800), *, decision="march",
            histories=None):
    prices = losses.exchange.prices()
    ships = losses.classes(losses.exchange.TREE.with_name("dbobjects.csv"))
    seen = {}, {}, {}, {}
    for n, pair, scores, order in checked_pairs(root, seed, seat, at, a, b, counts, decision=decision):
        if histories is not None:
            histories.append(history_row(seen, seed, seat, at, n, pair))
        ledgers = []
        for (_, run, _), score in zip(pair, scores, strict=True):
            lines = (run.path / "game.log").read_text().splitlines()
            ledgers.append(costs(lines, seat, at, score, prices, ships))
        stop = min(int(s["sample_ms"]) for s in scores)
        for seconds in periods:
            until = at+1000*seconds
            if until > stop:
                continue
            clock = None
            for (arm, run, draws), score, ledger in zip(pair, scores, ledgers, strict=True):
                town = support.economy(run, at, until)
                sample = town["before_ms"], town["after_ms"]
                if clock and clock != sample:
                    raise ValueError("different samples")
                clock = sample
                yield dict(seed=seed, seat=seat, count=n, draws="/".join(map(str, draws)), policy=arm,
                           order_ms=at, seconds=seconds, **order, **window(ledger, until), **town,
                           **{"final_"+k: score[k] for k in support.FINAL})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="path prefix before seat number")
    parser.add_argument("tables", nargs="+", type=Path)
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--prepare", type=Path)
    output.add_argument("--histories", type=Path, help="write the first draw count giving each complete history")
    parser.add_argument("--policies", nargs=2, default=["home", "sightNow"], metavar=("BASE", "TRIAL"))
    parser.add_argument("--decision", choices=("march", "screen", "retarget", "redirect", "flee", "rally", *WORKER_ORDERS), default="march")
    args = parser.parse_args()
    counts = args.counts
    if counts[0] != 0 or len(set(counts)) != len(counts) or any(n not in range(11) for n in counts):
        parser.error("start with zero and use distinct counts up to ten")
    rows, games = [], []
    histories = [] if args.histories else None
    for table in args.tables:
        with table.open(newline="") as f:
            games.extend(csv.DictReader(f))
    for seed, seat, at, a, b in rolls.cases(games, set()):
        if [a["policy"], b["policy"]] != args.policies:
            raise ValueError("unexpected policies for this comparison")
        root = Path(f"{args.root}{seat}")
        if args.prepare:
            rolls.prepare(args.prepare, rolls.plan(root, seed, seat, at, a, b, counts, 12000, decision=args.decision))
        else:
            rows.extend(measure(root, seed, seat, at, a, b, counts, decision=args.decision, histories=histories))
    if not args.prepare:
        if not rows:
            parser.error("no decisions with follow-up")
        if histories:
            with args.histories.open("w", newline="") as f:
                writer = csv.DictWriter(f, list(histories[0]), lineterminator="\n")
                writer.writeheader()
                writer.writerows(histories)
        writer = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
