"""Compare Classic territory and worker losses in matched replays or full local duels."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import recovery
import game_log
import local_bank


COLUMNS = """
seed policy seat first_sample_ms last_sample_ms result end_ms epoch bronze_ms
lost_land lost_boats land_combat_deaths land_combat_0_12 land_combat_13_24 land_combat_25_plus
land_combat_unlocated land_off_map lost_army lost_buildings lost_farms lost_granaries workers working idle
gatherer_minutes army buildings raids_sent strength towers boats gathered wood food stone gold iron
enemy_lost_land enemy_lost_army enemy_lost_buildings enemy_gathered enemy_workers enemy_working
enemy_army enemy_strength worker_cost military_cost support_cost enemy_worker_cost enemy_military_cost
enemy_support_cost military_exchange net_advantage
""".split()
RECOVERY = """
before_ms land_before after_ms land_after restored_ms observed_after_ms five_minute_ms
land_at_five_minutes orders_through_ms first_order_ms citizens_ordered
""".split()


def orient(row, seat):
    if seat not in (1, 2):
        raise ValueError("expected a Classic duel seat")
    result = dict(row, seat=seat)
    if seat == 2:
        for key, value in row.items():
            if key.startswith("enemy_"):
                other = key.removeprefix("enemy_")
                result[other], result[key] = value, row[other]
        for key in ("military_exchange", "net_advantage"):
            result[key] = -int(row[key])
        result["result"] = {"win": "loss", "loss": "win"}.get(row["result"], row["result"])
    return result


def describe(row, log, seat, label):
    values = orient(row, seat)
    record = {key: values[key] for key in COLUMNS}
    record["policy"] = label
    end = int(record["last_sample_ms"])
    deaths, fields, off_map = [], [], []
    head, _, samples, *_ = game_log.read(log, citizen_losses=deaths, fields=fields, off_map=off_map)
    if (not samples.get(seat) or int(head["seed"]) != int(record["seed"])
            or samples[seat][0][0] != int(record["first_sample_ms"])):
        raise ValueError(f"wrong map or start time in {log}")
    losses = game_log.citizen_loss_summary(deaths, seat, end)
    # The original trial runner counted a removal off the map as an
    # unlocated kill when an old attacker was still on the unit. Accept
    # that exact discrepancy against the log when reading old trials.
    removed = [r for r in off_map if r["player"] == seat and r["ms"] <= end]
    record["land_off_map"] = len(removed)
    extra = sum(r["last_attacker"] == 3 - seat for r in removed)
    unknown = losses["bands"]["land_combat_unlocated"]["total"]
    if (extra and int(record["land_combat_deaths"]) == losses["total"] + extra
            and int(record["land_combat_unlocated"]) == unknown + extra):
        record.update(land_combat_deaths=losses["total"], land_combat_unlocated=unknown)
    orders = recovery.citizen_orders(game_log.path_lines(log), seat, 1074)
    follow = recovery.summary(samples[seat], deaths, seat, orders, end)
    if (follow["through_ms"] != end or follow["land_left"] != int(record["workers"])
            or follow["army_left"] != int(record["army"]) or losses["total"] != int(record["land_combat_deaths"])):
        raise ValueError(f"mismatched log and position in {log}")
    record.update(game_log.field_summary(fields, seat, end))
    record.update(tail_ms=follow["tail_ms"], tail_gathered=follow["tail_gathered"],
                  first_ms=follow["peak"]["first_ms"], last_ms=follow["peak"]["last_ms"])
    record.update({key: follow.get("recovery", {}).get(key) for key in RECOVERY})
    record.update(peak30=losses["peaks"]["30s"]["total"], peak60=follow["peak"]["total"], moving=losses["moving"])
    return record


def control_folder(config):
    # A duel may have saved multiple times, including before the selected epoch.
    matches = [p.parent for p in Path(config["source"]).glob("resume-*/verified.json")
               if json.loads(p.read_text()) == config["checkpoint"]]
    if len(matches) != 1:
        raise ValueError(f"expected one matching verified checkpoint in {config['source']}")
    return matches[0]


def collect(trials):
    records = {}
    for label, folder in trials:
        if not label or label == "control":
            raise ValueError("choose a distinct name for the changed policy")
        folder = Path(folder)
        config = json.loads((folder / "config.json").read_text())
        seat = config["candidate_seat"]
        with (folder / "positions.csv").open(newline="") as stream:
            base, trial = csv.DictReader(stream)
        if (base["policy"], trial["policy"]) != ("control", "candidate") or any(
                base[key] != trial[key] for key in ("seed", "first_sample_ms", "last_sample_ms")):
            raise ValueError(f"unpaired positions in {folder}")
        pair = int(base["seed"]), int(base["last_sample_ms"])
        original = describe(base, control_folder(config) / "game.log", seat, "control")
        if records.setdefault((*pair, ""), original) != original:
            raise ValueError(f"different controls for {pair}")
        if (*pair, label) in records:
            raise ValueError(f"duplicate {label} for {pair}")
        records[(*pair, label)] = describe(trial, folder / "game.log", seat, label)
    return [records[key] for key in sorted(records)]


def full_games(banks, seeds):
    """Use one cutoff per seed across all policies, even if one loses early."""
    roots = {label: Path(root) for label, root in banks}
    if not roots or len(roots) != len(banks) or "" in roots or "control" in roots:
        raise ValueError("choose distinct names for the changed policies")
    if len(set(seeds)) != len(seeds):
        raise ValueError("duplicate seed")
    prices = local_bank.exchange.prices()
    rows = []
    for seed in seeds:
        end = min(json.loads((root / str(seed) / side / "economy.json").read_text())["last_seconds"]
                  for root in roots.values() for side in local_bank.POLICIES)
        reference = None
        positions = {}
        for label, root in roots.items():
            base, trial = local_bank.paired(root, seed, prices, at_seconds=end)
            if any(base[key] != trial[key] for key in ("first_sample_ms", "last_sample_ms")):
                raise ValueError(f"mismatched sample times on seed {seed}")
            control = root / str(seed) / "control"
            identity = (base, json.loads((control / "config.json").read_text()),
                        json.loads((control / "scripts/sources.json").read_text())["hashes"])
            if reference is None:
                reference = identity
                positions["control"] = (base, control)
            elif identity != reference:
                raise ValueError(f"different controls for seed {seed}")
            positions[label] = (trial, root / str(seed) / "candidate")
        for name, (row, folder) in positions.items():
            log = folder / "game.log"
            record = describe(row, log, 1, name)
            # The other game can continue long after the first defeat.
            # Keep its final state separate from the matched sample.
            for key, value in row.items():
                if key.startswith(("cap_", "enemy_cap_")) or key in (
                    "civ", "enemy_civ", "enemy_epoch", "copper_ms", "dark_ms", "middle_ms",
                    "fishing_food", "enemy_fishing_food", "enemy_lost_boats",
                    "enemy_bronze_ms", "enemy_dark_ms", "enemy_middle_ms",
                ):
                    record[key] = value
            rows.append(record)
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--trial", action="append", nargs=2, metavar=("LABEL", "FOLDER"),
                        help="label and local_trial.py result directory, repeat for each comparison")
    source.add_argument("--bank", action="append", nargs=2, metavar=("LABEL", "FOLDER"),
                        help="local_bank.py results, repeat for policies sharing the same control")
    parser.add_argument("--seeds", type=int, nargs="+", help="seeds to score with --bank")
    args = parser.parse_args()
    if bool(args.bank) != bool(args.seeds):
        parser.error("use --bank and --seeds together")
    rows = full_games(args.bank, args.seeds) if args.bank else collect(args.trial)
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
