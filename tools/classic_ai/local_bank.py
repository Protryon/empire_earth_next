"""Paired Classic duels in the local seat. Compare the same interval on each seed.

The control and candidate each play one full opening as player one against the
same ordinary Classic opponent. Either side of the comparison can use an overlay.
Run again with --report-only to regenerate the CSV from the saved games.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import csv
from functools import cache
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange
import local_duel as duel
import pilot_metrics
import tech_audit

POLICIES = ("control", "candidate")
TRACE = re.compile(r"EE-AI (\d+) p([12]) (.*)")
DISTANCE_BANDS = duel.game_log.DISTANCE_BANDS
UNIT_LOST = re.compile(r"(?:next|-) next\.event kind=unit_lost cls=(\d+) n=(\d+)\b")
BUILDING_LOST = re.compile(r"cp building\.lost .*?\bcls=(\d+)\b")
BUILDING_LOSSES = ("lost_farms", "lost_granaries", "lost_settlements", "lost_temples", "lost_other_buildings")
COPPER_COUNTS = ("copper_plus_samples", "no_strength_samples", "no_workers_samples",
                 "low_metal_samples", "no_strength_low_metal_samples")
TRAIN = re.compile(r"next next.cmd train n=\d+ a=(\d+) .*?\bresult=ok\b")
BUILD = re.compile(r"next next\.cmd build n=\d+ a=(\d+) .*?\bresult=ok\b")
TRIPS = re.compile(r"cp trips mean=(?:-?\d+/){4}(-?\d+) n=(?:\d+/){4}(\d+) far=(?:\d+/){4}(\d+)\b")
IRON_COUNTS = ("iron_distance_samples", "iron_distance_sum", "iron_far_samples")
CLASSIC = re.compile(r"(?:next|-) next\.print classic_lua (\S+) (\S+)")
ACTIVITY = {"scout.dog": "dog_scouts", "siege.respond": "siege_responses", "militia.screen": "retreat_covers"}
IRON_ORDER = ("settlement.order", "resource=iron")
SITE = re.compile(r"\bx=(\d+) y=(\d+)\b")
ORDERS = {IRON_ORDER: "iron_storage_orders"}
FIRST_ORDER = {"inf02_spearman": "first_spear_ms", "s02_fishing_boat_stone": "first_boat_ms"}
KEYS = ("gathered", "economy", "stock", "workers", "boats", "working", "idle", "army", "strength", "towers",
        "buildings", "lost_citizens", "lost_army", "lost_buildings", "food", "wood", "stone", "gold", "iron")


@cache
def opening_orders():
    return {tech: FIRST_ORDER[name] for tech, (name, _) in tech_audit.read_tree().items() if name in FIRST_ORDER}


@cache
def fishing_classes():
    # CAT_NAVAL_CITIZEN in the simulator includes all fishing boat upgrades.
    with exchange.TREE.with_name("dbobjects.csv").open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        return {row["row"] for row in rows if int(row["mCategory"]) == 0x16}


@cache
def building_classes():
    """Map the trace's object row to a loss column, including unfinished foundations."""
    # ee_sim::world::game_log::Kind::building and units::kinds (land buildings and fortresses).
    categories = {2, 0x13, 0x15, 0x18, 0x19, 0x1d, 0x1e, 0x20}
    names = {"b_farm": "lost_farms", "b_robotic_farm": "lost_farms",
             "b_granary": "lost_granaries", "b_granary_improved": "lost_granaries",
             "b_settlement": "lost_settlements", "b_temple": "lost_temples"}
    with exchange.TREE.with_name("dbobjects.csv").open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        return {int(row["row"]): names.get(row["id"], "lost_other_buildings")
                for row in rows if int(row["mCategory"]) in categories}


def death_distance(event):
    return duel.game_log.death_location(event)["band"]


def count_action(side, time, action, arg):
    """Count dispatches once, excluding later progress and completion messages."""
    if key := ACTIVITY.get(action) or ORDERS.get((action, arg)):
        side[key] += 1
    elif action == "spear.party":
        side.setdefault("first_party_ms", time)
    elif action == "army.raid" and arg.startswith("sent=") and arg[5:].isdigit():
        side["raids_sent"] += 1
        side["largest_raid"] = max(side["largest_raid"], int(arg[5:]))


