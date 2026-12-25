"""Trace the opening of Copper on the best and worst rolls of each development map."""
import argparse
from collections import Counter, defaultdict
from pathlib import Path
import re
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import training_receipt
import copper_panel as panel
import copper_fishing as fish
import copper_orders as orders
import copper_temple as temple

# Paid units, by ID in dbtechtree.csv. Count the two types of Bowman together
# and retain a separate column for the civilization-specific flaming variant.
TROOPS = orders.TROOPS
BUYS = {1074: "citizen", **TROOPS}
MARKS = (5, 10, 20, 30)
OFFSETS = (0, 1, 5, 10)


def history(lines, seat, begin, end):
    """Retain successful orders and actual group departures. Count units in batch orders."""
    actions = []
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, player, body = line.split(" ", 3)
        ms = int(ms)
        if not begin <= ms <= end or player != f"p{seat}":
            continue
        if body.startswith("- deposit "):
            kind = re.match(r"- deposit unit=(\d+) cls=(\d+) ", body)
            if not kind:
                raise ValueError("missing unit on a deposit")
            if fish.fishing_deposit(kind[2]):
                dep = orders.DEPOSIT.match(body)
                if not dep or dep[1] != "2":
                    raise ValueError("unexpected fishing delivery")
                actions.append((ms, "fish", int(dep[2]), int(kind[1])))
        elif fish.lost_boat(body):
            actions.append((ms, "boats_lost", 1, None))
        elif body.startswith("next next.cmd train "):
            match = orders.TRAIN.match(body)
            if not match:
                raise ValueError("invalid training receipt")
            if match[4] != "ok":
                if match[5] == "cannot_afford" and int(match[2]) in TROOPS:
                    actions.append((ms, TROOPS[int(match[2])]+"_refused", 1, None))
                continue
            n, tech, batch = map(int, match.groups()[:3])
            producer = int(panel.audit.LOG.kv(body)["first"])
            training_receipt.accepted(n, batch)
            if producer <= 0:
                raise ValueError("missing producer or inconsistent quantity")
            if tech in BUYS:
                actions.append((ms, BUYS[tech], n, producer))
            elif fish.fishing_order(tech):
                actions.append((ms, "fisher", n, producer))
            if tech == 3019:
                actions.append((ms, "flaming", n, producer))
        elif temple.BRONZE.match(body):
            actions.append((ms, "advance", 1, None))
        elif body.startswith("next next.print classic_lua army."):
            event = body.split()[3]
            fields = panel.audit.LOG.kv(body)
            if event in ("army.raid", "army.push") and body.split()[4].startswith("sent="):
                actions.append((ms, event[5:], int(fields["sent"]), None))
            elif event == "army.raid" and " done " in body and ms-int(fields["ms"]) >= begin:
                actions.append((ms, "return", int(fields["back"]), None))
                if fields.get("why") == "fled":
                    actions.append((ms, "flight", 1, None))
    if actions != sorted(actions, key=lambda a: a[0]):
        raise ValueError("unordered Classic history")
    return actions


def counts(actions, cutoff):
    """Orders up to a sample. A busy producer need not have an equally long queue."""
    paid = Counter()
    events = Counter()
    delivered = set()
    by_producer = defaultdict(list)
    bronze = None
    for ms, kind, quantity, producer in actions:
        if ms > cutoff:
            break
        if kind == "advance":
            bronze = bronze or ms
        if kind == "fish":
            delivered.add(producer)
        events[kind] += 1
        paid[kind] += quantity
        if kind in TROOPS.values():
            by_producer[producer].append((ms, quantity))
    largest = 0
    for line in by_producer.values():
        first = volume = 0
        for ms, count in line:
            volume += count
            while line[first][0] <= ms - 120_000:
                volume -= line[first][1]
                first += 1
            largest = max(largest, volume)
    return dict(**{k: paid[k] for k in dict.fromkeys(BUYS.values())},
                **{k+"_refused": events[k+"_refused"] for k in dict.fromkeys(TROOPS.values())},
                flaming=paid["flaming"], largest_2m=largest, fisher=paid["fisher"], fish=paid["fish"],
                boats_lost=paid["boats_lost"], delivered=len(delivered),
                raids=events["raid"], raiders=paid["raid"], pushes=events["push"],
                push_units=paid["push"], flights=events["flight"], returned=paid["return"],
                bronze_paid_ms=bronze)


