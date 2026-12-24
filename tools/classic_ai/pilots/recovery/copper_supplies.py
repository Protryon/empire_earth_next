"""Common-clock resource, field and construction checks for the Classic roll comparisons."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fields as fields
import copper_panel as panel
import matched_spending

LOG = panel.audit.LOG
HH = ("seed", "seat", "offset", "policy", "sample_ms")
RES = ("food", "wood", "stone", "gold", "iron")
AXE = 3061


def measure(lines, seat, end, *, crews=False):
    """Count each actual deposit and each snapshot once. Field reports may start later."""
    stock = Counter()
    by_age = {}
    plots = Counter()
    paid = None
    last = -1
    field_time = -1
    losses, paused = [], []
    for line in lines:
        if f" p{seat} " not in line:
            continue
        if line.startswith("EE-GAME "):
            _, ms, who, action, body = line.split(maxsplit=4)
            ms = int(ms)
            if who != f"p{seat}" or ms > end:
                continue
            if action == "fields":
                match = fields.FIELD.fullmatch(line.strip())
                if not match or ms <= field_time:
                    raise ValueError("invalid field report")
                field_time = ms
                _, _, *counts = map(int, match.groups())
                if counts[-1] > counts[1]:
                    raise ValueError("staffed fields exceed finished fields")
                plots["samples"] += 1
                for name, value in zip(("granaries", "finished", "unfinished", "staffed"), counts, strict=True):
                    plots[name] += value
                    plots["peak_"+name] = max(plots["peak_"+name], value)
            if action != "sample":
                continue
            if ms <= last:
                raise ValueError("duplicate or unordered economy sample")
            last = ms
            report = LOG.kv(body)
            phase = int(report["epoch"])
            if phase < 2 or int(report["citizens"]) < 15:
                continue
            row = by_age.setdefault(phase, Counter())
            food, wood, *_ = LOG.five(report["stock"])
            cutters = LOG.five(report["gather"])[1]
            row["samples"] += 1
            row["cutters"] += cutters
            row["under_100"] += wood < 100
            row["under_200"] += wood < 200
            row["wood_rich"] += wood >= 1000
            row["food_rich"] += food >= 1000
            row["paid_axe"] += paid is not None
            row["pressure"] += wood < 100 and cutters >= 10 and paid is None
            row["budget"] += wood >= 200 and food >= 250 and cutters >= 16 and paid is None
            if crews:
                large = cutters >= 16
                row["crew_samples"] += large
                row["crew_under_100"] += large and wood < 100
                row["crew_after"] += large and paid is not None
                row["crew_after_under_100"] += large and paid is not None and wood < 100
        elif line.startswith("EE-AI "):
            if not any(key in line for key in (" - deposit ", "next.cmd research ", "classic_lua field.")):
                continue
            _, ms, who, body = line.split(maxsplit=3)
            ms = int(ms)
            if who != f"p{seat}" or ms > end:
                continue
            data = LOG.kv(body)
            if body.startswith("- deposit "):
                if last == end:
                    continue
                kind = int(data["res"])
                amount = int(data["amount"])
                if not 2 <= kind <= 6 or amount < 0 or int(data["t"]) != ms:
                    raise ValueError("invalid resource receipt")
                stock[RES[kind-2]] += amount
            elif body.startswith("next next.cmd research ") and data["result"] == "ok" and int(data["a"]) == AXE:
                if paid is not None:
                    raise ValueError("duplicate axe payment")
                paid = ms
            elif body.startswith(("- next.print classic_lua field.loss ", "next next.print classic_lua field.loss ")):
                if not 0 <= ms-int(data["sent"]) <= 120_000:
                    raise ValueError("warning outside the builder window")
                losses.append((ms, int(data["site"])))
            elif body.startswith("next next.print classic_lua field.pause "):
                source = int(data["source"])
                until = int(data["until_ms"])
                if ms >= until or (until-120_000, source) not in losses:
                    raise ValueError("pause without a live warning")
                paused.append((ms, int(data["site"]), source))
    if last != end:
        raise ValueError("missing common sample")
    totals = {key: stock[key] for key in RES}
    for name in ("samples", "granaries", "finished", "unfinished", "staffed",
                 "peak_granaries", "peak_finished", "peak_unfinished", "peak_staffed"):
        totals["fields_"+name] = plots[name]
    totals.update(axe_ms=paid, alerts=len(losses), pauses=len(paused),
                  first_pause_ms=paused[0][0] if paused else None,
                  neighboring=sum(p != q for _, p, q in paused), paused_sites=len({p for _, p, _ in paused}))
    return totals, by_age


def folder_for(root, row, second):
    bank = second if second is not None and int(row["seat"]) == 2 else root
    return bank/f"rng{row['policy']}{int(row['offset']):02d}"/row["seed"]


def payments(root, rows, second=None):
    """Use identical payment intervals for every policy and offset in the seat."""
    clocks = {}
    seen = set()
    for row in rows:
        folder = folder_for(root, row, second)
        if folder in seen:
            raise ValueError(f"duplicate match in {folder}")
        seen.add(folder)
        end = int(row["sample_ms"])
        clock, costs = matched_spending.spending(LOG.path_lines(folder/"game.log"), int(row["seat"]), end,
                                                 breakdown=True)
        key = row["seed"], row["seat"]
        if clocks.setdefault(key, (end, clock)) != (end, clock):
            raise ValueError(f"spending clocks differ on {key}")
        yield {k: row[k] for k in HH} | costs


def check(root, rows, second=None, *, crews=False):
    for row in rows:
        folder = folder_for(root, row, second)
        summary, ages = measure(LOG.path_lines(folder/"game.log"), int(row["seat"]), int(row["sample_ms"]),
                                crews=crews)
        if (int(row["deposited"]) != sum(summary[k] for k in RES) or
                any(int(row["deposited_"+key]) != summary[key] for key in ("gold", "iron"))):
            raise ValueError(f"receipts do not match on {folder}")
        prefix = {k: row[k] for k in HH}
        yield prefix | summary, [prefix | dict(epoch=k, **counts) for k, counts in sorted(ages.items())]


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("folder", type=Path)
    p.add_argument("--second", type=Path, help="separate game directory for seat two")
    p.add_argument("--payments", action="store_true", help="also check spending periods and split costs by resource")
    p.add_argument("--crews", action="store_true", help="split low wood samples at 16 cutters and Hand Axe payment")
    args = p.parse_args()
    goods, ages = [], []
    games = list(panel.stats.read([args.folder/"games.csv"]))
    for item, samples in check(args.root, games, args.second, crews=args.crews):
        goods.append(item)
        ages.extend(samples)
    panel.write(args.folder/"supplies.csv", goods)
    panel.write(args.folder/"wood.csv", ages)
    if args.payments:
        panel.write(args.folder/"payments.csv", list(payments(args.root, games, args.second)))
