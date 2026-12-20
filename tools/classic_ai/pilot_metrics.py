"""Short-window research, mine deposits and unit improvements alongside the full Classic scorecard."""
from collections import Counter
import re

import hospital
import tech_audit

DEPOSIT = re.compile(r"- deposit .*?res=([56]) carried=(\d+) amount=(\d+) bonus=([\d.]+) ")
METAL_TECH = {"metal_working_tech", "hardened_chisel_tech", "amalgamation_tech", "shaft_mining_tech",
              "steam_engine_tech", "mining_explosives_tech", "hydraulic_mining_tech", "oxygen_furnace_tech",
              "atom_manipulation_tech", "core_mining_tech"}
ORDERS = ("research_ok", "metal_tech_ok", "storage_ok", "storage_refused", "garrison_ok", "improve_ok")
DEPOSITS = ("gold_carried", "iron_carried", "gold_credited", "iron_credited", "metal_loads", "bonus_loads")


def inspect(lines, seat, start, end, tree, deposits):
    counts = Counter()
    for line in lines:
        if not any(key in line for key in ("- deposit ", "next.cmd research ", "next.cmd garrison ",
                                           "army.improve bought=")):
            continue
        event = hospital.EVENT.match(line)
        if not event or int(event[2]) != seat or not start <= int(event[1]) <= end:
            continue
        msg = event[3]
        if order := tech_audit.order_event(msg, tree):
            kind, name, result, _, n = order
            counts[f"{kind}_{result}"] += n
            if result == "ok" and name in METAL_TECH:
                counts["metal_tech_ok"] += n
        elif deposits and (load := DEPOSIT.match(msg)):
            resource = "gold" if load[1] == "5" else "iron"
            counts[resource + "_carried"] += int(load[2])
            counts[resource + "_credited"] += int(load[3])
            counts["metal_loads"] += 1
            counts["bonus_loads"] += float(load[4]) > 0
    return {k: counts[k] for k in (ORDERS + DEPOSITS if deposits else ORDERS)}
