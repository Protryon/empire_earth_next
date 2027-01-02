"""Engage a patrol near an island fishing ground using Classic's fleet orders."""
import argparse
import csv
from dataclasses import dataclass
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(1, str(HERE.parent))
import landings
import exchange

LINES = {
    "bronze": ("s04_bronze_frigate", "s04_bronze_galley"),
    "purple": ("s04_bronze_frigate", "s06_middle_age_galley"),
    "middle": ("s06_middle_age_frigate", "s06_middle_age_galley"),
    "heavy": ("s04_bronze_battleship_pentakonter", "s04_bronze_galley"),
    "match": ("s04_bronze_frigate", "s04_bronze_frigate"),
}


@dataclass(frozen=True)
class Case:
    seed: int
    roster: str
    attackers: int
    fish: int
    policy: str
    epoch = 5
    seconds = 125
    range_trial = guard_upgrades = gun_levels = False

    @property
    def method(self):
        return f"{self.policy}-{self.attackers}-{self.fish}"

    def settings(self):
        escort, raid = LINES[self.roster]
        return dict(escort=escort, raid=raid, defenders=2, attackers=self.attackers,
                    boat="s04_fishing_boat_bronze", fish=self.fish,
                    finish=(self.seconds - 3) * 1000, policy=self.policy)


def score(case, trace, prices):
    """Only count a loss once the hull is gone. Keep damage and orders separate."""
    row = dict(seed=case.seed, roster=case.roster, **case.settings())
    if "next.error" in trace:
        raise ValueError(f"controller failed in {case}")
    if "next.print patrol.skip" in trace:
        return dict(row, result="skip")
    sides = {}
    moves = attacks = 0
    for line in trace.splitlines():
        if " p1 next next.cmd " in line:
            moves += "cmd move " in line
            attacks += "cmd attack " in line
        if "next.print patrol.row " in line:
            words = line.partition("next.print patrol.row ")[2].partition(" |")[0].split()
            state = {k: int(v) for k, v in (w.split("=", 1) for w in words)}
            sides[state["side"]] = state
    if any(i not in sides or sides[i]["ms"] < row["finish"] for i in (1, 2)):
        raise ValueError(f"incomplete patrol in {case}")
    own, foe = sides[1], sides[2]
    lost = ((row["defenders"] - own["count"]) * prices[row["escort"]]
            + (row["fish"] - own["fish"]) * prices[row["boat"]])
    sunk = (row["attackers"] - foe["count"]) * prices[row["raid"]]
    return dict(row, result="end", escorts_left=own["count"], fish_left=own["fish"],
                enemy_left=foe["count"], lost=lost, sunk=sunk, trade=sunk - lost,
                own_hp=own["hp"], enemy_hp=foe["hp"], moves=moves, attacks=attacks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("out", "data", "exe"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--prior", type=Path, help="Also run each scenario with this copy of sea.lua")
    parser.add_argument("--seeds", nargs="+", type=int, required=True)
    parser.add_argument("--lines", choices=LINES, nargs="+", default=list(LINES))
    parser.add_argument("--attackers", choices=range(1, 5), nargs="+", type=int, default=[1, 2, 4])
    args = parser.parse_args()

    root = HERE.parents[2] / "data/ai/classic_lua"
    # Both controllers use this checkout's navigation helper, even
    # when the installed game data predates a new shore query.
    def controller(path):
        return path.read_bytes().replace(b'"lib.navy"', b'"patrol_navy"')

    controllers = {"engagement.lua": (HERE / "fleet_contact.lua").read_bytes(),
                   "patrol_navy.lua": (root.parent / "lib/navy.lua").read_bytes(),
                   "current.lua": controller(root / "sea.lua")}
    roles = ["current"]
    if args.prior:
        controllers["prior.lua"] = controller(args.prior)
        roles.insert(0, "prior")
    cases = [Case(seed, line, n, fish, role)
             for seed in args.seeds for line in args.lines for n in args.attackers
             for fish in (0, 1) for role in roles]
    if len(cases) != len(set(cases)):
        parser.error("duplicate patrol")

    out = args.out.resolve()
    out.mkdir(parents=True)
    prices = exchange.prices()
    rows = []
    for case, trace in landings.island_games(out, args.data, args.exe, cases, controllers):
        row = score(case, trace, prices)
        rows.append(row)
        print(case.seed, case.roster, case.method, row["result"], row.get("trade"), row.get("moves"), flush=True)
    with (out / "patrol.csv").open("w", newline="") as stream:
        fields = list(dict.fromkeys(k for row in rows for k in row))
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
