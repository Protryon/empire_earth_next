"""Follow each berry settlement request to its actual foundation and receipts."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf


def checked_lines(control, observed, seat):
    """The observer may only add these two diagnostics for this player."""
    prefix = tuple(f" p{seat} next next.print classic_lua forage.{label} ".encode()
                   for label in ("drop", "paid"))
    # Replays can overwrite a trace within one filesystem clock tick.
    # Even a deep filecmp comparison can reuse a cached result in that case.
    with (control / "ticks").open("rb") as original, (observed / "ticks").open("rb") as replay:
        while True:
            chunk = original.read(65536)
            if chunk != replay.read(65536):
                raise ValueError("observer changed simulation ticks")
            if not chunk:
                break
    with (control / "game.log").open("rb") as original, (observed / "game.log").open("rb") as replay:
        for line in replay:
            header = line.split(b" ", 2)
            if not (len(header) == 3 and header[0] == b"EE-AI" and header[1].isdigit()
                    and (b" " + header[2]).startswith(prefix)):
                if line != original.readline():
                    raise ValueError("observer changed a game event")
            yield line.decode()
        if original.readline():
            raise ValueError("observer lost a game event")


def trace(lines, seat, end):
    """Retain abandoned plans. The next settlement may belong to another order."""
    plans, paid, foundations = {}, {}, set()
    for line in lines:
        event = cf.play.pressure.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, kind, detail = int(event[1]), event[4], event[5]
        if kind == "next.print" and detail.startswith("classic_lua forage.drop "):
            d = cf.play.KV(detail)
            key = (ms, d["patch"])
            if key in plans:
                raise ValueError("duplicate forage plan")
            plans[key] = dict(patch=d["patch"], site=d["site"], tile=d["at"], dist2=int(d["dist2"]),
                              workers=int(d["workers"]), queued_ms=ms, build_ms=None, store=None,
                              first_gather_ms=None, first_delivery_ms=None, food_10m=0, food=0,
                              other=0, lost_ms=None, end_ms=end)
        elif kind == "next.cmd" and detail.startswith("build "):
            d = cf.play.KV(detail)
            if d["result"] == "ok" and d["a"] == "43":
                foundations.add((ms, d["b"]))
        elif kind == "next.print" and detail.startswith("classic_lua forage.paid "):
            d = cf.play.KV(detail)
            plan = plans.get((int(d["queued"]), d["patch"]))
            store = d["id"]
            if (not plan or plan["store"] or plan["tile"] != d["at"] or ms < plan["queued_ms"]
                    or int(store) <= 0 or store in paid or (ms, store) not in foundations):
                raise ValueError("missing or inconsistent settlement receipt")
            plan.update(build_ms=ms, store=store)
            paid[store] = plan
        elif kind == "next.cmd" and detail.startswith("gather "):
            d = cf.play.KV(detail)
            if d["result"] == "ok":
                for plan in plans.values():
                    if plan["patch"] == d["a"] and plan["first_gather_ms"] is None:
                        plan["first_gather_ms"] = ms
        elif kind == "deposit":
            d = cf.play.KV(detail)
            plan = paid.get(d["store"])
            amount = int(d["amount"])
            if not plan or amount <= 0:
                continue
            if plan["lost_ms"] is not None or ms < plan["build_ms"]:
                raise ValueError("deposit outside foundation lifetime")
            plan["food" if d["res"] == "2" else "other"] += amount
            if d["res"] == "2":
                if plan["first_delivery_ms"] is None:
                    plan["first_delivery_ms"] = ms
                if ms < plan["build_ms"] + 600000:
                    plan["food_10m"] += amount
        elif kind == "building.lost":
            d = cf.play.KV(detail)
            plan = paid.get(d["id"])
            if plan:
                if (plan["tile"] != d["x"] + "," + d["y"] or plan["lost_ms"] is not None
                        or d["cls"] != "43" or ms < plan["build_ms"]):
                    raise ValueError("inconsistent lost settlement")
                plan["lost_ms"] = ms
    return list(plans.values())


def watch(roots, cases):
    seen = set()
    for row in cases:
        seed, seat = int(row["seed"]), int(row["seat"])
        if (seed, seat) in seen or seat not in (1, 2) or int(row["offset"]):
            raise ValueError("expected unique, unperturbed opening pairs")
        seen.add((seed, seat))
        control, observed = (roots[seat - 1] / f"rng{arm}00" / str(seed) for arm in ("home", "plotTrace"))
        end = json.loads((control / "report.json").read_text())["game_ms"]
        entries = trace(checked_lines(control, observed, seat), seat, end)
        if not entries:
            raise ValueError(f"expected at least one forage observation for {seed} seat {seat}")
        for entry in entries:
            yield dict(seed=seed, seat=seat, **entry)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", nargs=2, type=Path)
    parser.add_argument("cases", type=Path)
    args = parser.parse_args()
    with args.cases.open() as handle:
        rows = list(watch(args.roots, csv.DictReader(handle)))
    if not rows:
        parser.error("missing forage observations")
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
