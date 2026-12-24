"""Trace training allowances through actual payments for an age and its arrival."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import budget_orders
import copper_casualties as losses
import copper_confirm as confirm
import copper_orders
import income_windows

panel = confirm.panel
MESSAGES = ("budget.target", "budget.offer")
AGES = ("copper", "bronze", "dark", "middle", "renaissance")
KEYS = ("seed", "seat", "policy", "offset")


def periods(lines, seat, names):
    """Count repeated attempts after producer loss within the same age, including unpaid ones."""
    requested = {}
    seen = set()
    for r in income_windows.observations(lines, seat):
        n = r["epoch"]
        attempt = n, r["order_ms"]
        if attempt in seen:  # Multiple price samples during the same attempt.
            continue
        seen.add(attempt)
        period = requested.setdefault(n, dict(age=n, order_ms=r["order_ms"], attempts=0,
                                             payments=0, first_paid_ms=None, paid_ms=None))
        period["attempts"] += 1
        if r["paid_ms"] is not None:
            period["payments"] += 1
            period["first_paid_ms"] = period["first_paid_ms"] or r["paid_ms"]
            period["paid_ms"] = r["paid_ms"]
    for receipts in budget_orders.purchases(lines, seat, names):
        n = receipts["from_epoch"] + 1
        if n not in requested or receipts["first_ms"] < requested[n]["order_ms"]:
            raise ValueError(f"allowance outside request to age {n}")
        r = requested[n]
        if r["paid_ms"] != receipts["paid_ms"] or "targets" in r:
            raise ValueError(f"inconsistent payment for {n}")
        r.update(receipts)
    return list(requested.values())


def overlap(games, seat, start, stop):
    """Both histories must cover the decision and the same complete samples afterward."""
    slots = []
    for history in games:
        clock = history[seat]
        candidates = [(i, s["ms"]) for i, s in clock.items() if s["ms"] < start]
        after = [(i, s["ms"]) for i, s in clock.items() if start <= s["ms"] <= stop]
        if not candidates or not after:
            return None
        slots.append((max(candidates), max(after)))
    if len(slots) != 2 or slots[0] != slots[1]:
        raise ValueError("different sample clocks")
    return slots[0][0][0], slots[0][1][0]


def training(lines, seat, start, stop, names):
    """Count all successful orders on the same clock. An allowance can replace a later order."""
    counts = Counter()
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.cmd train " not in line:
            continue
        _, time, _, body = line.split(" ", 3)
        if not start <= int(time) < stop:
            continue
        event = copper_orders.TRAIN.match(body)
        if not event:
            raise ValueError("malformed training receipt")
        n, tech, batch, result, _ = event.groups()
        if result == "ok":
            if n != batch or int(n) <= 0:
                raise ValueError("incorrect training batch")
            counts[names[tech]] += int(n)
    citizens = counts["citizen"] + counts["female_citizen"]
    return dict(hired=citizens, other_orders=sum(counts.values())-citizens)


def effects(pair, lines, start, stop):
    """Compare through the control's payment or a ten-minute limit, whichever comes first."""
    seat = pair[0].seat
    if pair[1].seat != seat:
        raise ValueError("different seats")
    clocks = [g.game[2] for g in pair]
    limits = overlap(clocks, seat, start, stop)
    if not limits:
        return
    begin, end = limits
    for g, series, stream in zip(pair, clocks, lines, strict=True):
        a, b = series[seat][begin], series[seat][end]
        result = dict(sample_ms=b["ms"], span_ms=b["ms"]-start,
                      army=b["army"], workers=b["workers"], working=b["working"],
                      lost_army=b["lost_army"]-a["lost_army"], lost_buildings=b["lost_buildings"]-a["lost_buildings"])
        deposits = Counter()
        for line in stream:
            if " - deposit " not in line:
                continue
            event = losses.worker_orders.EVENT.match(line)
            if event and event[4] == "deposit" and start <= int(event[1]) <= b["ms"]:
                who = int(event[2])
                fields = losses.LOG.kv(line)
                deposits[who, int(fields["res"])] += int(fields["amount"])
        for i, prefix in ((seat, ""), (3-seat, "enemy_")):
            result[prefix+"dead"] = sum(d[0] >= start for d in losses.deaths(stream, i, b["ms"]))
            result[prefix+"deposits"] = sum(deposits[i, r] for r in range(2, 7))
            result[prefix+"metals"] = deposits[i, 5]+deposits[i, 6]
        yield dict(policy=g.arm, **result)


