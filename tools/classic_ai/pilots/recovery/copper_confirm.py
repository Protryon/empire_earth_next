"""Confirm a frozen policy in both Classic seats without pooling their starting positions."""
import argparse
from collections import Counter
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_battle_losses as battles
import copper_influence as influence
import copper_openings as opening
import copper_panel as panel
import copper_seats as seats
import copper_structures as structures
import response_orders as response

OFFSETS = (0, 1, 5, 10)
PATCHES = {"call": "militia.lua", "shade": "lib/groups.lua", "mining": "research.lua", "paymine": "research.lua",
           "fed": "civ.lua", "nearhand": "lib/groups.lua", "weapons": "lib/groups.lua", "jobpay": "units.lua",
           "screenwall": "build.lua", "bridge": "units.lua", "livegun": "units.lua"}
OBSERVATIONS = {"mining": "mining.request", "paymine": "mining.request", "fed": "repair.supply",
                "jobpay": ("budget.target", "budget.offer"), "bridge": "guard.rearm", "screenwall": "fort.face"}
LATE_AGES = {"mining", "paymine", "fed", "nearhand", "weapons", "jobpay", "bridge", "screenwall", "livegun"}
SIEGE = ("guns_paid", "reserve_orders", "guns_trained", "guns_dead", "shot_fort", "shot_tower",
         "gun_hits", "gun_hitpoints", "gun_damage_received", "passages")
KILLERS = ("tower", "building", "naval", "troop", "civilian", "other")


def calls(lines, seat, end):
    """Require an accepted attack and the frozen trigger values at every recorded interception."""
    last = sent = None
    count = 0
    accepted = 0
    for ms, verb, text in response.metal_crews.events(lines, seat, end):
        if verb == "next.cmd":
            if sent:
                raise ValueError("missing approach before the next command")
            last = (ms, response.game_log.kv(text)) if text.startswith("attack ") else None
        elif verb == "next.print" and text.startswith("classic_lua militia.intercept "):
            if sent or not last or last[0] != ms:
                raise ValueError("intercept without its own attack")
            sent = response.game_log.kv(text)
        elif verb == "next.print" and text.startswith("classic_lua militia.approach "):
            m = response.game_log.kv(text)
            if last is None or last[0] != ms or not sent:
                raise ValueError("no matching attack receipt")
            order = last[1]
            if (order["a"] != m["id"] or order["result"] != "ok" or not 0 < int(order["n"]) <= int(m["ready"])
                    or sent["sent"] != order["n"] or sent["at"] != m["at"] or sent["raiders"] != m["raiders"]
                    or not 6 <= int(m["raiders"]) <= 12 or not 0 <= int(m["nearby"]) < 3
                    or not 3 <= int(m["ready"]) <= min(8, int(m["available"]))
                    or not 2 <= int(m["idle"]) <= int(m["available"])):
                raise ValueError("dispatch did not match the frozen rule")
            last = sent = None
            count += 1
            accepted += int(order["n"])
    metrics = response.intervals(lines, seat, end)
    if sent or metrics["calls"] != count:
        raise ValueError("missing a call")
    return dict(**metrics, accepted=accepted)


def military(lines, row, prices, ships):
    """Reconcile both armies at the sample time before separating each killer class."""
    losses = {True: Counter(), False: Counter()}
    for _, own, cost in battles.observe(lines, row["seat"], row["sample_ms"], prices, ships):
        losses[own].update(cost)
    out = {}
    for own, prefix in ((True, ""), (False, "enemy_")):
        battles.check(losses[own], row, prefix)
        for kind in KILLERS:
            out[prefix+"military_to_"+kind] = losses[own][kind]
    return out


def compare(root, seed, seat, trial="call"):
    seen = {}
    runs = [panel.audit.load(root, seed, arm, modules, i, seen, keep_openings=True)
            for arm, modules in [("home", ()), (trial, (PATCHES[trial],))] for i in OFFSETS]
    if any(g.seat != seat or g.seconds != 9000 for g in runs):
        raise ValueError("wrong player or time limit")
    rows, extra = panel.score(runs, "home", observation=OBSERVATIONS.get(trial))
    if extra:
        raise ValueError("unexpected clock difference")
    if trial != "call":
        prices = battles.exchange.prices()
        ships = battles.classes(battles.exchange.TREE.with_name("dbobjects.csv"))
    for g, row in zip(runs, rows, strict=True):
        epochs = g.game[3][g.seat]
        lines = list(panel.audit.LOG.path_lines(g.path/"game.log"))
        if trial != "call":
            events = military(lines, row, prices, ships)
            if trial == "livegun":
                import copper_fort
                events.update(copper_fort.battery_score(lines, row))
        else:
            events = calls(lines, seat, row["sample_ms"])
            if events["calls"] != (row.get("calls") or 0) or (events["calls"] and g.arm != "call"):
                raise ValueError("incorrect count on common clock")
        losses = structures.breakdown(lines, row, completed=trial != "call", both=trial != "call")
        arrived = dict(got_copper_ms=epochs.get(2), got_bronze_ms=epochs.get(3))
        if trial in LATE_AGES:
            arrived.update(got_dark_ms=epochs.get(4), got_middle_ms=epochs.get(5), got_renaissance_ms=epochs.get(6))
        yield row | events | losses | arrived


