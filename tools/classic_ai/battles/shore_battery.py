"""Isolate the effects of interrupting visible repairs or withdrawing a damaged ship."""
import argparse
import csv
from dataclasses import dataclass, replace
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import landings

LINES = {
    "bronze": ("s04_bronze_battleship_pentakonter", "b_guard_tower_bronze", 3),
    "middle": ("s06_middle_ages_battleship_decereme", "b_guard_tower_middle", 5),
}
LAUNCH = 150000
FINISH = 487000


@dataclass(frozen=True)
class Case:
    seed: int
    roster: str
    depth: int
    crew: int
    stale: bool
    policy: str
    seconds = 490
    guard_upgrades = True
    gun_levels = range_trial = False

    @property
    def epoch(self):
        return LINES[self.roster][2]

    @property
    def method(self):
        return f"{self.depth}-{self.crew}-{int(self.stale)}-{self.policy}"

    def settings(self):
        ship, tower, _ = LINES[self.roster]
        # Two situations. A remembered ID at base range, or a stale
        # ID with two paid range levels versus one for the tower.
        return dict(ship=ship, tower=tower, depth=self.depth, crew=self.crew, range=2*int(self.stale),
                    guard=int(self.stale), stale=int(self.stale), policy=self.policy, launch=LAUNCH, finish=FINISH)


def panel(seeds, control="focus"):
    for seed in seeds:
        for line in LINES:
            for depth in (2, 5):
                for crew in (0, 1, 2):
                    for stale in (False, True):
                        case = Case(seed, line, depth, crew, stale, control)
                        yield case
                        yield replace(case, policy="interrupt")


def controllers():
    root = HERE.parents[2] / "data/ai"

    def read(module):
        return ((root / module).read_bytes().replace(b'"lib.navy"', b'"landing_navy"')
                .replace(b'"lib.groups"', b'"landing_groups"').replace(b'"classic_lua.coast"', b'"landing_sites"'))

    policy = read("classic_lua/shore_guns.lua")
    # Vary exactly one decision, without a gameplay flag or extra vision.
    call = b"local tasked = interrupt(wing, gun, away)"
    pull = b"local away = withdraw(wing, gun, ai.time())"
    if policy.count(call) != 1 or policy.count(pull) != 1:
        raise ValueError("fire control changed, check the comparison")
    return {"engagement.lua": (HERE / "shore_battery.lua").read_bytes(),
            "landing_groups.lua": read("lib/groups.lua"), "landing_navy.lua": read("lib/navy.lua"),
            "landing_sites.lua": read("classic_lua/coast.lua"), "interrupt.lua": policy,
            "stay.lua": policy.replace(pull, b"local away = {}"),
            "focus.lua": policy.replace(call, b"local tasked = nil")}


