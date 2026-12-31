"""Replay actual four-gun attack rosters and test where a threatened gun can withdraw."""

import argparse
from collections import Counter
from dataclasses import replace
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bombardment
import scenarios as s
import score
sys.path.insert(0, str(HERE.parents[1]))
import game_log

SECONDS = 300
# Formation order is significant. These are the army.march members on
# 57904 P2 group 27, 57903 P1 group 35, and 57901 P1 group 29.
VIKING = "inf05_viking"
MARCHES = {
    57904: (s.JAVELIN,)*13 + ("arch04_chariot_archer",)*5 + (s.GUN,)*2
           + (s.PIKE,)*11 + (s.GUN, s.PIKE, s.PIKE, s.GUN),
    57903: ("cav05_persian_cavalry",)*3 + (s.GUN, s.BARBARIAN, VIKING, s.GUN, s.BARBARIAN,
           s.GUN, VIKING, s.GUN, VIKING) + (s.BARBARIAN,)*3 + (VIKING,)*4 + (s.PIKE,)*16,
    57901: (s.BARBARIAN, s.PIKEMAN, s.BARBARIAN) + (s.PIKEMAN,)*5
           + ((s.BARBARIAN,)*4 + (s.PIKEMAN,))*2 + (s.BARBARIAN,)*5 + (s.TREBUCHET,)*2
           + (s.PIKEMAN,) + (s.BARBARIAN,)*3 + (s.PIKEMAN,) + (s.BARBARIAN,)*4
           + (s.PIKEMAN, s.BARBARIAN, s.TREBUCHET) + (s.BARBARIAN,)*4
           + (s.PIKEMAN, s.BARBARIAN, s.TREBUCHET),
}
# Infantry, rider, ranged unit and artillery for each age in the trials.
LINES = {3: (s.PIKE, s.LANCER, s.BOW, s.GUN),
         4: (s.PIKE, s.CATAPHRACT, s.COMPOSITE, s.GUN),
         5: (s.PIKEMAN, s.KNIGHT, s.LONGBOW, s.TREBUCHET)}


def charge():
    for age, (seed, attack) in enumerate(MARCHES.items(), 3):
        foot, rider, bow, _ = LINES[age]
        threats = [(foot,)*26, (rider,)*16, (foot,)*12 + (rider,)*8 + (bow,)*6]
        for seat, site in [(1, 1843), (2, 1982)]:
            for count in (0, 2):
                fort = (s.TOWERS[int(age == 5)],)*count + (s.BARRACKS,)
                for j, guards in enumerate(threats):
                    yield s.Battle(f"army{seed}_{count}_{j}", site, attack, fort + guards,
                                   seat=seat, gap=16, start_epoch=age, response="hunt")


def phalanx():
    for age, site in [(3, 4027), (5, 3782)]:
        i = int(age == 5)
        foot, rider, bow, gun = LINES[age]
        threats = [(rider,)*20, (bow,)*14 + (rider,)*12, (foot,)*14 + (bow,)*10 + (rider,)*6]
        for size, guns in [(30, 4), (36, 6)]:
            attack = (foot,)*size + (gun,)*guns
            for j, guards in enumerate(threats):
                for seat in (1, 2):
                    for count in (0, 2):
                        fort = (s.TOWERS[i],)*count + (s.WALLS[i],)*(9 if count else 0) + (s.BARRACKS,)
                        yield s.Battle(f"pike{age}_{size}_{count}_{j}", site, attack, fort + guards,
                                       seat=seat, gap=16, width=11, start_epoch=age, response="hunt",
                                       facing=1 if seat == 1 else -1)


def approaches():
    """Separate check on new ground with different spacing and delayed relief."""
    forces = [(str(seed), age, troops) for age, (seed, troops) in enumerate(MARCHES.items(), 3)]
    forces += [("bronze", 3, (s.PIKE,)*30 + (s.GUN,)*4),
               ("middle", 5, (s.PIKEMAN,)*36 + (s.TREBUCHET,)*6)]
    for label, age, attack in forces:
        foot, rider, bow, _ = LINES[age]
        fort = (s.TOWERS[int(age == 5)],)*2 + (s.BARRACKS,)
        threats = [(rider,)*18, (rider,)*10 + (bow,)*14, (foot,)*14 + (bow,)*8 + (rider,)*6]
        for seat, site, facing in [(1, 6142, -1), (2, 5021, 1)]:
            for gap, width, delay in [(14, 8, 0), (18, 12, 32)]:
                for j, guards in enumerate(threats):
                    arrivals = (0,) + (delay,)*(len(guards)-1) if delay else ()
                    yield s.Battle(f"approach_{label}_{gap}_{j}", site, attack, fort + guards,
                                   seat=seat, gap=gap, width=width, start_epoch=age, response="hunt",
                                   facing=facing, arrivals=arrivals, arrival_spacing=2 if delay else 1)


PANELS = {"charge": charge, "phalanx": phalanx, "approaches": approaches}


def schedule(panel):
    return [b for original in PANELS[panel]() for b in (original, replace(original, order="pilot"))]


def screens(lines, seat):
    """Check a one-gun move receipt for every withdrawal."""
    moves = Counter()
    pulls = 0
    for raw in lines:
        pieces = raw.removeprefix("debugstring ").partition(" |")[0].split()
        if len(pieces) < 7 or pieces[0] != "EE-AI" or pieces[2] != f"p{seat}":
            continue
        ms = int(pieces[1])
        if pieces[4:6] == ["next.cmd", "move"]:
            a = dict(q.split("=", 1) for q in pieces[6:] if "=" in q)
            if a.get("result") == "ok" and a.get("n") == "1":
                gun = int(a["first"])
                if a.get("ids") == game_log.selection_hash([gun]):
                    moves[ms, gun, a["a"] + "," + a["b"]] += 1
        elif pieces[4:7] == ["next.print", "classic_lua", "fort.screen"]:
            a = dict(q.split("=", 1) for q in pieces[7:] if "=" in q)
            key = ms, int(a["gun"]), a["at"]
            if not moves[key]:
                raise ValueError(f"missing gun movement receipt for {key}")
            moves[key] -= 1
            pulls += 1
    return pulls


def compare(root, panel):
    cases = schedule(panel)
    data = score.siege_panel(root, cases, SECONDS)
    for i in range(0, len(cases), 2):
        commands = []
        for j in (i, i+1):
            lines = (root / f"{j:05d}" / "trace").read_text().splitlines()
            commands.append(bombardment.activity(lines, cases[j].seat)[0])
            data[j]["pulled"] = screens(lines, cases[j].seat)
        if data[i]["initial"] != data[i+1]["initial"]:
            raise ValueError("different starting forces")
        change = bombardment.difference(*commands)
        data[i]["changed"] = data[i+1]["changed"] = change
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", choices=PANELS)
    parser.add_argument("out", type=Path)
    parser.add_argument("--score", type=Path, help="score an existing battle directory instead of listing cases")
    a = parser.parse_args()
    if a.score:
        score.csv_file(a.out, compare(a.score, a.panel))
    else:
        a.out.write_text(json.dumps([game.record() for game in schedule(a.panel)]))


if __name__ == "__main__":
    main()
