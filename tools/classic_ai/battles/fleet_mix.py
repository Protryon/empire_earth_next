"""Pit equal list-price fleets against a fixed nearest-target patrol on Large Islands."""
import argparse
import csv
from dataclasses import dataclass
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import exchange
import landings

# H, F, G are the field order in the Lua fixture. Each letter in a
# formation denotes one hull, in the order of deployment across the line.
KINDS = {
    "copper": ("s03_copper_battleship_galley", "s03_copper_frigate", "s03_copper_galley"),
    "bronze": ("s04_bronze_battleship_pentakonter", "s04_bronze_frigate", "s04_bronze_galley"),
    "dark": ("s05_byzantine_battleship_septrireme", "s05_byzantine_frigate", "s05_byzantine_galley"),
    "middle": ("s06_middle_ages_battleship_decereme", "s06_middle_age_frigate", "s06_middle_age_galley"),
    "renaissance": ("s07_renaissance_battleship_galleon", "s07_renaissance_frigate", "s07_renaissance_galleon"),
    "imperial": ("s08_imperial_battleship", "s08_imperial_frigate", "s08_imperial_galleon"),
    "industrial": ("s09_royal_battleship", "s09_royal_frigate", "s09_royal_galleon"),
}
FORMATIONS = ("hh", "gggg", "ffff", "fggf", "ghg", "fhf", "ghf")
PATROLS = ("hh", "gggg", "ffff", "ghg", "fhf", "ghf")


@dataclass(frozen=True)
class Fleet:
    seed: int
    roster: str
    own: str
    foe: str
    policy: str
    # The same starting age in every trial. The fixture deploys the
    # requested ships directly, including the earlier classes.
    epoch = 6
    seconds = 200
    range_trial = guard_upgrades = gun_levels = False
    # The patrol fixture's usual opponent, Germany, improves galleys.
    # Check each live class on both sides before scoring a comparison.
    opponent_civ = "Ottoman Empire"

    @property
    def method(self):
        return f"{self.own}-{self.foe}-{self.policy}"

    def settings(self):
        classes = KINDS[self.roster]
        units = dict(zip("hfg", classes, strict=True))
        return dict(classes=classes, escorts=[units[k] for k in self.own], raiders=[units[k] for k in self.foe],
                    defenders=len(self.own), attackers=len(self.foe), boat="s04_fishing_boat_bronze", fish=0,
                    finish=(self.seconds - 3) * 1000, policy=self.policy)


def score(case, trace, prices):
    row = dict(seed=case.seed, roster=case.roster, own=case.own, foe=case.foe, policy=case.policy)
    if "next.error" in trace:
        raise ValueError(f"controller error in {case}")
    if "next.print patrol.skip" in trace:
        return dict(row, status="skip")
    sides, stats = {}, {}
    for line in trace.splitlines():
        raw = line.partition("next.print patrol.")[2]
        kind, _, payload = raw.partition(" ")
        if kind not in {"stats", "row"}:
            continue
        words = payload.partition(" |")[0].split()
        sample = {k: int(v) for k, v in (w.split("=", 1) for w in words)}
        if kind == "stats":
            key = sample["side"], sample["kind"]
            stats[key] = tuple(sample[k] for k in ("hp", "attack", "range", "reload", "sight", "speed"))
        else:
            sides[sample["side"]] = sample
    for i in range(1, 4):
        if (1, i) not in stats or stats[1, i] != stats.get((2, i)):
            raise ValueError(f"missing or unequal combat stats on class {i} in {case}")
    spec = case.settings()
    for seat, key, label in ((1, "escorts", "own"), (2, "raiders", "foe")):
        if seat not in sides or sides[seat]["ms"] < spec["finish"]:
            raise ValueError(f"incomplete fleet trace in {case}")
        last = sides[seat]
        start = sum(prices[u] for u in spec[key])
        if start != 1000:
            raise ValueError(f"expected 1000 per fleet in {case}, got {start}")
        left = [last[f"left{i}"] for i in range(1, 4)]
        if sum(left) != last["count"] or any(n < 0 or n > spec[key].count(u)
                                             for u, n in zip(spec["classes"], left, strict=True)):
            raise ValueError(f"inconsistent survivors in {case}")
        row[label + "_lost"] = start - sum(n * prices[u] for u, n in zip(spec["classes"], left, strict=True))
        row[label + "_hp"] = last["hp"]
        row[label + "_left"] = last["count"]
    return dict(row, status="end", trade=row["foe_lost"] - row["own_lost"],
                attacks=trace.count(" p1 next next.cmd attack "), moves=trace.count(" p1 next next.cmd move "))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("out", "data", "exe"):
        p.add_argument("--" + name, type=Path, required=True)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    p.add_argument("--eras", choices=KINDS, nargs="+", default=["bronze"])
    p.add_argument("--own", choices=FORMATIONS, nargs="+", default=FORMATIONS)
    p.add_argument("--foe", choices=PATROLS, nargs="+", default=PATROLS)
    p.add_argument("--prior", type=Path, help="also run with this copy of sea.lua")
    args = p.parse_args()
    ai = HERE.parents[2] / "data/ai"
    scripts = {"engagement.lua": (HERE / "fleet_contact.lua").read_bytes(),
               "patrol_navy.lua": (ai / "lib/navy.lua").read_bytes()}
    controllers = {"current": ai / "classic_lua/sea.lua"}
    if args.prior:
        controllers["prior"] = args.prior
    for label, path in controllers.items():
        scripts[label + ".lua"] = path.read_bytes().replace(b'"lib.navy"', b'"patrol_navy"')
    cases = [Fleet(seed, age, a, b, policy) for seed in args.seeds for age in args.eras
             for a in args.own for b in args.foe for policy in controllers]
    if len(set(cases)) != len(cases):
        p.error("duplicate encounter")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    prices = exchange.prices()
    rows = []
    for case, trace in landings.island_games(out, args.data, args.exe, cases, scripts):
        row = score(case, trace, prices)
        rows.append(row)
        print(case.seed, case.roster, case.method, row["status"], row.get("trade"), flush=True)
    with (out / "fleets.csv").open("w", newline="") as stream:
        fields = list(dict.fromkeys(k for row in rows for k in row))
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
