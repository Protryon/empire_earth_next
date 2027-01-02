"""Compare siege orders when riders interrupt an attack on multiple guard towers."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s
import score


def towers(label, seed, age, party, riders, times, facing, count, *, gap=14, fort=0, post=s.COMPOSITE):
    town = (s.TOWERS[fort],)*count + (s.BARRACKS, post) + riders
    return s.Battle(label, seed, party, town, gap=gap, facing=facing, start_epoch=age,
                    response="hunt", arrivals=(0,)+times, arrival_spacing=2)


def middle(guns):
    # The escort of the lone Trebuchet on 1982. Adding three engines
    # keeps the infantry and the defenders identical.
    return (s.TREBUCHET,)*guns + ("inf06_longsword",)*12 + (s.PIKEMAN,)*13 + (s.LONGBOW,)*9


def small():
    for guns in (1, 4):
        for count, riders, delay in ((2, 6, 34), (2, 8, 62), (3, 8, 31), (3, 8, 75)):
            for facing in (1, -1):
                yield towers("single" if guns == 1 else "four", 1982, 5, middle(guns),
                             (s.CATAPHRACT,)*riders, (delay,)*riders, facing, count)


def waves():
    # Same number of defenders, either all at once or in three waves.
    wave = (s.CATAPHRACT,)*4 + (s.COMPOSITE,)*2
    for guns in (1, 2, 4):
        for count in (2, 3):
            for delay in (30, 62):
                for stagger in (0, 28):
                    times = tuple(delay+i*stagger for i in range(3) for _ in wave)
                    for facing in (1, -1):
                        yield towers("waves" if stagger else "rush", 1982, 5, middle(guns),
                                     wave*3, times, facing, count)


def repairs():
    # Same workers and relief force. Only the permission to repair
    # changes between neighboring deployments.
    wave = (s.CATAPHRACT,)*4 + (s.COMPOSITE,)*2
    for guns in (1, 2, 4):
        for crew in (1, 3):
            for delay in (30, 48):
                # Send the final riders before the battle can move into
                # their spawn lane and displace a unit at deployment.
                times = (0,)*crew + tuple(delay+i*18 for i in range(3) for _ in wave)
                for facing in (1, -1):
                    battle = towers("idle", 1982, 5, middle(guns), ("citizen",)*crew + wave*3,
                                    times, facing, 2)
                    yield battle
                    yield replace(battle, label="repair", repair=True)


def repair_lines(seat):
    """Keep the escort size fixed while varying guns, era, crew and counterattack."""
    for age, gun, foot, ranged, horse, fort in (
            (3, s.GUN, s.PIKE, s.BOW, s.LANCER, 0),
            (5, s.TREBUCHET, s.PIKEMAN, s.LONGBOW, s.KNIGHT, 1),
            (8, s.SERPENTINE, s.GRENADIER, s.MUSKETEER, s.IMPERIAL, 2)):
        for guns in (2, 4, 6):
            party = (gun,)*guns + (foot,)*24 + (ranged,)*6
            for crew in (1, 4):
                for facing in (1, -1):
                    for seed, riders in ((1982, 6), (1991, 12)):
                        town = ("citizen",)*crew + (horse,)*riders
                        battle = towers("repair", seed, age, party, town, (0,)*crew + (39,)*riders,
                                        facing, 2, gap=16, fort=fort, post=ranged)
                        yield replace(battle, repair=True, seat=seat)


def ages(*, crossed=False):
    mixed, line = (16, 20) if crossed else (10, 32)
    for age, weapon, melee, ranged, horse, fort in (
            (3, s.GUN, s.PIKE, s.BOW, s.LANCER, 0),
            (4, s.GUN, s.PIKE, s.COMPOSITE, s.CATAPHRACT, 0),
            (5, s.TREBUCHET, s.PIKEMAN, s.LONGBOW, s.KNIGHT, 1),
            (6, s.BASILISK, s.PIKEMAN, s.ARQUEBUS, s.ROYAL, 1),
            (7, s.BASILISK, s.HALBERDIER, s.MUSKETEER, s.ROYAL, 2),
            (8, s.SERPENTINE, s.GRENADIER, s.GRENADIER, s.IMPERIAL, 2)):
        wave = (horse,)*4 + (melee,)*2 + (ranged,)*2
        times = tuple(29+22*i for i in range(3) for _ in wave)
        for guns in (2, 4):
            for name, troops in (("mixed", (melee,)*mixed + (ranged,)*mixed), ("line", (melee,)*line)):
                for facing in (1, -1):
                    yield towers(name, 1991, age, (weapon,)*guns + troops, wave*3, times, facing, 3,
                                 gap=16, fort=fort, post=ranged)


PANELS = {"small": (small, 270), "waves": (waves, 315), "repairs": (repairs, 315), "ages": (ages, 300),
          "crossed": (lambda: ages(crossed=True), 300),
          "repair-lines": (lambda: repair_lines(1), 315), "repair-reverse": (lambda: repair_lines(2), 315)}


def schedule(panel):
    for battle in PANELS[panel][0]():
        yield battle
        yield replace(battle, order="pilot")


def unique(panels):
    """Count an encounter once and verify repeated fights produce the same observations."""
    seen = {}
    for panel, rows in panels:
        for battle, row in zip(schedule(panel), rows, strict=True):
            key = battle.encounter()
            result = {k: v for k, v in row.items() if k not in ("panel", "index", "label")}
            if key in seen:
                if seen[key] != result:
                    raise ValueError("same engagement produced different observations")
                continue
            seen[key] = result
            yield row


def activity(lines, seat):
    """Reject cover reports without a corresponding firing order in that group."""
    shots = {}
    covers = []
    orders = []
    for raw in lines:
        line = raw.removeprefix("debugstring ").partition(" |")[0].strip().split()
        if len(line) < 6 or line[0] != "EE-AI" or line[2] != f"p{seat}":
            continue
        ms = int(line[1])
        if line[4] == "next.cmd":
            orders.append((ms, " ".join(line[5:])))
        elif line[4:6] == ["next.print", "classic_lua"] and line[6:7] in (["fort.volley"], ["fort.cover"]):
            fields = dict(v.split("=", 1) for v in line[7:])
            # The group controller also logs fort.cover when it rules out
            # a distant target for an escort. Only the bombardment pilot
            # reports the gun and the guarded tower after a volley.
            if line[6] == "fort.cover" and fields.keys() == {"id", "gun_at", "member", "target", "at"}:
                continue
            expected = {"group", "type", "target"} if line[6] == "fort.volley" else {"group", "tower", "guard", "hp"}
            if not expected <= fields.keys():
                raise ValueError(f"incomplete {line[6]} at {ms}")
            group = fields["group"]
            if line[6] == "fort.volley":
                shots[group] = fields["target"], fields["type"]
            else:
                target, unit = shots.get(group, ("", ""))
                if (target != fields["tower"] or not unit.startswith("b_guard_tower_")
                        or int(fields["guard"]) < 6 or int(fields["hp"]) <= 0):
                    raise ValueError("unexpected escort cover")
                covers.append(ms)
    return orders, covers


def difference(original, trial):
    for a, b in zip(original, trial):
        if a != b:
            return min(a[0], b[0])
    if len(original) != len(trial):
        return (original if len(original) > len(trial) else trial)[min(len(original), len(trial))][0]
    return None


def compare(root, panel, name):
    cases = list(schedule(panel))
    data = score.siege_panel(root, cases, PANELS[panel][1])
    fields = ("index", "label", "seed", "epoch", "facing", "order", "unit", "men", "guns", "towers",
              "guards", "towers_down", "rear_kill", "rear_ms", "lost", "guns_lost", "guards_lost",
              "tower_kills", "tower_to_escort", "tower_to_gun", "guards_to_gun", "gun_to_tower",
              "gun_to_guard", "military_net", "total_net")
    if panel in ("repairs", "repair-lines", "repair-reverse"):
        fields += ("crew", "crew_lost", "repair_orders", "restored_min")
    for i in range(0, len(cases), 2):
        actions = []
        for j in (i, i+1):
            with (root / f"{j:05d}" / "trace").open() as trace:
                actions.append(activity(trace, cases[j].seat))
        if actions[0][1]:
            raise ValueError("unexpected cover in the reference")
        change = difference(actions[0][0], actions[1][0])
        for row, (_, marks) in zip(data[i:i+2], actions, strict=True):
            yield dict(panel=panel, trial=name, arrival=next(t for t in cases[i].arrivals if t), changed_ms=change,
                       first_cover_ms=marks[0] if marks else None, covers=len(marks),
                       **{key: row[key] for key in fields})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", choices=(*PANELS, "combined"))
    parser.add_argument("output", type=Path)
    parser.add_argument("--rescore", type=Path)
    parser.add_argument("--name")
    args = parser.parse_args()
    if args.rescore:
        if not args.name:
            parser.error("supply the trial name when rescoring")
        if args.panel == "combined":
            results = unique((p, compare(args.rescore/p, p, args.name)) for p in ("waves", "ages", "crossed"))
        else:
            results = compare(args.rescore, args.panel, args.name)
        score.csv_file(args.output, list(results))
    else:
        if args.panel == "combined":
            parser.error("supply --rescore with the parent directory of waves, ages and crossed")
        args.output.write_text(json.dumps([b.record() for b in schedule(args.panel)], indent=1))
        print(f"Play the file with --replay, --trial-siege and --seconds {PANELS[args.panel][1]}")
