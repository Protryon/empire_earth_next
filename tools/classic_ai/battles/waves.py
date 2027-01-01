"""Compare real naval and helicopter landings with the same troops and coastal defenses."""
import argparse
import csv
from dataclasses import dataclass
import hashlib
from itertools import product
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import landings
import run


# The attacker pays for carrier fighters and the defender pays for
# interceptors. Other hardware is placed by the fixture. This measures
# the crossing, including the loss of the vehicles, not production time.
ROUTES = ("sea", "air", "mixed")
DEFENSES = {
    "none": ("none", 0),
    "tower": ("b_guard_tower_ww1", 1),
    "guns": ("b_aa10_gun_88mm", 3),
    "fighters": ("a_fighter12_f_15", 3),
    "subs": ("s12_nautilus_submarine", 2),
    "battleships": ("s11_bismarck_battleship", 2),
}
COVER = {
    "none": ("none", 0),
    "bombard": ("s11_bismarck_battleship", 2),
    "flank": ("s11_bismarck_battleship", 2),
    "cruisers": ("s10_cruiser", 2),
    "carrier": ("a_carrierfighter12_f_14", 5),
}
METRICS = ("ms first peak last halfway landed assembled lost home other aboard "
           "ships_lost aircraft_lost deployed escorts_lost carrier_lost").split()
COLUMNS = ["seed", "version", "n", "route", "defense", "cover", "ships", "aircraft", "result",
           "sea", "air", *METRICS]


@dataclass(frozen=True)
class Wave:
    seed: int
    n: int
    route: str
    defense: str
    cover: str
    version: str = "current"
    guard_upgrades = True
    gun_levels = range_trial = False
    epoch = 11

    @property
    def seconds(self):
        return self.wait + 510

    @property
    def wait(self):
        return 170 if self.defense == "fighters" or self.cover == "carrier" else 11

    @property
    def method(self):
        return self.version

    @property
    def roster(self):
        return f"{self.n}-{self.route}-{self.defense}-{self.cover}"

    def settings(self):
        by_sea = {"air": 0, "sea": self.n, "mixed": 7 if self.n == 14 else 21}[self.route]
        defender, batteries = DEFENSES[self.defense]
        escort, support = COVER[self.cover]
        return dict(version=self.version, n=self.n, by_sea=by_sea, vessels=(by_sea + 6) // 7,
                    hulls=(self.n - by_sea + 4) // 5, defense=self.defense, defender=defender,
                    batteries=batteries, cover=self.cover, escort=escort, support=support,
                    wait=self.wait * 1000)


def score(case, trace):
    if "next.error" in trace:
        raise ValueError("script failure")
    settings = case.settings()
    row = dict(seed=case.seed, n=case.n, version=case.version, route=case.route,
               defense=case.defense, cover=case.cover, ships=settings["vessels"], aircraft=settings["hulls"])
    logs = [line.partition("next.print wave.")[2].partition(" |")[0]
            for line in trace.splitlines() if "next.print wave." in line]
    if "skip no_pair" in logs and len(logs) == 1:
        return dict(row, result="no_pair")
    if case.defense != "none" and "defense ready" not in logs:
        raise ValueError("defenders missing")
    if case.defense == "fighters" and "patrol ready" not in logs:
        raise ValueError("interceptors never left the airfield")
    finish = [msg for msg in logs if msg.startswith("finish ")]
    if len(finish) != 1:
        raise ValueError("missing or ambiguous landing result")
    fields = dict(token.split("=", 1) for token in finish[0].split()[1:])
    data = {k: int(fields[k]) for k in METRICS}
    if sum(data[k] for k in ("landed", "lost", "home", "other", "aboard")) != case.n:
        raise ValueError("passenger total changed")
    if min(data.values()) < 0 or data["assembled"] > data["landed"] or data["peak"] > case.n:
        raise ValueError("impossible troop count")
    for key, cap in [("ships_lost", row["ships"]), ("aircraft_lost", row["aircraft"]),
                     ("deployed", settings["support"]), ("escorts_lost", data["deployed"]),
                     ("carrier_lost", int(case.cover == "carrier"))]:
        if data[key] > cap:
            raise ValueError(f"invalid {key}")
    return dict(row, result=fields["result"], sea=fields["sea"], air=fields["air"], **data)


def controller(prior):
    ai = run.duel.pair.AI
    code = {"engagement.lua": (HERE / "waves.lua").read_bytes(),
            "fleet_current.lua": (ai / "lib" / "navy.lua").read_bytes(),
            "airlift.lua": (ai / "classic_lua" / "airlift.lua").read_bytes()}
    if prior:
        code["fleet_prior.lua"] = prior.read_bytes()
    return code


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=landings.sim.DEFAULT_EXE)
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--prior-navy", type=Path, help="also run with this earlier lib/navy.lua")
    parser.add_argument("--seeds", type=int, nargs="+", default=[3501, 3506, 3516])
    parser.add_argument("--sizes", type=int, choices=[14, 50], nargs="+", default=[50])
    parser.add_argument("--routes", choices=ROUTES, nargs="+", default=list(ROUTES))
    parser.add_argument("--defenses", choices=DEFENSES, nargs="+", default=["none", "fighters", "subs"])
    parser.add_argument("--cover", choices=COVER, nargs="+", default=["none"])
    args = parser.parse_args()
    fields = (args.seeds, args.sizes, args.routes, args.defenses, args.cover)
    if any(len(set(values)) != len(values) for values in fields):
        parser.error("use distinct values per option")
    if args.prior_navy and "air" in args.routes:
        parser.error("choose sea or mixed routes for a navy comparison")
    versions = ["prior", "current"] if args.prior_navy else ["current"]
    cases = [Wave(*values) for values in product(*fields, versions)]
    out = args.out.resolve()
    files = controller(args.prior_navy)
    out.mkdir(parents=True)
    run.dump(out / "sources.json", {name: hashlib.sha256(content).hexdigest() for name, content
             in {**files, "island_site.lua": (HERE / "island_site.lua").read_bytes()}.items()})
    with (out / "waves.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, COLUMNS)
        writer.writeheader()
        for case, trace in landings.island_games(out, args.data, args.exe, cases, files):
            row = score(case, trace)
            writer.writerow(row)
            stream.flush()
            print(case.seed, case.roster, case.version, row["result"], row.get("landed", "-"), flush=True)


if __name__ == "__main__":
    main()
