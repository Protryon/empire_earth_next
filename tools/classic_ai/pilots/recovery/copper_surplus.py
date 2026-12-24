"""What if plentiful food is cheaper on both sides of the income and loss ledger?"""
import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
from functools import cache
from pathlib import Path
from statistics import mean, median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_loss_value as value

bank = value.panel.audit.bank
KINDS = ("worker", "military", "support")
GATES = ("flow", "stock")


@cache
def food_prices():
    return bank.exchange.prices(components=(2,))


def records(lines, row, seat, end):
    """Count live credits through each player's sample, and losses through the matched clock."""
    costs, portions = value.list_prices(), food_prices()
    totals = {1: Counter(), 2: Counter()}
    events = {1: [], 2: []}
    finished = set()
    for line in lines:
        if line.startswith(f"EE-GAME {end} p"):
            _, _, owner, action, *_ = line.split(maxsplit=4)
            if action == "sample" and owner in ("p1", "p2"):
                finished.add(int(owner[1]))
        if " - deposit " not in line and ".death unit=" not in line:
            continue
        match = bank.TRACE.match(line)
        if not match or int(match[1]) > end:
            continue
        ms, player, msg = int(match[1]), int(match[2]), match[3]
        side = totals[player]
        if msg.startswith("- deposit ") and player not in finished:
            fields = value.food.LOG.kv(msg)
            amount, resource = int(fields["amount"]), int(fields["res"])
            if not 2 <= resource <= 6 or amount < 0 or int(fields["t"]) != ms:
                raise ValueError("invalid receipt")
            side["deposited"] += amount
            if resource == 2:
                side["food"] += amount
                events[player].append((ms, "delivered", amount))
        elif death := bank.exchange.DEATH.match(msg):
            name = death[1]
            if name == "pathpoint":
                continue
            loss = Counter()
            bank.exchange.charge(loss, name, costs)
            side.update(loss)
            portion = portions.get(name)
            if portion is None or not 0 <= portion <= costs[name]:
                raise ValueError(f"bad food component for {name}")
            if portion:
                events[player].append((ms, next(iter(loss)), portion))
    if finished != {1, 2}:
        raise ValueError("missing end sample")
    for player, prefix in ((seat, ""), (3-seat, "enemy_")):
        side = totals[player]
        for kind in KINDS:
            key = prefix + kind + "_cost"
            if (kind != "support" or key in row) and int(row[key]) != side[kind]:
                raise ValueError(f"{key} mismatch")
        if int(row[prefix+"deposited"]) != side["deposited"]:
            raise ValueError("delivery mismatch")
        if prefix+"deposited_food" in row and int(row[prefix+"deposited_food"]) != side["food"]:
            raise ValueError("food mismatch")
        side["net"] = side["deposited"] - sum(side[k] for k in KINDS)
    balance = bank.exchange.balance(totals[seat], totals[3-seat])
    if (balance["net_advantage"] != int(row["deposit_net_advantage"]) or
            balance["military_exchange"] != int(row["military_exchange"])):
        raise ValueError("exchange mismatch")
    return dict(own=events[seat], enemy=events[3-seat])


def eligible(a, b, side, *, income_only=False):
    """Hold each player's price schedule fixed within a pair. Keep the opening at full value."""
    left, right = a[side][2], b[side][2]
    times = [s["ms"] for s in left]
    if times != [s["ms"] for s in right]:
        raise ValueError("different sample clocks")
    def qualifies(sample):
        if income_only:
            return sample["age"] >= 2 and sample["per_minute"] >= 3
        return sample["rich"]

    gates = []
    for x, y in zip(left, right, strict=True):
        flow = qualifies(x) and qualifies(y)
        gates.append(2 if flow and x["cash"] and y["cash"] else int(flow))
    for game in (a, b):
        values = Counter()
        for ms, kind, amount in game["events"][side]:
            i = bisect_left(times, ms)-1
            if i >= 0:
                for gate in GATES[:gates[i]]:
                    values[gate+"_"+kind] += amount
        yield values


def compare(label, key, games, base, trial, *, income_only=False):
    row = value.contrast(label, key, games, base, trial)
    for side in value.SIDES:
        left, right = eligible(games[base], games[trial], side, income_only=income_only)
        for gate in GATES:
            for kind in ("delivered", *KINDS):
                k = gate+"_"+kind
                row[side+"_"+k] = right[k]-left[k]
    return row


def reprice(row):
    """Removing a receipt hurts the recipient. Removing a replacement charge helps them."""
    base = row["deposit_net_advantage"]
    yield "normal", base
    yield "victims", value.corrected(row)["both"]
    for gate in GATES:
        def margin(kind):
            return row["own_"+gate+"_"+kind] - row["enemy_"+gate+"_"+kind]
        correction = sum(map(margin, KINDS)) - margin("delivered")
        yield gate+"_half", base+correction/2
        yield gate+"_free", base+correction


def summaries(rows):
    # Reuse the blocked design checks from the citizen-only analysis.
    list(value.summarize(rows))
    maps = defaultdict(lambda: defaultdict(list))
    for r in rows:
        for method, score in reprice(r):
            maps[method][r["seed"]].append(score)
    for method, seeds in maps.items():
        values = [mean(v) for v in seeds.values()]
        omitted = [(sum(values)-x)/(len(values)-1) for x in values] if len(values) > 1 else []
        pairs = [x for v in seeds.values() for x in v]
        yield dict(method=method, maps=len(seeds), pairs=len(rows),
                   mean=round(mean(values), 4), median_map=round(median(values), 4),
                   median_pair=round(median(pairs), 4),
                   above=sum(v > 0 for v in values), below=sum(v < 0 for v in values),
                   positive=sum(x > 0 for x in pairs), negative=sum(x < 0 for x in pairs),
                   low=round(min(omitted), 4) if omitted else None, high=round(max(omitted), 4) if omitted else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--income-only", action="store_true",
                        help="drop only the staffed plot minimum in the flow and stock price schedules")
    parser.add_argument("--second", type=Path, help="separate game directory for seat two in a mirrored study")
    parser.add_argument("--study", action="append", nargs=5, required=True,
                        metavar=("NAME", "ROOT", "GAMES", "BASE", "ORIGINAL"))
    args = parser.parse_args()
    labels = set()
    pairs, results = [], []
    for label, source, path, base, original in args.study:
        if label in labels:
            raise ValueError(f"duplicate study {label}")
        labels.add(label)
        arms = defaultdict(list)
        groups = value.observe(Path(source), Path(path), None if original == "-" else original, annotate=records,
                               second=args.second)
        for key, games in groups:
            if base not in games:
                raise ValueError(f"missing reference {base} in {label}")
            for arm in sorted(games):
                if arm != base:
                    arms[arm].append(compare(label, key, games, base, arm, income_only=args.income_only))
        for arm, rows in arms.items():
            pairs.extend(rows)
            results.extend(dict(study=label, base=base, policy=arm) | r for r in summaries(rows))
        print(label, len(pairs), flush=True)
    args.out.mkdir(parents=True, exist_ok=True)
    value.panel.write(args.out/"pairs.csv", pairs)
    value.panel.write(args.out/"results.csv", results)


if __name__ == "__main__":
    main()