def events(path, end, samples, prices):
    """Use the exact EE-GAME sample time for orders, deposits and replacement costs."""
    sides = {1: Counter(), 2: Counter()}
    iron_sites = {1: Counter(), 2: Counter()}
    removed = {1: Counter(), 2: Counter()}
    notified = {1: Counter(), 2: Counter()}
    sampled = set()
    cutoff = re.compile(rf"EE-GAME {end} p([12]) sample ")
    for line in duel.game_log.path_lines(path):
        if line.startswith("EE-GAME ") and (sample := cutoff.match(line)):
            sampled.add(int(sample[1]))
            continue
        if not (event := TRACE.match(line)) or int(event[1]) > end:
            continue
        player, msg = int(event[2]), event[3]
        side = sides[player]
        if msg.startswith("- deposit "):
            side["deposits"] += 1
            pilot_metrics.count_metal_load(side, msg)
            if " res=2 " in msg:
                load = duel.game_log.kv(msg)
                if "cls" not in load:
                    side["unknown_food_source"] += 1
                elif load["cls"] in fishing_classes():
                    side["fishing_food"] += int(load["amount"])
        elif trips := TRIPS.match(msg):
            # The fifth entry is iron. The trace rounds each snapshot's mean.
            distance, count, far = map(int, trips.groups())
            side["iron_distance_samples"] += count
            side["iron_distance_sum"] += distance * count
            side["iron_far_samples"] += far
        elif action := CLASSIC.match(msg):
            command = action.groups()
            count_action(side, int(event[1]), *command)
            if command == IRON_ORDER and (site := SITE.search(msg)):
                iron_sites[player][site.groups()] += 1
        elif build := BUILD.match(msg):
            # A historical build.start can mean a request was dropped.
            if building_classes().get(int(build[1])) == "lost_temples":
                side["temple_starts"] += 1
        elif train := TRAIN.match(msg):
            if key := opening_orders().get(int(train[1])):
                side.setdefault(key, int(event[1]))
        elif building := BUILDING_LOST.match(msg):
            # A delete command can remove a foundation after the sample
            # without advancing the game clock. It belongs to the next sample.
            if player in sampled and int(event[1]) == end:
                continue
            if key := building_classes().get(int(building[1])):
                removed[player][key] += 1
        elif lost := UNIT_LOST.match(msg):
            if key := building_classes().get(int(lost[1])):
                notified[player][key] += int(lost[2])
        elif death := exchange.DEATH.match(msg):
            name = death[1]
            exchange.charge(side, name, prices)
            if name in ("citizen", "boat"):
                side["lost_" + name] += 1
                # Garrison upgrades consume citizens off the map and can
                # appear as deaths. Preserve the full replacement cost.
                if name == "citizen":
                    if duel.game_log.off_map_citizen(msg):
                        side["land_off_map"] += 1
                    elif f" killer={3 - player}:" in msg:
                        side["land_combat_deaths"] += 1
                        side[death_distance(msg)] += 1
            elif name != "pathpoint":
                side["lost_army"] += 1
    for i, side in sides.items():
        # Lua can receive a pre-save loss after loading, or hear about a
        # removal after the scoring cutoff. Prefer the removal timestamp.
        # Older logs have only the batched notifications.
        if samples[i]["lost_buildings"]:
            side.update(removed[i] or notified[i])
        # Don't treat an order with missing coordinates as a unique site.
        sites = iron_sites[i]
        if sum(sites.values()) == side["iron_storage_orders"]:
            side["iron_repeat_orders"] = side["iron_storage_orders"] - len(sites)
            side["iron_max_site_orders"] = max(sites.values(), default=0)
        if side["lost_citizen"] + side["lost_boat"] != samples[i]["lost_citizens"]:
            raise ValueError(f"p{i} worker losses disagree with trace in {path}")
        if side["lost_army"] != samples[i]["lost_army"]:
            raise ValueError(f"p{i} army losses disagree with trace in {path}")
        side["net"] = samples[i]["gathered"] - side["military"] - side["worker"] - side["support"]
    return sides


