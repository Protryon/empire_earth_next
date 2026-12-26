"""Repeat the same breach with the guns moving first or the nearby escort moving with them."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scenarios as s
import score


# Only the initial map layout and orders are visible to the players.
# The named waves arrive on the simulation clock, even if the wall holds.
PANELS = {"standing": (360, (1988,)), "timing": (300, (1988,)), "size": (300, (1975, 1982)),
          "age": (330, (2013,)), "light": (330, (2011, 1988))}


def relief(seed, label, attack, guard, when, *, epoch=4, fort=0, sentry=s.COMPOSITE, gap=16):
    defense = (s.TOWERS[fort],)+(s.WALLS[fort],)*11+(s.BARRACKS, sentry)+guard
    for facing in (1, -1):
        yield s.Battle(label, seed, attack, defense, facing=facing, gap=gap, start_epoch=epoch,
                       response="hunt", arrivals=(0,)+(when,)*len(guard), arrival_spacing=2)


def fixtures(seed, panel):
    if panel in ("standing", "timing"):
        for label, guns, foot, bows in (("archers", 2, 0, 12), ("pikes", 4, 32, 0), ("screen", 4, 14, 12)):
            army = (s.GUN,)*guns+(s.PIKE,)*foot+(s.COMPOSITE,)*bows
            if panel == "standing":
                for towers, guard in ((1, ()), (2, (s.LANCER,)*4+(s.SWORD,)*4),
                                      (3, (s.COMPOSITE,)*6+(s.CATAPHRACT,)*6)):
                    defense = (s.TOWER,)*towers+(s.WALL,)*11+(s.BARRACKS,)+guard
                    for facing in (1, -1):
                        yield s.Battle(label, seed, army, defense, facing=facing, gap=16, start_epoch=4)
            else:
                for riders, at in ((4, 108), (6, 126), (8, 148)):
                    yield from relief(seed, label, army, (s.CATAPHRACT,)*riders, at, gap=14)
    elif panel == "size":
        for label, guns, foot, bows in (("pikes", 4, 32, 0), ("screen", 4, 14, 12),
                                        ("large", 5, 36, 0), ("mixed", 6, 24, 8)):
            army = (s.GUN,)*guns+(s.PIKE,)*foot+(s.COMPOSITE,)*bows
            for riders, at in ((6, 114), (8, 130), (8, 148)):
                # More guns tend to open a passage earlier. Vary the first wave accordingly.
                yield from relief(seed, label, army, (s.CATAPHRACT,)*riders, at-(guns-4)*13)
    elif panel == "age":
        for age, engine, foot, horse, shot, fort in (
                (3, s.GUN, s.PIKE, s.LANCER, s.BOW, 0),
                (4, s.GUN, s.PIKE, s.CATAPHRACT, s.COMPOSITE, 0),
                (5, s.TREBUCHET, s.PIKEMAN, s.KNIGHT, s.LONGBOW, 1),
                (6, s.BASILISK, s.PIKEMAN, s.ROYAL, s.ARQUEBUS, 1),
                (7, s.BASILISK, s.HALBERDIER, s.ROYAL, s.MUSKETEER, 2),
                (8, s.SERPENTINE, s.GRENADIER, s.IMPERIAL, s.GRENADIER, 2)):
            army = (engine,)*4+(foot,)*24+(shot,)*8
            for label, guard, at in (("mounted", (horse,)*8, 105), ("joint", (horse, foot, shot, foot)*2, 96),
                                     ("foot", (foot,)*8, 114)):
                yield from relief(seed, label, army, guard, at, epoch=age, fort=fort, sentry=shot)
    elif panel == "light":
        for name, guns, foot, bows, when in (("stranded", 2, 3, 0, 175), ("small", 3, 6, 0, 160),
                                              ("few", 4, 4, 4, 137), ("ranged", 4, 0, 12, 128)):
            army = (s.GUN,)*guns+(s.PIKE,)*foot+(s.COMPOSITE,)*bows
            for kind, guard in (("riders", (s.CATAPHRACT,)*4), ("combined", (s.SWORD, s.COMPOSITE, s.CATAPHRACT)*2)):
                yield from relief(seed, name+"-"+kind, army, guard, when, gap=14)
    else:
        raise ValueError("unknown crossing panel")


def schedule(panel):
    for seed in PANELS[panel][1]:
        for control in fixtures(seed, panel):
            yield control
            yield replace(control, order="pilot")


def moves(lines, seat):
    events = []
    openings = set()
    for line in lines:
        record = line.removeprefix("debugstring ").partition(" |")[0].split()
        if len(record) < 6 or record[0] != "EE-AI" or record[2] != f"p{seat}":
            continue
        if record[4:7] == ["next.print", "classic_lua", "fort.passage"]:
            openings.add(int(record[1]))
        if record[4] == "next.cmd":
            events.append((int(record[1]), record[5], dict(w.split("=", 1) for w in record[6:])))
        if record[4:7] == ["next.print", "classic_lua", "fort.trailing"]:
            # Keep the exact gun receipt for comparison. Count the two
            # separate moves together only with the printed escort receipt.
            stamp = int(record[1])
            mark = dict(w.split("=", 1) for w in record[7:])
            if (stamp not in openings or len(events) < 2 or
                    any(cmd[:2] != (stamp, "move") or cmd[2]["result"] != "ok" for cmd in events[-2:])):
                raise ValueError("missing accepted moves at the opening")
            gun, foot = events[-2][2], events[-1][2]
            if (gun["n"] != mark["guns"] or foot["n"] != mark["n"] or int(foot["n"]) < 3 or
                    foot["first"] == gun["first"] or mark["at"] != f'{foot["a"]},{foot["b"]}'):
                raise ValueError("escort receipt disagrees with movements")
            size = str(int(gun["n"])+int(foot["n"]))
            events[-2:] = [(stamp, "move", dict(gun, n=size, original=gun))]
    return events, openings


def crossing(control, trial):
    """Verify the first changed order before attributing casualties to the maneuver."""
    original, a = control
    changed, b = trial
    for before, after in zip(original, changed):
        if before == after:
            continue
        stamp, verb, first = before
        other, command, second = after
        if (verb != "move" or command != "move" or stamp != other or stamp not in a & b or
                first["result"] != "ok" or second["result"] != "ok" or
                ("original" in second and second["original"] != first) or
                not 2 <= int(first["n"]) < int(second["n"]) or
                any(first[k] != second[k] for k in ("a", "b", "first"))):
            raise ValueError("unexpected first difference at the opening")
        return stamp, int(first["n"]), int(second["n"])
    if len(original) != len(changed):
        raise ValueError("one side stopped giving orders")
    return None, None, None


def compare(root, panel, name):
    cases = list(schedule(panel))
    data = score.siege_panel(root, cases, PANELS[panel][0])
    for i in range(0, len(cases), 2):
        battle = cases[i]
        logs = []
        for index in (i, i+1):
            with (root/f"{index:05d}"/"trace").open() as events:
                logs.append(moves(events, battle.seat))
        ms, guns, members = crossing(*logs)
        for row in data[i:i+2]:
            yield dict(panel=panel, trial=name, index=row["index"], label=battle.label, seed=battle.seed,
                       facing=battle.facing, epoch=battle.epoch, due_s=max(battle.arrivals, default=0),
                       move_ms=ms, moved_guns=guns, moved_team=members,
                       **{k: row[k] for k in ("order", "men", "guns", "guards", "towers", "breach_ms",
                          "walls_down", "towers_down", "rear_hit", "rear_kill", "rear_ms", "lost", "guns_lost",
                          "guards_lost", "tower_kills", "guards_to_gun", "military_net", "total_net", "dealt")})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", choices=PANELS)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rescore", type=Path)
    parser.add_argument("--name")
    args = parser.parse_args()
    if args.rescore:
        if not args.name:
            parser.error("supply the trial name when rescoring")
        score.csv_file(args.output, list(compare(args.rescore, args.panel, args.name)))
    else:
        args.output.write_text(json.dumps([b.record() for b in schedule(args.panel)], indent=1))
        print(f"Play the file with --replay, --trial-siege and --seconds {PANELS[args.panel][0]}")
