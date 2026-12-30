"""Show actual gathering, desired jobs, field availability and mineral sites in a playtest."""
import argparse
import csv
from itertools import groupby
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

SAMPLE_MS = 30_000
RESOURCES = ("food", "wood", "stone", "gold", "iron")
JOBS = ("patches", "fields", "hunt", "wood", "boats", "spare", "ceiling", "land_target")
TRAIN = ("sites", "free", "food", "price", "room", "enabled", "training", "pending", "due", "paid", "alert")
PLOTS = ("staffed", "free", "recent", "enemy", "unfinished", "open", "hit", "unsafe", "spare")
TIMELINE = (["sample_ms", "epoch", "citizens", "boats", "army"]
            + [f"{key}_{kind}" for key in ("gather", "stock", "got") for kind in RESOURCES]
            + ["fields_ms", "granaries", "built", "staffed", "unfinished", "demand_ms", "pool", "unallocated"]
            + ["want_" + kind for kind in RESOURCES]
            + ["vacant", "granary", "check_ms"] + ["check_" + key for key in PLOTS]
            + ["jobs_ms"] + ["jobs_" + key for key in JOBS]
            + ["train_ms"] + ["train_" + key for key in TRAIN] + ["train_why"]
            + [f"{ore}_{key}" for ore in ("gold", "iron", "stone") for key in ("ms", "omitted", "open")])
EVENT = re.compile(r"EE-(?:GAME|AI) (\d+) p(\d+) (?:\S+ next\.print classic_lua )?"
                   r"(sample|fields|granary|demand|labor\.jobs|labor\.train|supply\.fields|supply\.mines|supply\.plots|supply\.guards) (.*)")
STORE_EVENT = re.compile(r"EE-(?:GAME|AI) (\d+) p(\d+) (?:\S+ )?"
                         r"(next\.print classic_lua granary\.site|next\.cmd build|granary|deposit|sample) (.*)")


def records(lines, player, start=0, stop=None):
    for line in lines:
        if not (m := EVENT.match(line)) or int(m[2]) != player:
            continue
        ms = int(m[1])
        if start <= ms and (stop is None or ms <= stop):
            yield ms, m[3], game_log.kv(m[4].partition(" | ")[0])