def wait_at_payment(stream, seat, left, right, first, base):
    """Compare both balances just before either side first pays for this advance."""
    payments = [r["first_paid_ms"] for r in (first, base) if r["first_paid_ms"] is not None]
    if not payments:
        return
    end = min(payments)
    if end > min(max(s["ms"] for s in clock.values()) for clock in (left, right)):
        return
    samples = []
    for series in (left, right):
        sample = max((s for s in series.values() if s["ms"] < end), key=lambda s: s["ms"])
        if sample["epoch"] != first["age"] - 1:
            raise ValueError("different ages before payment")
        samples.append(sample)
    if samples[0]["ms"] != samples[1]["ms"]:
        raise ValueError("different samples before first payment")
    for line in stream:
        if f" p{seat} next next.print classic_lua budget.target " not in line:
            continue
        fields = losses.LOG.kv(line)
        if int(fields["from"]) + 1 != first["age"]:
            continue
        prices = dict(zip(budget_orders.KINDS, map(int, fields["cost"].split("/")), strict=True))
        for sample in samples:
            before = dict(before_payment_ms=sample["ms"], first_slow=fields["slow"])
            for kind, cost in prices.items():
                # Positive gaps indicate unfinished saving.
                before["short_"+kind] = cost - sample["stock_"+kind]
                before["crew_"+kind] = sample["gather_"+kind]
            yield before
        return
    raise ValueError("no forecast for the first purchase")


def analyze(root, seeds, arm, offsets, out):
    if arm == "home" or not arm.isalpha() or len(set(seeds)) != len(seeds):
        raise ValueError("invalid policy or duplicate map")
    if len(set(offsets)) != len(offsets) or 0 not in offsets or not set(offsets) <= set(confirm.OFFSETS):
        raise ValueError("invalid offsets")
    names = budget_orders.priority.units()
    bills, windows, games, seen = [], [], [], {}
    costs = confirm.battles.exchange.prices()
    ships = confirm.battles.classes(confirm.battles.exchange.TREE.with_name("dbobjects.csv"))
    for n in seeds:
        runs = [panel.audit.load(root, n, policy, changes, off, seen, keep_openings=True)
                for policy, changes in (("home", ()), (arm, ("units.lua",))) for off in offsets]
        if any(g.seconds != 9000 or g.seat != (2 if n == 1323416794 else 1+n%4//2) for g in runs):
            raise ValueError("unexpected seat or time limit")
        rows, extra = panel.score(runs, "home", observation=MESSAGES)
        if extra:
            raise ValueError("unexpected replacement clock")
        games.extend(rows)
        for k, off in enumerate(offsets):
            timelines, reports = [], []
            indices = k, k+len(offsets)
            for j in indices:
                g, r = runs[j], rows[j]
                lines = list(losses.LOG.path_lines(g.path/"game.log"))
                timelines.append(lines)
                r.update(confirm.military(lines, r, costs, ships))
                r.update(confirm.structures.breakdown(lines, r, completed=True, both=True))
                epochs = g.game[3][g.seat]
                for age, label in enumerate(AGES, 2):
                    r["got_"+label+"_ms"] = epochs.get(age)
                report = periods(lines, g.seat, names)
                reports.append(report)
                for period in report:
                    bills.append({key: r[key] for key in KEYS} | period | {"arrived_ms": epochs.get(period["age"])})
            row = rows[indices[1]]
            start = row.get("order_ms")
            if not start:
                continue
            before = {b["age"]: b for b in reports[0]}
            first = next((b for b in reports[1] if b.get("offers")), None)
            if (not first or first["age"] not in before or first["first_ms"] > start
                    or before[first["age"]]["order_ms"] != first["order_ms"]):
                raise ValueError(f"unexplained first command {n}, {off}")
            base = before[first["age"]]
            snapshots = wait_at_payment(timelines[1], row["seat"],
                                        *(runs[j].game[2][row["seat"]] for j in indices), first, base)
            for j, snapshot in zip(indices, snapshots):
                rows[j].update(check_age=first["age"], **snapshot)
            limit = min(base["first_paid_ms"] or row["sample_ms"], row["sample_ms"])
            stop = min(start+600000, limit)
            if stop <= start:
                continue
            for i, change in enumerate(effects([runs[j] for j in indices], timelines, start, stop)):
                hires = training(timelines[i], row["seat"], base["order_ms"], limit, names)
                windows.append(dict(seed=n, seat=row["seat"], offset=off, start_ms=start, age=first["age"],
                                    training_from_ms=base["order_ms"], training_to_ms=limit, **hires, **change))
    out.mkdir(parents=True, exist_ok=True)
    panel.write(out/"games.csv", games)
    panel.write(out/"bills.csv", bills, [*KEYS, "age"])
    panel.write(out/"windows.csv", windows, [*KEYS, "age"])
    print(len(games), "games", len(bills), "requests", len(windows)//2, "matched periods")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("policy")
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--offsets", nargs="+", type=int, default=[0, 5])
    args = parser.parse_args()
    analyze(args.root, args.seeds, args.policy, args.offsets, args.output)