def outcome(report):
    if report["outcome"] == "time-cap":
        return "cap"
    if report["outcome"] != "game-end":
        raise ValueError(f"unexpected outcome {report['outcome']}")
    return {(1,): "win", (2,): "loss"}.get(tuple(report["winners"]), "draw")


def copper_counts(series, until):
    """Count sampled shortages, including recoveries before the final position."""
    counts = dict.fromkeys(COPPER_COUNTS, 0)
    for index, sample in series.items():
        if index > until or sample["epoch"] < 2:
            continue
        # One full-price Spearman costs 30 iron and a Simple Bowman 30 gold.
        # Count the shortage only when neither resource has a gatherer.
        low = (sample["stock_gold"] < 30 and sample["stock_iron"] < 30
               and sample["gather_gold"] == sample["gather_iron"] == 0)
        counts["copper_plus_samples"] += 1
        counts["no_strength_samples"] += sample["strength"] == 0
        counts["no_workers_samples"] += sample["workers"] == 0
        counts["low_metal_samples"] += low
        counts["no_strength_low_metal_samples"] += low and sample["strength"] == 0
    return counts


def row(folder, seed, policy, until, prices):
    fields = []
    _, players, series, epochs = duel.read(folder / "game.log", fields=fields)
    result = position(folder, seed, policy, until, prices, players, series, epochs)
    result.update(first_sample_ms=series[1][0]["ms"], last_sample_ms=series[1][until]["ms"])
    # The last regular sample describes the outcome. A town can still
    # collapse after the shared cutoff. Preserve cap-only columns for
    # the older reports that summarize timeouts separately.
    last = max(t for t, sample in series[1].items() if sample["ms"] <= result["end_ms"])
    capped = result["result"] == "cap"
    result["finish_sample_ms"] = series[1][last]["ms"]
    result["cap_sample_ms"] = result["finish_sample_ms"] if capped else None
    has_fields = any(e["event"] in ("granary", "fields") for e in fields)
    for player, prefix in ((1, ""), (2, "enemy_")):
        for key in ("workers", "boats", "buildings", "army", "strength", "epoch"):
            final = series[player][last][key]
            result[prefix + "finish_" + key] = final
            result[prefix + "cap_" + key] = final if capped else None
        # Only a full opening has the first planting at each site.
        # Leave these cells blank for logs without field instrumentation.
        counts = duel.game_log.field_summary(fields, player, series[player][until]["ms"])
        for key, value in counts.items():
            observed = bool(fields) if key == "granary_deferrals" else has_fields
            result[prefix + key] = value if observed else None
    return result


def position(folder, seed, policy, until, prices, players, series, epochs):
    report = duel.copper.read_result(folder)
    samples = {i: series[i][until] for i in (1, 2)}
    sides = events(folder / "game.log", samples[1]["ms"], samples, prices)
    data = dict(seed=seed, policy=policy, seconds=until * 30, end_ms=report["game_ms"], result=outcome(report))
    for i, prefix in ((1, ""), (2, "enemy_")):
        bonuses = players[i].get("upgrades", "").split(",")
        data[prefix + "civ"] = players[i]["civ"]
        data[prefix + "spear_discount"] = "infantry_spear_melee.cost" in bonuses
        data[prefix + "expansionism"] = "special_powers.expansionism" in bonuses
        for key in (*KEYS, "gatherer_minutes", "income_per_gatherer_minute", "epoch"):
            data[prefix + key] = samples[i][key]
        for epoch, label in enumerate(("stone", "copper", "bronze", "dark", "middle"), 1):
            data[prefix + label + "_ms"] = epochs[i].get(epoch)
        side = sides[i]
        for key in (*FIRST_ORDER.values(), "first_party_ms"):
            data[prefix + key] = side.get(key)
        for key in pilot_metrics.DEPOSITS:
            data[prefix + key] = side[key] if side["deposits"] else None
        known = side["deposits"] and not side["unknown_food_source"]
        data[prefix + "fishing_food"] = side["fishing_food"] if known else None
        for key in (*IRON_COUNTS, "iron_repeat_orders", "iron_max_site_orders"):
            data[prefix + key] = side.get(key)
        for key in (*ACTIVITY.values(), *ORDERS.values(), "temple_starts", "raids_sent", "largest_raid"):
            data[prefix + key] = side[key]
        for key in DISTANCE_BANDS:
            data[prefix + key] = side[key]
        # Never turn a partial breakdown into zeros.
        complete = sum(side[key] for key in BUILDING_LOSSES) == samples[i]["lost_buildings"]
        for key in BUILDING_LOSSES:
            data[prefix + key] = side[key] if complete else None
        for key, value in copper_counts(series[i], until).items():
            data[prefix + key] = value
        data.update({prefix + "lost_land": side["lost_citizen"], prefix + "lost_boats": side["lost_boat"],
                     prefix + "land_combat_deaths": side["land_combat_deaths"],
                     prefix + "land_off_map": side["land_off_map"],
                     prefix + "worker_cost": side["worker"], prefix + "military_cost": side["military"],
                     prefix + "support_cost": side["support"], prefix + "net": side["net"]})
    data.update(exchange.balance(sides[1], sides[2]))
    return data


