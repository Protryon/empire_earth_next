"""Measure Copper recruitment, metal crews and attacks near a changed order."""
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import supply

# mID in data/db/dbtechtree.csv for the standard ruleset.
TROOPS = {2009: "slinger", 2024: "spear", 3011: "mace", 3018: "bow", 3019: "bow", 3020: "horse"}
ORDERS = {1074: "citizen", **{k: v for k, v in TROOPS.items() if v != "slinger"}}
TRAIN = re.compile(r"next next\.cmd train n=(\d+) a=(\d+) b=(\d+) .*?result=(\w+) reason=(\w+)")
STOCK = re.compile(r"\| f=(\d+) w=(\d+) s=(\d+) g=(\d+) i=(\d+)")


def troops_by_class(receipts):
    """Ordinary and flaming Bowmen have separate training IDs but share a report column."""
    totals = dict.fromkeys(TROOPS.values(), 0)
    for tech, name in TROOPS.items():
        totals[name] += receipts.get(tech, 0)
    return totals


def count(lines, seat, begin, end, bronze=None):
    """Count accepted units and competing same-update requests, stopping at Bronze or ten minutes."""
    stop = min(begin + 600_000, end + 1, bronze or end + 1)
    if stop <= begin:
        raise ValueError("no time for Copper orders")
    row = dict(orders_ms=stop-begin, **dict.fromkeys(ORDERS.values(), 0),
               mace_unaffordable=0, mace_after_spear=0, scout_paid_ms=None, scout_claim_ms=None)
    prefix = f"p{seat} next "
    spear = None
    for line in lines:
        if prefix not in line or not line.startswith("EE-AI "):
            continue
        _, ms, player, body = line.split(" ", 3)
        ms = int(ms)
        if player != f"p{seat}" or not begin <= ms <= end:
            continue
        if "rng.copper " in body:
            stock = STOCK.search(body)
            if not stock or ms != begin or "copper_food" in row:
                raise ValueError("expected one opening inventory at the Copper draw")
            for name, value in zip(("food", "wood", "stone", "gold", "iron"), stock.groups()):
                row["copper_"+name] = int(value)
        if "scout.short " in body:
            if row["scout_paid_ms"] is not None:
                raise ValueError("paid for more than one fallback scout")
            row["scout_paid_ms"] = ms
        if "scout.claim " in body:
            if row["scout_paid_ms"] is None or row["scout_claim_ms"] is not None:
                raise ValueError("scout claim without one preceding order")
            row["scout_claim_ms"] = ms
        if ms >= stop or not body.startswith("next next.cmd train "):
            continue
        order = TRAIN.match(body)
        if not order:
            raise ValueError("malformed training receipt")
        n, tech, batch = map(int, order.groups()[:3])
        result, reason = order.groups()[3:]
        if tech not in ORDERS:
            continue
        if result == "ok":
            # Siege relief and citizen recovery may buy multiple recruits.
            if not n or n != batch:
                raise ValueError("unexpected batch size")
            row[ORDERS[tech]] += n
            if tech == 2024:
                spear = ms
        elif tech == 3011 and reason == "cannot_afford":
            row["mace_unaffordable"] += 1
            row["mace_after_spear"] += int(spear == ms)
    if "copper_food" not in row:
        raise ValueError("missing opening inventory")
    return row

ACTIONS = {
    "surveys": "scout.survey ",
    "calls": "militia.approach ",
    "halves": "raid.guard ",
    "holds": "repair.wall ",
}
DEPOSIT = re.compile(r"- deposit .*?\bres=(\d+) .*?\bamount=(\d+)")


