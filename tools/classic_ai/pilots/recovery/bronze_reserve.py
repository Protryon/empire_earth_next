"""Compare reserve-funded defenders with ordinary hiring in the same saved Copper attack."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import farm_capacity as costs
import replay_panel as panel

replay = panel.replay
audit = costs.rolls.cf.audit
DECISION = "standing"


def purchases(lines, seat):
    """Match each extra defender to the accepted command directly before its receipt."""
    hires = []
    for index, line in enumerate(lines):
        if f" p{seat} next next.print classic_lua bronze.cover " not in line:
            continue
        ms = int(line.split()[1])
        if index == 0 or not lines[index - 1].startswith(f"EE-AI {ms} p{seat} next next.cmd train "):
            raise ValueError("missing training command")
        previous = lines[index - 1]
        paid = costs.log.kv(previous)
        marker = costs.log.kv(line)
        if (paid.get("result") != "ok" or paid.get("n") != "1" or not marker.get("tech")
                or paid.get("a") != marker["tech"] or not marker.get("class")
                or marker.get("paid") != str(len(hires) + 1)):
            raise ValueError("mismatched defense order")
        hires.append((ms, marker["class"], previous.split(" next.cmd ", 1)[1].split(" |", 1)[0]))
    return hires


def bronze(lines, seat):
    """Date the accepted Bronze research command, independently of completion."""
    for ms, cmd in audit.orders(lines, seat):
        if cmd.startswith("research "):
            d = costs.log.kv(cmd)
            if d["a"] == "3" and d["result"] == "ok" and d["n"] == "1":
                return ms
    return None


def check_order(control, lines, seat, start, paid):
    """A later alert can keep the original orders until well after the common draw."""
    at, _, new = audit.first_order(*(audit.orders(log, seat) for log in (control, lines)))
    if at is None and not paid:
        return
    if at is None or not paid or at < start or (at, new) != (paid[0][0], paid[0][2]):
        raise ValueError("the first changed order must be a defender purchase")


def loss_roles(lines, seat, start, end):
    """Price actual casualties by last attacker and previously logged land departure.

    A departure is evidence of being sent, even if a later order changes the mission.
    A group loss on its own is not evidence of a death.
    """
    march = costs.counter_pressure.march
    prices = march.escort.exchange.prices()
    rosters, latest = {}, {}
    for ms, body, d in march.decisions(lines, seat):
        if ms >= end:
            break
        if body.startswith("army.march "):
            key = d["id"]
            if d["at"] == "1":
                rosters[key] = dict(start=ms, size=int(d["n"]), guns=0, missing=0, sent=0)
            group = rosters[key]
            if ms != group["start"] or int(d["at"]) != group["sent"] + 1 or int(d["n"]) != group["size"]:
                raise ValueError("inconsistent march")
            for pair in d["ids"].split(","):
                uid, kind = pair.split(":")
                group["sent"] += 1
                group["guns"] += kind in march.GUNS
                group["missing"] += kind == "-"
                latest[uid] = group
        elif body.startswith("army.swap ") and d["old"] in latest:
            latest[d["new"]] = latest[d["old"]]
    if any(g["sent"] != g["size"] for g in rosters.values()):
        raise ValueError("partial march")
    counted = Counter()
    for ms, who, verb, _, d in march.escort.events(lines, end):
        if ms < start or who != seat or verb != "unit.death" or d["unit"] == "pathpoint":
            continue
        price = Counter()
        march.escort.exchange.charge(price, d["unit"], prices)
        value = price["military"]
        counted["priced"] += value
        killer = d["killer"].split(":")[1]
        group = latest.get(d["id"])
        if killer.startswith("b_guard_tower_"):
            kind = "tower"
        elif killer.startswith("arch"):
            kind = "archer"
        elif killer.startswith("inf"):
            kind = "infantry"
        else:
            continue
        counted["to_" + kind] += value
        if group and group["start"] <= ms:
            counted[kind + "_departed"] += value
            if group["missing"] == 0 and group["guns"] == 0:
                counted[kind + "_no_guns"] += value
                if group["size"] <= 12:
                    counted[kind + "_small"] += value
    return {name: counted[name] for name in (
        "priced", "to_tower", "to_archer", "to_infantry", "tower_departed", "archer_departed",
        "tower_no_guns", "archer_no_guns", "tower_small", "archer_small")}


def score(lines, seat, start, periods, paid):
    advance = bronze(lines, seat)
    if advance is not None and (advance < start or any(ms >= advance for ms, _, _ in paid)):
        raise ValueError("not a purchase while saving for Bronze")
    for seconds in periods:
        stop = start + 1000 * seconds
        inside = [(ms, name) for ms, name, _ in paid if start <= ms < stop]
        receipts = costs.windows.deliveries(lines, seat, start, stop)
        if receipts["delivered"] is None:
            raise ValueError("missing delivery tracing")
        facts = costs.facts(lines, seat, start, stop)
        losses = loss_roles(lines, seat, start, stop)
        if losses.pop("priced") != facts["military"]:
            raise ValueError("military losses do not match the engagement")
        yield dict(seconds=seconds, first_ms=inside[0][0] if inside else None, paid=len(inside),
                   classes="/".join(name for _, name in inside),
                   bronze_paid=advance if advance and advance < stop else None,
                   **facts, **losses,
                   **costs.military_budget(lines, seat, start, stop), **receipts)


def evaluate(lines, control, seat, start, draw_at, periods):
    paid = purchases(lines, seat)
    if control is None:
        if paid:
            raise ValueError("control bought an extra defender")
    else:
        check_order(control, lines, seat, draw_at, paid)
    yield from score(lines, seat, start, periods, paid)


if __name__ == "__main__":
    panel.run(__doc__, DECISION, evaluate, [300, 900])