def paired(out, seed, prices, at_seconds=None):
    control, candidate = (out / str(seed) / label for label in POLICIES)
    return paired_folders(control, candidate, seed, prices, at_seconds)


def paired_folders(control, candidate, seed, prices, at_seconds=None, *, candidate_seat=1):
    """Check which seat changed. Both rows still report player one first."""
    folders = (control, candidate)
    configs = [json.loads((folder / "config.json").read_text()) for folder in folders]
    if candidate_seat not in (1, 2) or configs[1].get("candidate_seat", 1) != candidate_seat:
        raise ValueError(f"seed {seed} mismatched candidate seat")
    for key in ("exe", "overlay", "seconds", "switches", "seeds", "civ", "opponent_civ", "common", "resources"):
        if configs[0].get(key) != configs[1].get(key):
            raise ValueError(f"seed {seed} mismatched {key}")
    if configs[0].get("local_player_limits", False) != configs[1].get("local_player_limits", False):
        raise ValueError(f"seed {seed} mismatched local player limits")
    if (folders[0] / "scripts/ais.json").read_bytes() != (folders[1] / "scripts/ais.json").read_bytes():
        raise ValueError(f"seed {seed} mismatched AI manifests")
    # Compare what was actually staged, including inherited modules and
    # overlays with different paths but identical content.
    sources = [json.loads((folder / "scripts/sources.json").read_text())["hashes"] for folder in folders]
    for seat, engine in enumerate(duel.ENGINES, 1):
        base, trial = [{k: v for k, v in s.items() if k.startswith(engine + "/")} for s in sources]
        changed = base != trial
        if not base or not trial or changed != (seat == candidate_seat):
            raise ValueError(f"seed {seed} expected unchanged opponent and distinct candidate scripts ({engine})")
    metadata = [json.loads((folder / "economy.json").read_text()) for folder in folders]
    for key in ("map", "towns", "local_civ", "upgrades", "enemy_civ", "enemy_upgrades"):
        if metadata[0].get(key) != metadata[1].get(key):
            raise ValueError(f"seed {seed} mismatched {key}")
    if configs[0]["seeds"] != [seed] or int(metadata[0]["map"]["seed"]) != seed:
        raise ValueError(f"wrong seed in {folders}")
    until = min(meta["last_seconds"] for meta in metadata) // 30
    if at_seconds is not None:
        until = min(until, at_seconds // 30)
    if until < 1:
        raise ValueError(f"seed {seed} has no common interval")
    return [row(folder, seed, label, until, prices) for folder, label in zip(folders, POLICIES, strict=True)]


def farm_report(rows):
    """Pool sites and observations so a small farm doesn't count as much as a large one."""
    missing = sum(r["granary_sites"] is None for r in rows)
    if missing:
        return f"no field records in {missing}/{len(rows)} games"

    def total(key):
        return sum(r[key] for r in rows)

    sites, plots = total("granary_sites"), total("initial_plots")
    built, staffed = total("built_farm_samples"), total("staffed_farm_samples")
    mean = f"{plots / sites:.2f}" if sites else "n/a"
    percent = f"{staffed / built:.1%}" if built else "n/a"
    previews = total("granary_previews")
    comparison = f", {total('matching_previews')}/{previews} previews matched" if previews else ""
    deferred = total("granary_deferrals")
    delays = f", Granary deferrals={deferred}" if deferred else ""
    return (f"{plots} plots at {sites} sites ({mean} per site, {total('sites_7_plus')} with 7+, "
            f"{total('sites_3_or_less')} with 0-3), {staffed}/{built} staffed ({percent}), "
            f"{total('unfinished_farm_samples')} unfinished observations{comparison}{delays}")


def summarize(out, seeds, at_seconds=None):
    prices = exchange.prices()
    pairs = [paired(out, seed, prices, at_seconds) for seed in seeds]
    name = f"positions-{at_seconds}.csv" if at_seconds else "positions.csv"
    with (out / name).open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=pairs[0][0], lineterminator="\n")
        writer.writeheader()
        for pair in pairs:
            writer.writerows(pair)
    for label, rows in zip(POLICIES, zip(*pairs, strict=True), strict=True):
        print(label, dict(Counter(row["result"] for row in rows)),
              "Bronze", sum(r["bronze_ms"] is not None for r in rows),
              "Dark Age", sum(r["dark_ms"] is not None for r in rows),
              "Middle Ages", sum(r["middle_ms"] is not None for r in rows))
        caps = [r for r in rows if r["result"] == "cap"]
        if caps:
            print(label, "at time limit", len(caps), "games, no land workers", sum(r["cap_workers"] == 0 for r in caps),
                  "no buildings", sum(r["cap_buildings"] == 0 for r in caps),
                  "no military strength", sum(r["cap_strength"] == 0 for r in caps))
        print(label, "farms", farm_report(rows))
    for key in (*KEYS, "lost_land", "lost_boats", "land_combat_deaths", *DISTANCE_BANDS, "land_off_map", *COPPER_COUNTS,
                "enemy_lost_citizens", "enemy_land_combat_deaths", "enemy_gathered", "enemy_strength",
                "military_exchange", "net_advantage"):
        delta = [candidate[key] - control[key] for control, candidate in pairs]
        print(f"{key:20s} total {sum(delta):+8d}  up {sum(x > 0 for x in delta)}  down {sum(x < 0 for x in delta)}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    p.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--seconds", type=int, default=5310)
    duel.add_civilization(p)
    p.add_argument("--opponent-civ")
    duel.add_player_limits(p)
    duel.add_incumbent(p)
    p.add_argument("--control", type=Path)
    p.add_argument("--candidate", type=Path)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--reuse", type=Path, action="append", default=[], metavar="BANK",
                   help="reuse matching games from either side of a previous local bank, repeat for more banks")
    p.add_argument("--report-only", action="store_true")
    p.add_argument("--at-seconds", type=int, help="cap paired samples at this 30-second boundary, retaining final "
                   "outcomes and epoch times, and write positions-SECONDS.csv")
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or args.seconds < 30 or args.jobs < 1:
        p.error("use distinct seeds, a positive job count and at least 30 game seconds")
    if args.at_seconds is not None and (args.at_seconds < 30 or args.at_seconds % 30):
        p.error("--at-seconds must be a positive multiple of 30")
    if not args.report_only:
        if args.control == args.candidate:
            p.error("supply a distinct --control or --candidate overlay")
        args.out.mkdir(parents=True)

        def play(task):
            seed, label = task
            trial = argparse.Namespace(**vars(args))
            trial.out = args.out / str(seed) / label
            trial.seed, trial.candidate, trial.reference = seed, getattr(args, label), None
            previous = (root / str(seed) / side for root in args.reuse for side in POLICIES)
            duel.play(trial, common=args.incumbent, reuse=previous)
            print(seed, label, "complete", flush=True)

        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            list(pool.map(play, ((seed, label) for seed in args.seeds for label in POLICIES)))
    summarize(args.out, args.seeds, args.at_seconds)


if __name__ == "__main__":
    main()