def sites(lines, seat):
    """Count new sites in the mine reports after the opening census of each metal.

    This tracks what Classic reported, not the exact moment fog lifted. A
    truncated opening census cannot establish that a later site is new.
    """
    reports = {"gold": {}, "iron": {}}
    for ms, kind, data in supply.records(lines, seat):
        if kind != "supply.mines":
            continue
        resource = data["kind"]
        group = reports[resource]
        mines = list(supply.mines([(ms, kind, data)]))
        if not group:
            group.update(first=ms, known={r["patch"] for r in mines},
                         full=sum(r["status"] == "full" for r in mines),
                         incomplete=int(data.get("omitted", 0)) > 0,
                         found=set(), staffed=set(), first_new=None, first_full=None)
        for r in mines:
            if r["patch"] in group["known"]:
                continue
            group["found"].add(r["patch"])
            if group["first_new"] is None:
                group["first_new"] = ms
            if r["status"] == "full":
                group["staffed"].add(r["patch"])
                if group["first_full"] is None:
                    group["first_full"] = ms
    result = {}
    for resource, group in reports.items():
        complete = bool(group) and not group["incomplete"]
        result[resource+"_report_ms"] = group.get("first")
        result[resource+"_initial"] = len(group["known"]) if complete else None
        result[resource+"_initial_full"] = group.get("full") if complete else None
        result[resource+"_new_30"] = len(group["found"]) if complete else None
        result[resource+"_new_full_30"] = len(group["staffed"]) if complete else None
        result[resource+"_new_ms"] = group.get("first_new") if complete else None
        result[resource+"_new_full_ms"] = group.get("first_full") if complete else None
    return result


def observations(lines, seat, begin, limit, event=None):
    """One player's first half hour of Copper and, optionally, one decision window."""
    stop = min(limit, begin + 1_800_000)
    result = dict.fromkeys(ACTIONS, 0)
    result.update(metal_ms=stop-begin, iron_30=0, gold_30=0, deposits_30=0,
                  dead=0, dead_2=0, kills=0, deposits=0, enemy_deposits=0, raids=0, enemy_raids=0)
    reports = []
    cutoff = min(limit, event + 600_000) if event is not None else begin
    for line in lines:
        if not line.startswith("EE-AI ") or not any(s in line for s in
                (" - deposit ", ".death unit=citizen ", " next.print classic_lua ")):
            continue
        _, ms, who, body = line.split(" ", 3)
        ms = int(ms)
        if who not in ("p1", "p2") or not begin <= ms < limit:
            continue
        own = who == f"p{seat}"
        in_window = event is not None and event <= ms < cutoff
        if body.startswith("next next.print "):
            if in_window and "army.raid sent=" in body:
                result["raids" if own else "enemy_raids"] += 1
            if own:
                if ms < stop and "supply.mines " in body:
                    reports.append(line)
                for key, tag in ACTIONS.items():
                    if tag in body and (key != "holds" or " wait=1 " in body):
                        result[key] += 1
            continue
        if body.startswith("- deposit "):
            receipt = DEPOSIT.match(body)
            if not receipt:
                raise ValueError("missing resource or amount")
            resource, amount = map(int, receipt.groups())
            if own and ms < stop:
                result["deposits_30"] += amount
                if resource in (5, 6):
                    result["iron_30" if resource == 6 else "gold_30"] += amount
            if in_window:
                result["deposits" if own else "enemy_deposits"] += amount
        elif (in_window and " x=-10000 y=-10000 " not in body
              and f" killer={3-int(who[1])}:" in body):
            result["dead" if own else "kills"] += 1
            if own and ms - event < 120_000:
                result["dead_2"] += 1
    return result | sites(reports, seat)


def window(candidate, control, seat, begin, end, changed):
    """Compare the same ten minutes after the first different order, truncated at the common cutoff."""
    event = changed if changed is not None and changed < end else None
    if event is not None and event < begin:
        raise ValueError("action changed before Copper")
    own = observations(candidate, seat, begin, end, event)
    baseline = observations(control, seat, begin, end, event) if event is not None else {}
    result = dict(effect_ms=min(end-event, 600_000) if event is not None else None)
    for k in ("dead", "dead_2", "kills", "deposits", "enemy_deposits", "raids", "enemy_raids"):
        n = own.pop(k)
        result["before_"+k] = baseline.get(k)
        result["after_"+k] = n if event is not None else None
    return own | result