def score(case, trace):
    history = {1: [], 2: []}
    stats = {}
    started = watched = False
    crew = set()
    shot = tower = move = None
    picked = kept = pulled = 0
    for line in trace.splitlines():
        event = line.partition("EE-AI ")[2].partition(" |")[0].split()
        if len(event) < 5 or event[1] not in ("p1", "p2"):
            continue
        ms, seat = int(event[0]), int(event[1][1])
        command, tag = event[3:5]
        data = dict(word.split("=", 1) for word in event[5:] if "=" in word)
        if command == "next.error":
            raise ValueError("controller error")
        if command == "next.cmd" and seat == 1 and tag == "attack":
            if data["result"] == "ok" and data["n"] == "1":
                shot = ms, data["first"], data["a"]
        if command == "next.cmd" and seat == 1 and tag == "move":
            if data["result"] == "ok" and data["n"] == "1":
                move = ms, data["first"], data["a"] + "," + data["b"]
        if command != "next.print":
            continue
        if tag == "salvo.watch" and seat == 1:
            crew = set(filter(None, data["ids"].split(",")))
            watched |= bool(crew)
        elif tag == "salvo.start" and seat == 1:
            if started or ms < LAUNCH or int(data["stale"]) != case.stale:
                raise ValueError("unexpected tower sighting")
            started, tower = True, data["tower"]
        elif tag == "salvo.stats":
            if seat in stats or int(data["seat"]) != seat or ms < LAUNCH:
                raise ValueError("unexpected starting force")
            stats[seat] = int(data["range"]), int(data["hp"])
        elif tag == "classic_lua" and event[5:6] == ["coast.pull"]:
            if seat != 1 or case.policy == "stay" or move != (ms, data["ship"], data["at"]):
                raise ValueError("unconfirmed withdrawal")
            pulled += 1
            move = None
        elif tag == "classic_lua" and event[5:6] in (["coast.crew"], ["coast.keep"]):
            expected = ms, data["ship"], data["citizen"]
            if (seat != 1 or case.policy == "focus" or data["gun"] != tower
                    or data["citizen"] not in crew):
                raise ValueError("wrong tower or no visible repair")
            if event[5] == "coast.keep":
                kept += 1
            elif shot == expected:
                picked += 1
            else:
                raise ValueError("unconfirmed repairer attack")
            shot = None
        elif tag == "salvo.row":
            if int(data["p"]) != seat or int(data["ms"]) != ms:
                raise ValueError("inconsistent clock or seat")
            history[seat].append((ms, int(data["hp"]), int(data["count"]), int(data["crew"])))
    if not started or len(stats) != 2 or any(not v or v[-1][0] < FINISH for v in history.values()):
        raise ValueError("incomplete bombardment")
    ships, target = history.values()
    if ships[0][2] != 4 or target[0][2:] != (1, case.crew):
        raise ValueError("wrong deployment")
    if any(rows[0][1] != stats[seat][1] for seat, rows in history.items()):
        raise ValueError("damage before launch")
    end = next((ms for ms, _, n, _ in target if n == 0), target[-1][0])
    return dict(vars(case), ship_range=stats[1][0], tower_range=stats[2][0], ship_start=stats[1][1],
                tower_start=stats[2][1], watched=int(watched), picked=picked, kept=kept, pulled=pulled,
                cleared=int(target[-1][2] == 0), ms=end-LAUNCH, tower_hp=target[-1][1],
                lost=4-ships[-1][2], ship_hp=ships[-1][1], crew_lost=case.crew-target[-1][3],
                healed=sum(max(0, y[1]-x[1]) for x, y in zip(target, target[1:])))


def check_pair(focus, interrupt):
    if focus["policy"] not in ("focus", "stay") or interrupt["policy"] != "interrupt":
        raise ValueError("unexpected policy order")
    for key in ("seed", "roster", "depth", "crew", "stale", "ship_range", "tower_range", "ship_start", "tower_start"):
        if focus[key] != interrupt[key]:
            raise ValueError(f"unequal {key}")
    changed = interrupt["pulled"] if focus["policy"] == "stay" else interrupt["picked"] or interrupt["kept"]
    if not changed and (focus | {"policy": "interrupt"}) != interrupt:
        raise ValueError("outcome changed without an intervention")


def run(out, data, exe, seeds, control="focus"):
    cases = list(panel(seeds, control))
    if len(set(cases)) != len(cases):
        raise ValueError("duplicate seed")
    out.mkdir(parents=True)
    rows = []
    for case, trace in landings.island_games(out, data, exe, cases, controllers()):
        rows.append(score(case, trace))
        if case.policy == "interrupt":
            check_pair(*rows[-2:])
    if len(rows) != len(cases):
        raise ValueError("missing case")
    with (out / "summary.csv").open("w", newline="") as stream:
        table = csv.DictWriter(stream, fieldnames=list(rows[0]), lineterminator="\n")
        table.writeheader()
        table.writerows(rows)
    print(f"{len(rows)//2} paired bombardments")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("out", "exe", "data"):
        parser.add_argument("--" + field, type=Path, required=True)
    parser.add_argument("--seeds", type=int, nargs="+", default=[3534, 3535, 3537, 3538])
    parser.add_argument("--control", choices=("focus", "stay"), default="focus",
                        help="focus disables repair shots, stay disables individual withdrawals")
    args = parser.parse_args()
    run(args.out.resolve(), args.data, args.exe, args.seeds, args.control)
