"""Build paired encounters where defenders arrive during an attack on a barracks."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s


MARINE, LEOPARD = "inf11_marine", "tank12_leopard"
FURIES, SPECTRE = "mech_furies", "a_helicopterat13_spectre"
THOR = "gun_at13_thor_at_gun"
STINGER, FLAK, SAM = "aa10_stinger_soldier", "n10_aa_tank", "n13_aa_tank_skywatcher"
LANDING = (MARINE,)*16 + (LEOPARD,)*5
MIXED = (LEOPARD,)*4 + (SPECTRE,)*4 + (FURIES, THOR, THOR)


def rosters():
    spear = ("inf02_spearman",)
    yield "spears", 2, spear*8 + (s.BOW,)*4, spear*8
    yield "pikes", 3, (s.PIKE,)*12, (s.SWORD,)*8
    yield "bows", 3, (s.PIKE,)*8 + (s.BOW,)*6, (s.PIKE,)*9
    yield "muskets", 7, (s.MUSKETEER,)*15, (s.MUSKETEER,)*10
    yield "rifles", 9, ("inf10_doughboy",)*16, ("inf10_doughboy",)*12
    yield "tanks", 11, LANDING, (LEOPARD,)*6
    yield "gunships", 12, LANDING, (SPECTRE,)*4
    yield "beach", 12, LANDING, MIXED
    yield "mechs", 12, ("mech_minotaur",)*10 + ("tank13_gladiator",)*3, (THOR,)*10 + (MARINE,)*8


def screens():
    """Keep within one Marine of the original army's nominal cost."""
    yield "standard", LANDING
    for label, unit in (("foot", STINGER), ("tank", FLAK), ("sam", SAM)):
        for n in (2, 4, 6, 8):
            escort = (LEOPARD,)*(3 if n <= 4 else 2) + (unit,)*n
            count = (s.cost(LANDING) - s.cost(escort)) // s.cost([MARINE])
            yield label+str(n), (MARINE,)*count + escort


def air_defense():
    for name, guards in (("tanks", (LEOPARD,)*6), ("gunships", (SPECTRE,)*4), ("beach", MIXED)):
        for label, units in screens():
            yield name+"_"+label, 12, units, guards


def explosives():
    cover = (LEOPARD,)*4 + (FURIES, THOR, THOR)
    screen = (MARINE,)*10 + (LEOPARD,)*3 + (SAM,)*5
    for name, guards in (("one", (FURIES,)), ("three", (FURIES,)*3), ("five", (FURIES,)*5),
                         ("cover", cover), ("full", MIXED)):
        for label, units in (("troops", LANDING), ("armor", (LEOPARD,)*10), ("aa", screen)):
            yield name+"_"+label, 12, units, guards


PANELS = {"ages": rosters, "air": air_defense, "explosives": explosives}


def panel(seed, seats=(1, 2), times=(24,), name="ages", width=10):
    for label, age, force, defenders in PANELS[name]():
        for seat in seats:
            for t in times:
                for policy in ("classic", "pilot"):
                    yield s.Battle(label, seed, force, (s.BARRACKS,)+defenders, seat=seat, order=policy,
                                   response="classic", gap=12, width=width, start_epoch=age,
                                   arrivals=(t,)*len(defenders))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--seeds", nargs="+", type=int, required=True)
    p.add_argument("--times", nargs="+", type=int, default=[24], help="Defender arrival times in seconds")
    p.add_argument("--panel", choices=PANELS, default="ages")
    p.add_argument("--width", type=int, default=10, choices=range(4, 13))
    p.add_argument("--first", action="store_true", help="Use just the first seat for a quick screen")
    args = p.parse_args()
    seats = (1,) if args.first else (1, 2)
    games = [case for seed in args.seeds for case in panel(seed, seats, args.times, args.panel, args.width)]
    if len({b.encounter() for b in games}) != len(games):
        p.error("duplicate encounter")
    with args.output.open("x") as f:
        json.dump([b.record() for b in games], f)
    print(len(games), "encounters")


if __name__ == "__main__":
    main()