def timeline(events):
    """Join only within one 30-second interval. Keep each observation's own timestamp."""
    slots = {}
    for ms, event, data in events:
        if event in ("granary", "supply.plots"):
            continue
        row = slots.setdefault(ms // SAMPLE_MS, {})
        if event == "sample":
            row.update(sample_ms=ms, epoch=int(data["epoch"]), citizens=int(data["citizens"]),
                       boats=int(data["boats"]), army=int(data["army"]))
            for key in ("gather", "stock", "got"):
                for kind, n in zip(RESOURCES, game_log.five(data[key]), strict=True):
                    row[f"{key}_{kind}"] = n
        elif event == "fields":
            row["fields_ms"] = ms
            for key in ("granaries", "built", "staffed", "unfinished"):
                row[key] = int(data[key])
        elif event == "demand":
            wanted = game_log.five(data["wanted"])
            row.update(demand_ms=ms, pool=int(data["of"]), unallocated=int(data["of"]) - sum(wanted))
            for kind, n in zip(RESOURCES, wanted, strict=True):
                row["want_" + kind] = n
            if "vacant" in data:
                row["vacant"] = int(data["vacant"])
            if "granary" in data:
                row["granary"] = data["granary"]
        elif event == "labor.jobs":
            row["jobs_ms"] = ms
            for key in JOBS:
                if key in data:
                    row["jobs_" + key] = int(data[key])
        elif event == "labor.train":
            row["train_ms"] = ms
            for key in TRAIN:
                if key in data:
                    row["train_" + key] = int(data[key])
            if "why" in data:
                row["train_why"] = data["why"]
        elif event == "supply.mines":
            metal = data["kind"]
            row[metal + "_ms"] = ms
            row[metal + "_omitted"] = int(data.get("omitted", 0))
            # A partial site list cannot establish a total, even when the
            # log reports the exact number of active orders.
            vacancies = None
            if not row[metal + "_omitted"] and "sites" in data and "limit" in data:
                vacancies = sum(max(0, int(data["limit"]) - workers)
                                for _, _, workers, status in _sites(data["sites"]) if status == "open")
            row[metal + "_open"] = vacancies
        elif event == "supply.fields":
            row["check_ms"] = ms
            row.update(("check_" + key, int(data[key])) for key in PLOTS)
    for slot in sorted(slots):
        if "sample_ms" in slots[slot]:
            yield slots[slot]


def _sites(encoded):
    if encoded:
        for site in encoded.split("/"):
            patch, xy, count, status = site.split(":")
            yield int(patch), xy, int(count), status


def mines(events):
    """One line per observed patch, including assignments already in progress."""
    for ms, event, data in events:
        if event != "supply.mines" or not data["sites"]:
            continue
        sites = list(_sites(data["sites"]))
        omitted = int(data.get("omitted", 0))
        # Old reports only include the per-patch counts. A truncated
        # list gives no exact total unless the game provided one.
        orders = None
        if "orders" in data:
            orders = int(data["orders"])
        elif not omitted:
            orders = sum(n for _, _, n, _ in sites)
        for patch, xy, n, state in sites:
            x, y = map(int, xy.split(","))
            yield dict(ms=ms, kind=data["kind"], patch=patch, x=x, y=y, workers=n,
                       limit=int(data["limit"]), status=state, origin=data["from"],
                       wanted=int(data["want"]), assigned=int(data["assigned"]),
                       omitted=omitted, orders=orders)


def guarded_mines(events):
    """Join one player's mine and tower reports only at the same instant."""
    extra = ("guard_class", "price", "stone", "queued", "armed", "unfinished",
             "cover", "planned", "nearest", "distance_sq", "range")
    for ms, group in groupby(events, key=lambda row: row[0]):
        batch = list(group)
        reports = [data for _, kind, data in batch if kind == "supply.guards"]
        if not reports:
            for patch in mines(batch):
                yield dict(patch, **dict.fromkeys(extra))
            continue
        report, towers = reports[0], {}
        keys = ("class", "price", "stone", "queued", "count")
        if not all(report.get(k) for k in keys):
            raise ValueError(f"missing guard details at {ms}")
        for i, part in enumerate(reports, 1):
            if part.get("part") != f"{i}/{len(reports)}" or any(
                part.get(k) != report[k] for k in keys
            ):
                raise ValueError(f"inconsistent guard report at {ms}")
            if part.get("towers") == "-" and len(reports) == 1:
                continue
            if not part.get("towers"):
                raise ValueError(f"missing tower list at {ms}")
            for uid, site, reach, status in _sites(part["towers"]):
                if uid in towers or status not in ("armed", "idle", "pending"):
                    raise ValueError(f"invalid tower {uid} at {ms}")
                x, y = map(int, site.split(","))
                towers[uid] = x, y, reach, status
        if len(towers) != int(report["count"]):
            raise ValueError(f"incomplete guard report at {ms}")
        armed = sum(status == "armed" for _, _, _, status in towers.values())
        unfinished = sum(status == "pending" for _, _, _, status in towers.values())
        for patch in mines(batch):
            cover = planned = 0
            closest = None
            for uid, (x, y, reach, status) in towers.items():
                d2 = (patch["x"] - x) ** 2 + (patch["y"] - y) ** 2
                inside = reach > 0 and d2 * 10_000 <= reach ** 2
                if status == "armed":
                    cover += inside
                    if closest is None or (d2, uid) < closest[:2]:
                        closest = d2, uid, reach
                elif status == "pending":
                    planned += inside
            distance, tower, radius = closest or (None, None, None)
            yield dict(patch, guard_class=report["class"], price=int(report["price"]), stone=int(report["stone"]),
                       queued=int(report["queued"]), armed=armed, unfinished=unfinished, cover=cover, planned=planned,
                       nearest=tower, distance_sq=distance, range=radius)


def plots(events):
    """Yield the completed, unstaffed fields checked when computing food demand."""
    for ms, event, data in events:
        if event != "supply.plots":
            continue
        for site in data["sites"].split("/"):
            plot, xy, state = site.split(":")
            x, y = map(int, xy.split(","))
            yield dict(ms=ms, plot=int(plot), x=x, y=y, status=state, vacant=int(data["vacant"]),
                       partial=int(data["partial"]), omitted=int(data["omitted"]))


def granaries(events):
    """Isolate a new ring of fields between two consecutive supply checks.

    The census covers the whole seat. Require a clean start, one planting
    and the same number of unfinished plots at the next check. A worker
    may already be building one of these fields.
    """
    before = None
    plantings = []
    for ms, event, data in events:
        if event == "granary" and int(data["planted"]) > 0:
            plantings.append((ms, data))
        if event != "supply.fields":
            continue
        # Check times lie in the first second of each 30-second period.
        if before is not None and ms - before <= SAMPLE_MS + 1000 and len(plantings) == 1:
            at, site = plantings[0]
            n = int(site["planted"])
            if before < at <= ms and int(data["unfinished"]) == n:
                yield dict(ms=at, x=int(site["x"]), y=int(site["y"]), planted=n, before_ms=before,
                           check_ms=ms, open=int(data["open"]), recent=int(data["hit"]), enemy=int(data["unsafe"]))
        before = ms if int(data["unfinished"]) == 0 else None
        plantings.clear()


def stores(lines, player, start=0, stop=None):
    """Trace food credited at new Granaries. The source can be a different field."""
    site = None
    pending, buildings = {}, {}
    last = 0
    traced = False
    for line in lines:
        match = STORE_EVENT.match(line)
        if not match or int(match[2]) != player:
            continue
        ms, event = int(match[1]), match[3]
        if stop is not None and ms > stop:
            continue
        last = max(last, ms)
        if event == "sample":
            continue
        data = game_log.kv(match[4])
        if event == "next.print classic_lua granary.site":
            site = (ms, int(data["x"]), int(data["y"]))
        elif event == "next.cmd build":
            # For build, a is the class and b the new foundation ID.
            if site and site[0] == ms and data.get("result") == "ok" and data.get("a") == "52":
                pending[site[1:]] = ms, int(data["b"])
            site = None
        elif event == "granary":
            xy = int(data["x"]), int(data["y"])
            plan = pending.pop(xy, None)
            if plan and start <= plan[0] <= ms <= plan[0] + 1000:
                buildings[plan[1]] = (plan[0], xy, int(data["planted"]), [])
        elif event == "deposit":
            traced = True
            target = buildings.get(int(data["store"]))
            if target and data["res"] == "2" and int(data["amount"]) > 0:
                target[3].append((ms, int(data["unit"]), int(data["amount"])))
    for store, (ms, (x, y), n, loads) in buildings.items():
        yield dict(ms=ms, store=store, x=x, y=y, planted=n, through_ms=last,
                   first_ms=loads[0][0] if loads else None,
                   carriers=len({worker for _, worker, _ in loads}) if traced else None,
                   deliveries=len(loads) if traced else None,
                   food=sum(amount for _, _, amount in loads) if traced else None,
                   food_5m=sum(amount for t, _, amount in loads if t <= ms + 300000)
                   if traced and last >= ms + 300000 else None)


def pressure(rows):
    """Count comparable stock and workforce samples, including on older logs."""
    eligible = [r for r in rows if 2 <= r["epoch"] <= 13 and r["citizens"] > r["boats"]]
    short = [r for r in eligible if r["stock_food"] < 150 and r["stock_wood"] >= 300
             and r["gather_wood"] >= 20 and r["gather_wood"] >= 2 * r["gather_food"]]
    plots = [r for r in short if "built" in r]
    plan = [r for r in short if "unallocated" in r]
    return dict(supply_samples=len(eligible),
                food_under_50=sum(r["stock_food"] < 50 for r in eligible),
                no_food_jobs=sum(r["gather_food"] == 0 for r in eligible),
                gold_gap=sum(r["stock_gold"] < 200 and r["gather_gold"] == 0 for r in eligible),
                iron_gap=sum(r["stock_iron"] < 200 and r["gather_iron"] == 0 for r in eligible),
                wood_heavy=len(short),
                four_to_one=sum(r["gather_wood"] >= 4 * r["gather_food"] for r in short),
                wood_heavy_fields=len(plots),
                empty_fields=sum(r["built"] > r["staffed"] for r in plots) if plots else None,
                waiting_fields=sum(r["unfinished"] >= 4 for r in plots) if plots else None,
                wood_heavy_plans=len(plan),
                spare_ten=sum(r["unallocated"] >= 10 for r in plan) if plan else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--from-ms", type=int, default=0)
    parser.add_argument("--through-ms", type=int)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--mines", action="store_true", help="read per-patch supply.mines diagnostics")
    mode.add_argument("--guards", action="store_true", help="match mineral sites to current tower ranges and orders")
    mode.add_argument("--plots", action="store_true", help="show empty fields checked in each logged demand pass")
    mode.add_argument("--granaries", action="store_true", help="show new plantings isolated between two field checks")
    mode.add_argument("--stores", action="store_true", help="sum food delivered to each new Granary with deposit events")
    mode.add_argument("--summary", action="store_true", help="count post-Copper shortages and unstaffed sites")
    args = parser.parse_args()
    events = records(game_log.path_lines(args.log), args.player, args.from_ms, args.through_ms)
    if args.mines:
        rows, kind = list(mines(events)), "supply.mines diagnostics"
    elif args.guards:
        try:
            rows, kind = list(guarded_mines(events)), "supply.mines diagnostics"
        except ValueError as err:
            parser.error(str(err))
    elif args.plots:
        rows, kind = list(plots(events)), "supply.plots diagnostics"
    elif args.granaries:
        rows, kind = list(granaries(events)), "isolated Granary plantings"
    elif args.stores:
        rows = list(stores(game_log.path_lines(args.log), args.player, args.from_ms, args.through_ms))
        kind = "accepted Granary orders followed by planting"
    else:
        rows, kind = list(timeline(events)), "game samples"
    if not rows:
        parser.error(f"no matching {kind}")
    if args.summary:
        rows = [pressure(rows)]
    columns = rows[0].keys() if (args.mines or args.guards or args.plots or args.granaries
                                or args.stores or args.summary) else TIMELINE
    writer = csv.DictWriter(sys.stdout, fieldnames=columns, lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
