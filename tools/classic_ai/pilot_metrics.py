"""Short-window research, mine deposits and unit improvements alongside the full Classic scorecard."""
from collections import Counter
import re

import hospital
import tech_audit

LOCAL_EVENT = re.compile(r"EE-AI (\d+) p(\d+) (.*)")
DEPOSIT = re.compile(r"- deposit .*?res=([56]) carried=(\d+) amount=(\d+) bonus=([\d.]+) ")
TOWNS = re.compile(r"cp trips .* towncenters=(\d+) ")
METAL_TECH = {"metal_working_tech", "hardened_chisel_tech", "amalgamation_tech", "shaft_mining_tech",
              "steam_engine_tech", "mining_explosives_tech", "hydraulic_mining_tech", "oxygen_furnace_tech",
              "atom_manipulation_tech", "core_mining_tech"}
MEASURES = ("research_ok", "metal_tech_ok", "storage_ok", "storage_refused", "storage_refused_from_copper",
            "garrison_ok", "improve_ok", "off_map_citizens", "towns_first", "towns_last", "towns_added",
            "miner_samples")
DEPOSITS = ("gold_carried", "iron_carried", "gold_credited", "iron_credited", "metal_loads", "bonus_loads")


def own_copper(epochs, start):
    # Ages already reached at load receive the first simulation sample's timestamp.
    if len(epochs) < 3:
        return None
    return start if epochs[2] == epochs[0] else epochs[2]


def count_metal_load(counts, msg):
    if load := DEPOSIT.match(msg):
        resource = "gold" if load[1] == "5" else "iron"
        counts[resource + "_carried"] += int(load[2])
        counts[resource + "_credited"] += int(load[3])
        counts["metal_loads"] += 1
        counts["bonus_loads"] += float(load[4]) > 0


def inspect(lines, seat, start, end, tree, deposits, copper_ms=None, *, local=False):
    counts = Counter()
    header = LOCAL_EVENT if local else hospital.EVENT
    for line in lines:
        if not any(key in line for key in ("- deposit ", "next.cmd research ", "next.cmd garrison ",
                                           "army.improve bought=", "next.death unit=citizen ",
                                           "cp trips ", "cp income ")):
            continue
        event = header.match(line)
        if not event or int(event[2]) != seat or not start <= int(event[1]) <= end:
            continue
        msg = event[3]
        if order := tech_audit.order_event(msg, tree):
            kind, name, result, _, n = order
            counts[f"{kind}_{result}"] += n
            if (kind == "storage" and result == "refused" and copper_ms is not None
                    and int(event[1]) >= copper_ms):
                counts["storage_refused_from_copper"] += n
            if result == "ok" and name in METAL_TECH:
                counts["metal_tech_ok"] += n
        elif msg.startswith("next next.death unit=citizen x=-10000 y=-10000 "):
            # Garrisoning consumes citizens off the map. Other removals can share the sentinel.
            counts["off_map_citizens"] += 1
        elif towns := TOWNS.match(msg):
            n = int(towns[1])
            if "towns_last" in counts:
                counts["towns_added"] += max(0, n - counts["towns_last"])
            else:
                counts["towns_first"] = n
            counts["towns_last"] = n
        elif income := hospital.INCOME.match(msg):
            counts["miner_samples"] += sum(map(int, income[2].split("/")[3:5]))
        elif deposits:
            count_metal_load(counts, msg)
    return {k: counts[k] for k in (MEASURES + DEPOSITS if deposits else MEASURES)}
