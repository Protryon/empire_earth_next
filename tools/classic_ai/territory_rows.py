"""Compare Classic territory and worker losses in matched replays or full local duels."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import recovery
import fisheries
import game_log
import local_bank
import supply as food_supply
import worker_orders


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


def worker_counts(log, seat, samples, end, *, withdrawals, supply):
    """Audit orders once for both reports, ending at the paired cutoff."""
    def through():
        for line in game_log.path_lines(log):
            event = worker_orders.EVENT.match(line)
            if event and int(event[1]) <= end:
                yield line

    report = worker_orders.order_summary(through(), seat, include_interruptions=withdrawals, include_returns=supply,
                                         include_transfers=supply)
    result = {}
    if withdrawals:
        result.update(withdrawal_counts(report["interruptions"], samples, end))
    if supply:
        events = food_supply.records(game_log.path_lines(log), seat, stop=end)
        result.update(food_supply.pressure(food_supply.timeline(events)))
        changes = report["mine_to_wood"]
        result["mine_to_wood"] = result["scarce_to_wood"] = None
        if changes is not None:
            copper = next((t for t, s in samples if int(s["epoch"]) >= 2), end + 1)
            moves = [t for t in changes if copper <= t["ms"]]
            result["mine_to_wood"] = len(moves)
            result["scarce_to_wood"] = sum(t.get("w", 0) >= 300 and t.get(t["kind"][0], 200) < 200 for t in moves)
        for key, kinds in (("field", {"food"}), ("mine", {"gold", "iron"})):
            trips = [t for t in report["returns"] if t["resource"] in kinds]
            observed = all(t["loads"] is not None for t in trips)
            result[key + "_returns"] = len(trips)
            result[key + "_delivered"] = sum(t["loads"] > 0 for t in trips) if observed else None
            result[key + "_credited"] = sum(t["credited"] for t in trips) if observed else None
            result[key + "_hit"] = sum(t["hits"] > 0 for t in trips)
            result[key + "_recalled"] = sum(t["reason"] in ("militia", "danger_zone", "enemy_tower") for t in trips)
    return result


def withdrawal_counts(counts, samples, end):
    """Count accepted selections, including older unlabelled groups."""
    result = {}
    for kind in ("militia", "danger_zone", "enemy_tower"):
        group = counts.get(kind, {})
        result[kind + "_selections"] = group.get("identified", 0) + group.get("unidentified", 0)
    result["unidentified_selections"] = sum(group["unidentified"] for group in counts.values())
    # A missing group can hide an intervening order. Leave associations
    # blank in the CSV rather than comparing incomplete histories.
    for key in ("repeat", "quick_recall", "recent_hit"):
        result[key] = None if result["unidentified_selections"] else sum(group[key] for group in counts.values())
    # Restrict activity fractions to post-Copper samples with a workforce.
    rows = [(t, s) for t, s in samples if t <= end and int(s["epoch"]) >= 2 and int(s["citizens"]) > 0]
    result["activity_samples"] = len(rows)
    for percent in (10, 25, 50):
        result[f"low_{percent}"] = len(recovery.gathering_lows(rows, percent))
    return result


def metal_counts(lines, seat, end):
    """Track raid objectives and confirmed tower losses through the common sample."""
    targets, destroyed = {}, set()
    raids = guarded = orders = holds = crew = 0
    attacks = siege = ships = retreats = losses = 0
    first = None
    miners = {seat: 0, 3 - seat: 0}
    for line in lines:
        if not ("classic_lua metal." in line or "death unit=citizen " in line
                or "building.lost unit=b_guard_tower_" in line):
            continue
        event = worker_orders.EVENT.match(line)
        if not event:
            continue
        ms, player, verb, body = int(event[1]), int(event[2]), event[4], event[5]
        if ms > end or player not in miners:
            continue
        if match := game_log.CITIZEN_DEATH.match(line):
            # The job at contact can differ from the last order before death.
            if (int(match[3]) == 3 - player and not game_log.off_map_citizen(line)
                    and game_log.kv(body).get("doing") in ("gold", "iron")):
                miners[player] += 1
        elif player == seat and verb == "next.print" and body.startswith("classic_lua metal."):
            action = body.split()[1]
            fields = game_log.kv(body)
            if action == "metal.send":
                raids += 1
                if first is None:
                    first = ms
                guarded += int(fields.get("tower", 0)) > 0
            elif action == "metal.engage":
                attacks += 1
                siege += int(fields.get("siege", 0)) > 0
                ships += int(fields.get("ship", 0)) > 0
                tower = int(fields["tower"])
                targets.setdefault(tower, tower)
            elif action == "metal.replace":
                # An epoch upgrade may give an engaged tower a new ID.
                old = int(fields["old"])
                if old in targets:
                    targets[int(fields["new"])] = targets[old]
            elif action in ("metal.abort", "metal.lost"):
                retreats += 1
            elif action == "metal.order":
                orders += 1
            # A raid reports the number of soldiers left at the mine.
            # Dispatch uses the same verb when it withholds workers.
            elif action == "metal.hold" and "n" in fields:
                holds += 1
            elif action == "metal.work":
                crew += 1
        elif player != seat and verb == "building.lost" and body.startswith("unit=b_guard_tower_"):
            # Lost sight, an upgrade and a demolished foundation do not count.
            f = game_log.kv(body)
            if f.get("built") == "1" and f.get("last_owner") == str(seat):
                losses += 1
                tower = int(f["id"])
                if tower in targets:
                    destroyed.add(targets[tower])
    return dict(metal_raids=raids, first_metal_ms=first, guarded_raids=guarded, siege_orders=orders,
                tower_attacks=attacks, with_siege=siege, with_ship=ships, assaults_abandoned=retreats,
                distinct_targets=len(set(targets.values())), targets_destroyed=len(destroyed),
                enemy_towers_destroyed=losses, mine_guards=holds, crew_orders=crew,
                lost_miners=miners[seat], enemy_lost_miners=miners[3 - seat])


def metal_summary(values, log, seat, end):
    result = metal_counts(game_log.path_lines(log), seat, end)
    for prefix in ("", "enemy_"):
        for key in ("gold", "iron", "low_metal_samples", "copper_plus_samples"):
            result[prefix + key] = values[prefix + key]
        result[prefix + "metal"] = sum(int(values[prefix + key]) for key in ("gold", "iron"))
    return result


RECENT_MS = 10 * 60000


def deliveries(lines, seat, end, values, *, recent_prices=None, start_ms=0):
    """Separate deposits from other credits, optionally tracing the last ten minutes too."""
    resources = local_bank.duel.RESOURCES
    recent = {player: Counter() for player in (1, 2)}
    # A resume inherits the game clock but starts new accounting.
    start = end - RECENT_MS
    complete = start >= start_ms
    loads = {player: dict.fromkeys(resources, 0) for player in (1, 2)}
    traced, finished = set(), set()
    cutoff = f"EE-GAME {end} p"
    for line in lines:
        # A receipt later in the log at the same millisecond belongs to
        # the next sample. Stop separately for each player's counters.
        if line.startswith(cutoff):
            _, _, owner, event, *_ = line.split(maxsplit=4)
            if event == "sample" and owner in ("p1", "p2"):
                finished.add(int(owner[1]))
            if len(finished) == 2:
                break
            continue
        if not line.startswith("EE-AI "):
            continue
        death = recent_prices is not None and complete and ".death unit=" in line
        if not death and " - deposit " not in line and " cp start " not in line:
            continue
        _, ms, owner, source, event, body = line.split(maxsplit=5)
        if owner not in ("p1", "p2"):
            continue
        player = int(owner[1])
        if player in finished or int(ms) > end:
            continue
        if death:
            match = local_bank.exchange.DEATH.match(f"{source} {event} {body}")
            if match and int(ms) > start:
                local_bank.exchange.charge(recent[player], match[1], recent_prices)
            continue
        fields = game_log.kv(body)
        if (source, event) == ("cp", "start"):
            if "deposits" in fields.get("exp", "").split(","):
                traced.add(player)
        elif (source, event) == ("-", "deposit"):
            # Only the live credit includes the drop site's bonus. The
            # gatherer's carried amount can be smaller.
            index, amount = int(fields["res"]) - 2, int(fields["amount"])
            if not 0 <= index < len(resources) or amount < 0:
                raise ValueError(f"invalid deposit at {ms} for {owner}")
            traced.add(player)
            loads[player][resources[index]] += amount
            if recent_prices is not None and int(ms) > start:
                recent[player]["deposited"] += amount
    if finished != {1, 2}:
        raise ValueError(f"missing end sample for deliveries at {end}")
    result = {}
    for player, prefix in ((seat, ""), (3 - seat, "enemy_")):
        credited = int(values[prefix + "gathered"])
        if player not in traced and (credited or not traced):
            raise ValueError(f"missing deposit trace for p{player}, run with EE_AI_EXP=deposits,spending")
        deposited = sum(loads[player].values())
        if deposited > credited or any(prefix + k in values and amount > int(values[prefix + k])
                                       for k, amount in loads[player].items()):
            raise ValueError(f"deposits exceed sampled income for p{player}")
        result.update({prefix + "deposited_" + k: amount for k, amount in loads[player].items()})
        result[prefix + "deposited"] = deposited
        result[prefix + "other_income"] = credited - deposited
        if recent_prices is not None:
            # A short log has no complete ten-minute interval. Never
            # extrapolate a partial opening to the full window.
            for key, label in (("deposited", "deposited"), ("military", "military_cost")):
                result["recent_" + prefix + label] = recent[player][key] if complete else None
    result["deposit_net_advantage"] = (int(values["net_advantage"]) - result["other_income"]
                                       + result["enemy_other_income"])
    return result


def balances_at(samples, end):
    """Keep the stock and surviving asset value at the paired cutoff, even if the game continues."""
    matches = [row for ms, row in samples if ms == end]
    if len(matches) != 1:
        raise ValueError(f"expected one balance sample at {end} ms")
    row, = matches
    stock = game_log.five(row["stock"])
    result = {"stock_" + resource: amount
              for resource, amount in zip(food_supply.RESOURCES, stock, strict=True)}
    return dict(result, value=int(row["value"]), economy=int(row["value"]) + sum(stock))


def describe(row, log, seat, label, *, withdrawals=False, metal=False, fishing=False, supply=False,
             deposits=False, balances=False):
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
    if metal:
        record.update(metal_summary(values, log, seat, end))
    if fishing:
        record.update(fisheries.summary(game_log.path_lines(log), seat, end))
    if withdrawals or supply:
        record.update(worker_counts(log, seat, samples[seat], end, withdrawals=withdrawals, supply=supply))
    if deposits:
        record.update(deliveries(game_log.path_lines(log), seat, end, values))
    if balances:
        record.update(balances_at(samples[seat], end))
    if "cap_sample_ms" in values:
        # Full games can continue long after the first defeat. Keep the
        # final state separate from the matched sample, in the same seat.
        for key, value in values.items():
            if key.startswith(("cap_", "enemy_cap_")) or key in (
                "civ", "enemy_civ", "enemy_epoch", "copper_ms", "dark_ms", "middle_ms",
                "fishing_food", "enemy_fishing_food", "enemy_lost_boats",
                "enemy_bronze_ms", "enemy_dark_ms", "enemy_middle_ms",
            ):
                record[key] = value
    return record


def control_folder(config):
    # A duel may have saved multiple times, including before the selected epoch.
    matches = [p.parent for p in Path(config["source"]).glob("resume-*/verified.json")
               if json.loads(p.read_text()) == config["checkpoint"]]
    if len(matches) != 1:
        raise ValueError(f"expected one matching verified checkpoint in {config['source']}")
    return matches[0]


def collect(trials, *, withdrawals=False, metal=False, fishing=False, supply=False, deposits=False):
    options = dict(withdrawals=withdrawals, metal=metal, fishing=fishing, supply=supply, deposits=deposits)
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
        # Two saves can end at the same time. Each seat also needs its
        # own control, even when both trials start from the same save.
        pair = int(base["seed"]), int(base["last_sample_ms"]), int(base["first_sample_ms"]), seat
        original = describe(base, control_folder(config) / "game.log", seat, "control", **options)
        if records.setdefault((*pair, ""), original) != original:
            raise ValueError(f"different controls for {pair}")
        if (*pair, label) in records:
            raise ValueError(f"duplicate {label} for {pair}")
        records[(*pair, label)] = describe(trial, folder / "game.log", seat, label, **options)
    return [records[key] for key in sorted(records)]


def modules(folder, seat):
    """Staged hashes are recorded before the seat-specific module rename."""
    prefix = local_bank.duel.ENGINES[seat - 1] + "/"
    hashes = json.loads((folder / "scripts/sources.json").read_text())["hashes"]
    return {k.removeprefix(prefix): v for k, v in hashes.items() if k.startswith(prefix)}


def paired_positions(banks, seeds, swaps=()):
    """Yield a seat and its matched positions, using one cutoff per seed across all policies."""
    roots = {label: Path(root) for label, root in banks}
    other = {label: Path(root) for label, root in swaps}
    if not roots or len(roots) != len(banks) or "" in roots or "control" in roots:
        raise ValueError("choose distinct names for the changed policies")
    if len(other) != len(swaps) or (other and other.keys() != roots.keys()):
        raise ValueError("supply one return game for every policy")
    if len(set(seeds)) != len(seeds):
        raise ValueError("duplicate seed")
    prices = local_bank.exchange.prices()
    for seed in seeds:
        games = [root / str(seed) / side for root in roots.values() for side in local_bank.POLICIES]
        games.extend(root / str(seed) for root in other.values())
        end = min(json.loads((game / "economy.json").read_text())["last_seconds"] for game in games)
        reference = None
        positions = {1: {}, 2: {}}
        for label, root in roots.items():
            base, trial = local_bank.paired(root, seed, prices, at_seconds=end)
            if any(base[key] != trial[key] for key in ("first_sample_ms", "last_sample_ms")):
                raise ValueError(f"mismatched sample times on seed {seed}")
            control = root / str(seed) / "control"
            identity = (base, json.loads((control / "config.json").read_text()),
                        json.loads((control / "scripts/sources.json").read_text())["hashes"])
            if reference is None:
                reference = identity
                positions[1]["control"] = (base, control)
                if other:
                    if modules(control, 1) != modules(control, 2):
                        raise ValueError(f"different control scripts across seats for seed {seed}")
                    positions[2]["control"] = (base, control)
            elif identity != reference:
                raise ValueError(f"different controls for seed {seed}")
            first = root / str(seed) / "candidate"
            positions[1][label] = (trial, first)
            if other:
                second = other[label] / str(seed)
                if modules(first, 1) != modules(second, 2):
                    raise ValueError(f"different {label} scripts across seats for seed {seed}")
                _, reverse = local_bank.paired_folders(control, second, seed, prices, end, candidate_seat=2)
                if any(base[key] != reverse[key] for key in ("first_sample_ms", "last_sample_ms")):
                    raise ValueError(f"mismatched return sample times on seed {seed}")
                positions[2][label] = (reverse, second)
        for seat, pairs in positions.items():
            if pairs:
                yield seat, pairs


def full_games(banks, seeds, swaps=(), *, withdrawals=False, metal=False, fishing=False, supply=False, deposits=False):
    """Use one cutoff per seed across all policies, even if one loses early."""
    options = dict(withdrawals=withdrawals, metal=metal, fishing=fishing, supply=supply, deposits=deposits)
    return [describe(row, folder / "game.log", seat, name, **options)
            for seat, pairs in paired_positions(banks, seeds, swaps)
            for name, (row, folder) in pairs.items()]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--trial", action="append", nargs=2, metavar=("LABEL", "FOLDER"),
                        help="label and local_trial.py result directory, repeat for each comparison")
    source.add_argument("--bank", action="append", nargs=2, metavar=("LABEL", "FOLDER"),
                        help="local_bank.py results, repeat for policies sharing the same control")
    parser.add_argument("--swap", action="append", nargs=2, metavar=("LABEL", "FOLDER"), default=[],
                        help="one folder of local_duel.py --candidate-seat 2 games by seed for each bank")
    parser.add_argument("--seeds", type=int, nargs="+", help="seeds to score with --bank")
    parser.add_argument("--withdrawals", action="store_true", help="include worker recalls and low gathering samples")
    parser.add_argument("--metal", action="store_true", help="include mining losses, metal income and tower attacks")
    parser.add_argument("--fishing", action="store_true", help="include ship orders, fishing losses and returns")
    parser.add_argument("--supply", action="store_true", help="include resource shortages, field and mine returns")
    parser.add_argument("--deposits", action="store_true", help="separate delivered resources from other credits on both sides")
    args = parser.parse_args()
    if bool(args.bank) != bool(args.seeds) or (args.swap and not args.bank):
        parser.error("use --bank and --seeds together, optionally with --swap")
    options = dict(withdrawals=args.withdrawals, metal=args.metal, fishing=args.fishing, supply=args.supply,
                   deposits=args.deposits)
    if args.bank:
        rows = full_games(args.bank, args.seeds, args.swap, **options)
    else:
        rows = collect(args.trial, **options)
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