def checkpoints(run, end):
    """Keep exact elapsed windows for events and the last regular report for population and stock."""
    series = run.game[2]
    own, other = series[run.seat], series[3-run.seat]
    actions = history(panel.audit.LOG.path_lines(run.path/"game.log"), run.seat, run.roll_ms, end)
    start = max(i for i in own if own[i]["ms"] <= run.roll_ms)
    for minutes in MARKS:
        target = run.roll_ms+minutes*60_000
        if target > end:
            continue
        ix = max(i for i in own if own[i]["ms"] <= target)
        at = own[ix]["ms"]
        if at != other[ix]["ms"] or target-at > 30_100:
            raise ValueError("misaligned sample")
        out = dict(minutes=minutes, sample_ms=at, **counts(actions, target-1))
        for side, prefix in ((own, ""), (other, "enemy_")):
            for k in ("workers", "army", "strength", "towers", "boats", "buildings",
                      "gather_gold", "gather_iron", "stock_wood", "stock_food"):
                out[prefix+k] = side[ix][k]
            for k in ("food", "wood", "gold", "iron", "gathered", "lost_army", "lost_citizens"):
                out[prefix+k] = side[ix][k]-side[start][k]
        yield out


def rank(rows):
    """Select tails on one map using that map's shared cutoff across the whole panel."""
    if sorted(int(r["offset"]) for r in rows) != list(OFFSETS):
        raise ValueError("need each of the four offsets exactly once")
    if len({(r["seed"], r["seat"], r["sample_ms"], r["roll_ms"]) for r in rows}) != 1:
        raise ValueError("different clocks or players within a map")
    values = [int(r["deposit_net_advantage"]) for r in rows]
    return ["tied" if min(values) == max(values) else
            "best" if v == max(values) else "worst" if v == min(values) else "middle"
            for v in values]


def trace(root, table):
    by_seed = defaultdict(list)
    for row in panel.stats.read([table]):
        if row["policy"] == "home":
            by_seed[int(row["seed"])].append(row)
    seen = {}
    for seed, rows in sorted(by_seed.items()):
        for row, position in zip(rows, rank(rows), strict=True):
            offset = int(row["offset"])
            run = panel.audit.load(root, seed, "home", [], offset, seen, keep_openings=True)
            end = int(row["sample_ms"])
            if run.seat != int(row["seat"]) or str(run.roll_ms or "") != row["roll_ms"]:
                raise ValueError("wrong orientation or intervention time")
            score = panel.audit.position(run, end//30_000)
            for key in ("sample_ms", "deposit_net_advantage", "workers", "army", "land_combat_deaths"):
                if str(score[key]) != row[key]:
                    raise ValueError(f"wrong panel score for {run.path} on {key}")
            key = dict(seed=seed, seat=run.seat, offset=offset, rank=position, roll_ms=run.roll_ms,
                       final_sample_ms=end, final_score=score["deposit_net_advantage"])
            if run.roll_ms is None:
                yield dict(**key, minutes=None)
                continue
            for checkpoint in checkpoints(run, end):
                yield key | checkpoint


def summarize(rows):
    """Average any tied tails within each map, then give the maps equal weight."""
    groups = defaultdict(lambda: defaultdict(list))
    for row in rows:
        if row["minutes"] and row["rank"] in ("best", "worst"):
            groups[row["minutes"], row["seed"]][row["rank"]].append(row)
    for mark in MARKS:
        maps = [v for (m, _), v in groups.items() if m == mark]
        if not maps:
            continue
        if any(set(m) != {"best", "worst"} for m in maps):
            raise ValueError("incomplete comparison of tails")
        for key in maps[0]["best"][0]:
            if key in ("rank", "seed", "seat", "offset", "minutes", "final_score") or key.endswith("_ms"):
                continue
            values = {s: [fmean(r[key] for r in m[s]) for m in maps] for s in ("best", "worst")}
            delta = [a-b for a, b in zip(values["best"], values["worst"], strict=True)]
            yield dict(minutes=mark, metric=key, maps=len(delta),
                       best=round(fmean(values["best"]), 3), worst=round(fmean(values["worst"]), 3),
                       difference=round(fmean(delta), 3), higher=sum(v > 0 for v in delta),
                       lower=sum(v < 0 for v in delta), tied=sum(v == 0 for v in delta))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("games", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--summary", type=Path)
    args = parser.parse_args()
    rows = list(trace(args.root, args.games))
    panel.write(args.output, rows)
    if args.summary:
        panel.write(args.summary, list(summarize(rows)))
