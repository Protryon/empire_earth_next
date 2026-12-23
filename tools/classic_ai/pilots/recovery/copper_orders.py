"""Measure orders in the opening of Copper, and observe what happens to a paid scout."""
import re

# mID in data/db/dbtechtree.csv for the standard ruleset.
ORDERS = {1074: "citizen", 2024: "spear", 3011: "mace", 3018: "bow", 3020: "horse"}
TRAIN = re.compile(r"next next\.cmd train n=(\d+) a=(\d+) b=(\d+) .*?result=(\w+) reason=(\w+)")
STOCK = re.compile(r"\| f=(\d+) w=(\d+) s=(\d+) g=(\d+) i=(\d+)")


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
            # The Classic training pass issues one order per unit and cycles producers.
            if (n, batch) != (1, 1):
                raise ValueError("unexpected batch size")
            row[ORDERS[tech]] += 1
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


def observations(lines, seat, begin, limit, event=None):
    """One player's first half hour of Copper and, optionally, one decision window."""
    stop = min(limit, begin + 1_800_000)
    result = dict.fromkeys(ACTIONS, 0)
    result.update(metal_ms=stop-begin, iron_30=0, gold_30=0, deposits_30=0,
                  dead=0, kills=0, deposits=0, enemy_deposits=0)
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
        if body.startswith("next next.print "):
            if own:
                for key, tag in ACTIONS.items():
                    if tag in body and (key != "holds" or " wait=1 " in body):
                        result[key] += 1
            continue
        in_window = event is not None and event <= ms < cutoff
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
    return result


def window(candidate, control, seat, begin, end, changed):
    """Compare the same ten minutes after the first different order, truncated at the common cutoff."""
    event = changed if changed is not None and changed < end else None
    if event is not None and event < begin:
        raise ValueError("action changed before Copper")
    own = observations(candidate, seat, begin, end, event)
    baseline = observations(control, seat, begin, end, event) if event is not None else {}
    result = dict(effect_ms=min(end-event, 600_000) if event is not None else None)
    for k in ("dead", "kills", "deposits", "enemy_deposits"):
        n = own.pop(k)
        result["before_"+k] = baseline.get(k)
        result["after_"+k] = n if event is not None else None
    return own | result