def verify(rows, expected, change):
    """Fail on missing maps, seat errors or incorrectly applied continuations."""
    if (not rows or {int(r["seed"]) for r in rows} != set(expected) or
            {r["policy"] for r in rows} != {"home", change}):
        raise ValueError("unexpected maps or policies")
    groups = seats.maps(rows, "home", change, OFFSETS, mirrored=True)
    for group in groups:
        for pairs in group:
            for a, b in pairs:
                if change in PATCHES and (a["draws"] != b["draws"] or a["roll_ms"] != b["roll_ms"]):
                    raise ValueError("mismatched Copper state")
                for row in (a, b):
                    unfinished = row["result"] == "cap" and a["result"] != b["result"]
                    if (row["result"] not in ("loss", "win", "cap", "draw") or
                            bool(row.get("final_result")) != unfinished):
                        raise ValueError("unexpected or missing extension")
                    if unfinished and (row["final_result"] not in ("loss", "win", "cap", "draw") or
                                       int(row["final_ms"]) <= int(row["end_ms"]) or
                                       min(int(row["verified_ticks"]), int(row["verified_events"])) <= 0):
                        raise ValueError("unverified extension")
    return groups


def controls(roots, seeds):
    """Changing which player records a zero draw must replay the entire control game."""
    for seed in seeds:
        left, right = (root/"rnghome00"/str(seed) for root in roots)
        if left.resolve() == right.resolve():
            raise ValueError("two different control folders required")
        panel.audit.check_replay(SimpleNamespace(path=left), right)
        ticks = (left/"ticks").read_bytes().count(b"\n")
        events = sum(1 for _ in panel.audit.extension_rows.events(left))
        if not ticks or not events:
            raise ValueError("missing mirror evidence")
        yield dict(seed=seed, mirrored_ticks=ticks, events_p1=events)


def sensitivity(groups, change, fields):
    """Apply the same pair and map omissions to the verified mirrored games, including derived metrics."""
    metrics = [*influence.METRICS, "win", "loss"]
    metrics += [k for k in ("metal", "enemy_metal", "completed_non_barriers", "completed_farm",
                            "enemy_completed_non_barriers", "military_to_tower", "dog_lost_45") if k in fields]
    pairs = {}
    # verify() checks both sets of Copper rolls. An earlier scout order
    # can change those rolls, so pair by draw count within each seat.
    for group in groups:
        for seat in group:
            for a, b in seat:
                key = tuple(int(a[k]) for k in ("seed", "seat", "offset"))
                left, right = ({k: seats.value(row, k) for k in metrics} for row in (a, b))
                pairs[key] = influence.Pair(left, right, influence.intervention("", a, b))
    return [influence.totals(change, pairs, k) for k in metrics]


def join(parts, out, expected, change, roots):
    rows = list(panel.stats.read(parts))
    rows.sort(key=lambda r: (int(r["seed"]), int(r["seat"]), int(r["offset"]), r["policy"] != "home"))
    groups = verify(rows, expected, change)
    checks = list(controls(roots, expected))
    fields = [*panel.stats.METRICS, "buildings", "enemy_buildings", "copper", "bronze", "win", "loss", "cap", "draw"]
    if change in PATCHES:
        fields.extend(["attributed", "non_barriers", "completed_non_barriers", "hit_field", "hit_town",
                       "hit_barrier", "hit_production", "hit_tower", "hit_support", "unfinished"])
        if change != "call":
            fields.extend(["completed_farm", "completed_granary", "completed_tower", "completed_town",
                           "military_cost", "enemy_military_cost", "enemy_lost_buildings",
                           "enemy_completed_non_barriers", "enemy_completed_farm", "enemy_completed_granary",
                           "enemy_completed_town", "enemy_completed_production", "enemy_completed_tower"])
            fields.extend(prefix+"military_to_"+k for prefix in ("", "enemy_") for k in KILLERS)
        if change in LATE_AGES:
            fields.extend(["metal", "enemy_metal", "dark", "middle", "renaissance"])
        if change == "livegun":
            fields.extend(SIEGE)
    else:
        fields.extend(["attacks", "solo_attacks", "explores", "dog_lost_45"])
    out.mkdir(exist_ok=True, parents=True)
    panel.write(out/"controls.csv", checks)
    panel.write(out/"games.csv", rows)
    panel.write(out/"spread.csv", [seats.summarize(groups, k) for k in fields])
    panel.write(out/"influence.csv", sensitivity(groups, change, fields))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    modes = p.add_subparsers(dest="mode", required=True)
    study = modes.add_parser("score")
    study.add_argument("root", type=Path)
    study.add_argument("seat", type=int, choices=(1, 2))
    study.add_argument("seeds", type=int, nargs="+")
    study.add_argument("--trial", choices=PATCHES, default="call")
    limits = study.add_mutually_exclusive_group(required=True)
    limits.add_argument("--longer", type=Path)
    limits.add_argument("--plan", action="store_true")
    combine = modes.add_parser("join")
    combine.add_argument("change", choices=(*PATCHES, "draft"))
    combine.add_argument("output", type=Path)
    combine.add_argument("parts", nargs="+", type=Path)
    combine.add_argument("--seeds", type=int, nargs="+", required=True)
    combine.add_argument("--controls", type=Path, nargs=2, metavar=("P1", "P2"), required=True)
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        p.error("repeated map")
    if args.mode == "join":
        join(args.parts, args.output, args.seeds, args.change, args.controls)
    else:
        games = [r for n in args.seeds for r in compare(args.root, n, args.seat, args.trial)]
        opening.output(games, dict.fromkeys(("home", args.trial), args.root), plan=args.plan, longer=args.longer)
