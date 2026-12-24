"""Separate enemy-attributed losses from other removals, including gates and walls."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import building_pressure
import copper_panel as panel

BANK = panel.audit.bank
KINDS = ("barrier", "tower", "town", "field", "production", "support", "dock", "other")


def kind(name):
    if name.startswith(("b_wall_", "b_gate_")):
        return "barrier"
    if name.startswith("b_guard_tower") or name == "b_priest_tower":
        return "tower"
    if name in ("b_capitol", "b_town_center", "b_settlement"):
        return "town"
    if name in ("b_granary", "b_granary_improved", "b_farm", "b_robotic_farm"):
        return "field"
    if name in building_pressure.PRODUCTION:
        return "production"
    if name in building_pressure.SUPPORT:
        return "support"
    if name == "b_dock":
        return "dock"
    return "other"


def losses(lines, seat, end, *, completed=False):
    """Require individual removal records through the scored sample. The last attacker can be unknown."""
    scores = Counter()
    for line in lines:
        if line.startswith(f"EE-GAME {end} p{seat} sample "):
            break
        if f" p{seat} cp building.lost " not in line:
            continue
        m = BANK.TRACE.match(line)
        if not m or int(m[1]) > end:
            raise ValueError("building loss outside its sample")
        loss = BANK.BUILDING_LOST.match(m[3])
        if not loss:
            raise ValueError("missing building class")
        if int(loss[1]) not in BANK.building_classes():
            continue
        d = panel.audit.LOG.kv(m[3])
        category = kind(d["unit"])
        built = int(d["built"])
        if built not in (0, 1):
            raise ValueError("unexpected construction state")
        scores["removed"] += 1
        scores["walls_gates"] += category == "barrier"
        if int(d["last_owner"]) != 3-seat:
            scores["other_removals"] += 1
            scores["other_barriers"] += category == "barrier"
            continue
        scores["attributed"] += 1
        scores["unfinished"] += 1-built
        scores["hit_"+category] += 1
        if category != "barrier":
            scores["non_barriers"] += 1
            scores["completed_non_barriers"] += built
            if completed and built:
                if category == "field":
                    category = "granary" if d["unit"].startswith("b_granary") else "farm"
                scores["completed_"+category] += 1
    else:
        raise ValueError("missing final sample")
    fields = ["removed", "walls_gates", "other_removals", "other_barriers", "attributed", "unfinished",
              "non_barriers", "completed_non_barriers", *("hit_"+key for key in KINDS)]
    if completed:
        categories = ("farm", "granary", *(k for k in KINDS if k not in ("barrier", "field")))
        fields.extend("completed_"+k for k in categories)
    return {k: scores[k] for k in fields}


def breakdown(lines, row, *, completed=False, both=False):
    """Reconcile each player's losses at the same sample, keeping attribution separate."""
    seat, stop = int(row["seat"]), int(row["sample_ms"])
    if both and iter(lines) is lines:
        lines = list(lines)
    out = {}
    for i, prefix in enumerate(("", "enemy_") if both else ("",)):
        counts = losses(lines, 3-seat if i else seat, stop, completed=completed)
        if int(row[prefix+"lost_buildings"]) != counts["removed"]:
            raise ValueError(f"incomplete building loss breakdown on {row['seed']} for {row['policy']} p{seat}")
        out.update({prefix+k: v for k, v in counts.items()})
    return out


def report(root, games, *, completed=False, both=False):
    for row in games:
        info = {key: row[key] for key in ("seed", "seat", "policy", "offset", "sample_ms")}
        path = root/f"rng{row['policy']}{int(row['offset']):02d}"/row["seed"]/"game.log"
        yield info | breakdown(panel.audit.LOG.path_lines(path), row, completed=completed, both=both)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("games", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--completed", action="store_true", help="split finished non-barriers by type of building")
    p.add_argument("--both", action="store_true", help="include the opponent at the same sample")
    args = p.parse_args()
    games = panel.stats.read([args.games])
    panel.write(args.output, list(report(args.root, games, completed=args.completed, both=args.both)))
