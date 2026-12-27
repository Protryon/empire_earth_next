"""Check Classic's first deliveries, Stone training and citizen losses on a paired panel."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1])]
import local_duel
import town_traffic
import training_receipt
import worker_orders

# Successful train receipts identify the technology in a, with the
# number admitted in n. These IDs are from data/db/dbtechtree.csv.
RECRUITS = {2009: "slingers", 2024: "spearmen", 1073: "clubmen"}
MINERALS = {5: "gold", 6: "iron"}
PRINT = "classic_lua "


def observe(lines, seat, end):
    """Use event order across an epoch change. Ignore later results at earlier windows."""
    counts, first = Counter(), {}
    age = 0
    alert = False
    for line in lines:
        if line.startswith("EE-GAME "):
            if f" p{seat} epoch " in line:
                ms = int(line.split()[1])
                if ms > end:
                    continue
                age = int(local_duel.game_log.kv(line)["to"])
                first.setdefault(age, ms)
            continue
        ev = worker_orders.EVENT.match(line)
        if not ev or int(ev[2]) != seat or int(ev[1]) > end:
            continue
        ms, verb, body = int(ev[1]), ev[4], ev[5].partition(" |")[0]
        if verb == "next.error":
            raise ValueError(f"Lua error at {ms}")
        if verb == "deposit":
            fields = local_duel.game_log.kv(body)
            amount = int(fields["amount"])
            counts["credit"] += amount
            name = MINERALS.get(int(fields["res"]))
            if name and amount > 0:
                first.setdefault(name, ms)
                if age == 0:
                    counts["pre_" + name] += amount
        elif verb in ("next.death", "unit.death") and body.startswith("unit=citizen "):
            fields = local_duel.game_log.kv(body)
            if fields["killer"].startswith(f"{3 - seat}:") and not local_duel.game_log.off_map_citizen(body):
                counts["killed"] += 1
                if age == 1:
                    counts["stone_killed"] += 1
                    counts["fighting"] += fields["doing"] == "fight"
                    distance = int(fields["d"])
                    counts["core"] += 0 <= distance <= 16
                    counts["far"] += distance > 25
                    counts["alert_killed"] += alert
        elif verb == "next.cmd" and age == 1 and body.startswith("train "):
            fields = local_duel.game_log.kv(body)
            name = RECRUITS.get(int(fields["a"]))
            if name and fields["result"] == "ok":
                n = training_receipt.accepted(fields["n"], fields["b"])
                counts[name] += n
                counts["alert_" + name] += n * alert
                first.setdefault(name, ms)
        elif verb == "next.print" and body.startswith(PRINT):
            message = body.removeprefix(PRINT)
            if message.startswith("dispatch.defend "):
                alert = True
            elif message == "dispatch.clear":
                alert = False
            elif age == 1:
                if message.startswith("army.raid sent="):
                    first.setdefault("raid", ms)
                    counts["raids"] += 1
                elif message.startswith(("relief.train ", "relief.alternate ")):
                    counts["relief"] += 1
                    first.setdefault("relief", ms)
                elif message.startswith("purchases ") and alert and "reserve_" in message:
                    counts["reserve_reports"] += 1
    return dict(stone=first.get(1), copper=first.get(2), bronze=first.get(3),
                **{"first_" + k: first.get(k) for k in ("gold", "iron", "spearmen", "slingers", "raid", "relief")},
                **{k: counts[k] for k in (
                    "pre_gold", "pre_iron", "clubmen", "spearmen", "slingers", "alert_clubmen",
                    "alert_spearmen", "alert_slingers", "raids", "relief", "reserve_reports",
                    "stone_killed", "fighting", "core", "far", "alert_killed", "killed", "credit")})


def army_samples(samples, end):
    """Count half-minute observations while the tested seat is in Stone."""
    rows = [r for r in samples.values() if r["ms"] <= end and r["epoch"] == 1]
    return dict(stone_samples=len(rows), below_eight=sum(r["army"] < 8 for r in rows),
                below_two=sum(r["army"] < 2 for r in rows),
                weak_with_stock=sum(r["army"] < 8 and r["stock_food"] >= 130 and r["stock_iron"] >= 30
                                    for r in rows))


def inspect(root, row):
    seed, seat, end = (int(row[key]) for key in ("seed", "seat", "sample_ms"))
    path = root / str(seed) / f"{seat}-{row['policy']}" / "game.log"
    head, _, samples, _ = local_duel.read(path)
    if int(head["seed"]) != seed or seat not in (1, 2) or samples[seat].get(end // 30000, {}).get("ms") != end:
        raise ValueError(f"unexpected seed, seat or sample for {path}")
    values = observe(local_duel.game_log.path_lines(path), seat, end)
    if (not values["credit"] or values["credit"] != int(row["deposited"])
            or values["killed"] != int(row["land_combat_deaths"])):
        raise ValueError(f"deposit or casualty trace differs from score for {path}")
    for age in ("copper", "bronze"):
        cutoff = int(row[age + "_ms"] or end + 1)
        if values[age] != (cutoff if cutoff <= end else None):
            raise ValueError(f"inconsistent {age} time in {path}")
    return dict(seed=seed, seat=seat, policy=row["policy"], sample_ms=end,
                **values, **army_samples(samples[seat], end))


# Keep the common scoring clock and raw counts with the profile. A
# control can have a different cutoff against different trials.
SCORE_KEYS = (
    "result", "end_ms", "epoch", "army", "workers", "working", "boats", "strength", "raids_sent",
    "enemy_epoch", "enemy_army", "enemy_workers", "enemy_strength", "enemy_raids_sent",
    "land_combat_deaths", "enemy_land_combat_deaths", "military_cost", "enemy_military_cost",
    "worker_cost", "enemy_worker_cost", "support_cost", "enemy_support_cost",
    "deposited", "enemy_deposited", "deposited_food", "deposited_wood", "deposited_gold", "deposited_iron",
    "opening_stock_wood", "stock_wood", "stored_wood", "enemy_deposited_wood", "enemy_stored_wood",
    "paid_through_ms", "paid_wood", "paid_food", "paid_iron", "paid_gold",
    "military_exchange", "relative_military_exchange", "relative_exchange_less_stored_wood",
    "deposit_net_advantage", "net_less_stored_wood", "net_without_wood", "net_less_stored",
)


def compare(root, panels):
    output, keys = [], set()
    for path in panels:
        with path.open() as stream:
            scores = list(town_traffic.paired(list(csv.DictReader(stream))))
        for a, b in zip(scores[::2], scores[1::2], strict=True):
            key = a["seed"], a["seat"], a["policy"], b["policy"]
            if key in keys or a["opening_stock_wood"] != b["opening_stock_wood"]:
                raise ValueError(f"duplicate comparison or mismatched starting wood on {key}")
            keys.add(key)
            for row in (a, b):
                output.append(dict(control=a["policy"], trial=b["policy"], **inspect(root, row),
                                   **{k: row[k] for k in SCORE_KEYS}))
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--also", nargs="+", type=Path, default=[], help="additional paired score tables")
    args = parser.parse_args()
    rows = compare(args.root, [args.panel, *args.also])
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
