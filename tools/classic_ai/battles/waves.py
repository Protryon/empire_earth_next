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


# The attacker pays for fighters and the defender pays for
# interceptors. Other hardware is placed by the fixture. This measures
# the crossing, including the loss of the vehicles, not production time.
ROUTES = ("sea", "air", "mixed")
DECISIONS = ("choice", "limited")
PATROL = {"fighters", "strike"}
DEFENSES = {
    "none": ("none", 0),
    "tower": ("b_guard_tower_ww1", 1),
    "digital": ("b_guard_tower_digital", 1),
    "guns": ("b_aa10_gun_88mm", 3),
    "fighters": ("a_fighter12_f_15", 3),
    "strike": ("a_strafe_fighter12_stealth_fighter", 3),
    "subs": ("s12_nautilus_submarine", 2),
    "battleships": ("s11_bismarck_battleship", 2),
}
COVER = {
    "none": ("none", 0),
    "bombard": ("s11_bismarck_battleship", 2),
    "flank": ("s11_bismarck_battleship", 2),
    "trident": ("s12_trident_submarine", 1),
    "pair": ("s12_trident_submarine", 2),
    "cruisers": ("s10_cruiser", 2),
    "cruiser": ("s10_cruiser", 1),
    "carrier": ("a_carrierfighter12_f_14", 5),
    "airport": ("a_fighter12_f_15", 3),
    "relay": ("a_fighter12_f_15", 4),
}
METRICS = ("ms first peak last halfway landed assembled lost home other aboard "
           "ships_lost aircraft_lost deployed escorts_lost carrier_lost").split()
COLUMNS = ["seed", "version", "n", "route", "defense", "cover", "ships", "aircraft", "result",
           "wait", "cleared", "release", "probe", "scout_lost", "advance", "arrival",
           "selected", "visible", "covering", "aa", "gun", "recalled", "sweep", "near", "relief",
           "sea", "air", *METRICS, "reserve", "recheck", "pending", "cruisers", "cruisers_lost"]


@dataclass(frozen=True)
class Wave:
    seed: int
    n: int
    route: str
    defense: str
    cover: str
    version: str = "current"
    preparation: int = 0
    confirm: bool = False
    spotter: bool = False
    advance: str = "beach"
    sweep: bool = False
    reserve: bool = False
    cruisers: bool = False
    recheck: bool = False
    guard_upgrades = True
    gun_levels = range_trial = False
    epoch = 11

    @property
    def seconds(self):
        return self.wait + 510 + (180 if self.confirm else 90 if self.sweep else 0)

    @property
    def wait(self):
        planes = self.defense in PATROL or self.cover in ("carrier", "airport", "relay")
        return self.preparation + (170 if planes else 11)

    @property
    def method(self):
        return self.version

    @property
    def roster(self):
        return f"{self.n}-{self.route}-{self.defense}-{self.cover}"

    def settings(self):
        split = 7 if self.n == 14 else 21
        by_sea = {"air": 0, "sea": self.n, "mixed": split, "choice": self.n, "limited": split}[self.route]
        capacity = self.n if self.route == "choice" else self.n - by_sea
        defender, batteries = DEFENSES[self.defense]
        escort, support = COVER[self.cover]
        return dict(version=self.version, n=self.n, by_sea=by_sea, vessels=(by_sea + 6) // 7,
                    hulls=(capacity + 4) // 5, choose=int(self.route in DECISIONS),
                    defense=self.defense, defender=defender,
                    batteries=batteries, cover=self.cover, escort=escort, support=support,
                    wait=self.wait * 1000, confirm=int(self.confirm), spotter=int(self.spotter),
                    patrol=int(self.defense in PATROL), advance=self.advance, sweep=int(self.sweep),
                    reserve=int(self.reserve), cruisers=int(self.cruisers), recheck=int(self.recheck))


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
    scramble = case.defense == "fighters" and "scramble ready" in logs
    if case.defense in PATROL and "patrol ready" not in logs and not scramble:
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
    # Placed ships must all be present. A carrier can sink before
    # its last fighter has been trained.
    if case.cover != "carrier" and data["deployed"] != settings["support"]:
        raise ValueError("incomplete support")
    cleared = [int(msg.partition("ms=")[2]) for msg in logs if msg.startswith("defense cleared ")]
    if len(cleared) > 1 or (cleared and (case.defense == "none" or not 0 < cleared[0] <= case.seconds * 1000)):
        raise ValueError("invalid clearance")
    wait, release = settings["wait"], "scheduled"
    orders = [msg for msg in logs if msg.startswith("release ")]
    if len(orders) != int(case.confirm):
        raise ValueError("missing or unexpected release")
    if orders:
        order = dict(token.split("=") for token in orders[0].split()[1:])
        release, wait = order["why"], int(order["ms"])
        if wait < settings["wait"] or release not in ("clear", "timeout"):
            raise ValueError("invalid boarding order")
        if release == "timeout" and wait < settings["wait"] + 180000:
            raise ValueError("early timeout")
    probes = [int(msg.partition("ms=")[2]) for msg in logs if msg.startswith("probe ")]
    scout = [int(msg.partition("live=")[2]) for msg in logs if msg.startswith("scout ")]
    if len(probes) > int(case.spotter) or len(scout) != int(case.spotter) or sum(scout) not in (0, 1):
        raise ValueError("inconsistent spotter counts")
    arrival = [int(msg.partition("ms=")[2]) for msg in logs if msg.startswith("arrival ")]
    if len(arrival) > 1 or (arrival and (case.advance == "beach" or arrival[0] < 1)):
        raise ValueError("invalid cruiser arrival")
    selections = [msg for msg in logs if msg.startswith("select ")]
    recalls = sum(msg.startswith("recall ") for msg in logs)
    if len(selections) != settings["choose"] or recalls > settings["choose"]:
        raise ValueError("missing or duplicate route decision")
    decision = {}
    if selections:
        s = dict(token.split("=", 1) for token in selections[0].split()[1:])
        route, visible, covering = s["route"], int(s["visible"]), int(s["cover"])
        if visible not in (0, 1) or not 0 <= covering <= 2:
            raise ValueError("invalid sighting or cover count")
        flies = route in ("air", "mixed")
        sails = route in ("sea", "mixed")
        if route not in (*ROUTES, "hold") or (recalls and not flies):
            raise ValueError("invalid route decision")
        if flies and (s["aa"] != "-" or visible != 1 or covering < 2):
            raise ValueError("flight without cover")
        if sails and s["gun"] != "-":
            raise ValueError("unsafe crossing")
        if (fields["air"] != "none") != flies or (fields["sea"] != "none") != sails:
            raise ValueError("departure conflicts with decision")
        if route == "hold" and (data["peak"] or data["landed"] or data["aboard"]):
            raise ValueError("movement during hold")
        decision = dict(selected=route, visible=visible, covering=covering, aa=s["aa"], gun=s["gun"],
                        recalled=recalls)
    sweeps = [msg for msg in logs if msg.startswith("sweep ")]
    if len(sweeps) != int(case.sweep):
        raise ValueError("missing or duplicate sweep")
    if sweeps:
        record = dict(token.split("=", 1) for token in sweeps[0].split()[1:])
        why, near, ms = record["why"], int(record["near"]), int(record["ms"])
        if not selections or near not in (0, 1) or ms < wait or why not in ("close", "contact", "timeout"):
            raise ValueError("invalid sweep")
        if why == "close" and not (near and visible and covering >= 2):
            raise ValueError("escort has not reached the shore")
        if why == "contact" and s["aa"] == s["gun"] == "-":
            raise ValueError("no contact")
        if why == "timeout" and ms < wait + 90000:
            raise ValueError("early timeout")
        decision.update(sweep=why, near=near)
        wait = ms
    seen = [int(msg.partition("ms=")[2]) for msg in logs if msg.startswith("pending ")]
    if seen and (not case.recheck or len(seen) != 1 or not settings["wait"] <= seen[0] < wait):
        raise ValueError("invalid resurvey")
    count = 2 * int(case.cruisers)
    pickets = [int(msg.partition("live=")[2]) for msg in logs if msg.startswith("screen live=")]
    if (logs.count("screen ready") != int(case.cruisers) or len(pickets) != int(case.cruisers)
            or not 0 <= sum(pickets) <= count):
        raise ValueError("missing or invalid cruiser screen")
    relief = [int(msg.partition("n=")[2]) for msg in logs if msg.startswith("relief ")]
    minimum = 2 if case.cover == "relay" else 1
    if len(relief) > 1 or (relief and (not case.sweep or case.cover not in ("airport", "relay") or
                                     fields["air"] == "none" or not minimum <= relief[0] <= data["deployed"])):
        raise ValueError("unexpected relief flight")
    return dict(row, result=fields["result"], sea=fields["sea"], air=fields["air"],
                relief=sum(relief), **decision,
                reserve=int(case.reserve), recheck=int(case.recheck), pending=seen[0] if seen else 0,
                cruisers=count, cruisers_lost=count - sum(pickets),
                advance=case.advance, arrival=arrival[0] if arrival else 0,
                probe=probes[0] if probes else 0, scout_lost=int(case.spotter) - sum(scout),
                wait=wait, cleared=cleared[0] if cleared else 0, release=release, **data)


def controller(prior):
    ai = run.duel.pair.AI
    code = {"engagement.lua": (HERE / "waves.lua").read_bytes(),
            "fleet_current.lua": (ai / "lib" / "navy.lua").read_bytes()}
    for name in ("lift.lua", "airlift.lua"):
        code[name] = (ai / "classic_lua" / name).read_bytes().replace(
            b'require("lib.navy")', b'require("fleet_current")')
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
    parser.add_argument("--routes", choices=ROUTES + DECISIONS, nargs="+", default=list(ROUTES),
                        help="choice offers two full fleets, limited needs both for the whole army")
    parser.add_argument("--defenses", choices=DEFENSES, nargs="+", default=["none", "fighters", "subs"])
    parser.add_argument("--cover", choices=COVER, nargs="+", default=["none"])
    parser.add_argument("--preparation", type=int, default=0, help="extra seconds of support before boarding")
    parser.add_argument("--confirm", action="store_true", help="wait until the attacker sees the tower is gone")
    parser.add_argument("--spotter", action="store_true", help="send a scout after the guns stop firing")
    parser.add_argument("--sweep", action="store_true", help="allow the escort to reach the shore before choosing")
    parser.add_argument("--reserve", action="store_true", help="keep parked fighters for relief")
    parser.add_argument("--cruisers", action="store_true", help="send two cruisers ahead from home")
    parser.add_argument("--recheck", action="store_true", help="review blocked routes during the sweep")
    parser.add_argument("--advance", choices=("beach", "together", "ahead"), default="beach",
                        help="place cruisers off the beach or send them from home at boarding or at startup")
    args = parser.parse_args()
    fields = (args.seeds, args.sizes, args.routes, args.defenses, args.cover)
    if any(len(set(values)) != len(values) for values in fields):
        parser.error("use distinct values per option")
    if args.prior_navy and set(args.routes) - {"sea", "mixed"}:
        parser.error("choose sea or mixed routes for a navy comparison")
    versions = ["prior", "current"] if args.prior_navy else ["current"]
    if args.preparation < 0:
        parser.error("preparation cannot be negative")
    if args.confirm and (set(args.defenses) - {"tower", "digital"} or "none" in args.cover):
        parser.error("confirmation requires a tower and support")
    if args.spotter and not args.confirm:
        parser.error("a spotter requires --confirm")
    if args.advance != "beach" and set(args.cover) - {"cruiser", "cruisers"}:
        parser.error("the approach test needs cruiser cover")
    if args.sweep and (args.confirm or set(args.routes) - set(DECISIONS) or "none" in args.cover):
        parser.error("sweep needs a decision and escorts, without tower confirmation")
    if "relay" in args.cover and not args.sweep:
        parser.error("reserve fighters require a sweep")
    if args.recheck and not args.sweep:
        parser.error("a second look needs a sweep")
    if (args.reserve or args.cruisers) and (not args.sweep or set(args.cover) - {"airport", "relay"}):
        parser.error("reserve and cruiser support need a sweep from an airport")
    cases = [Wave(*values, preparation=args.preparation, confirm=args.confirm, spotter=args.spotter,
                  advance=args.advance, sweep=args.sweep, reserve=args.reserve, cruisers=args.cruisers,
                  recheck=args.recheck)
             for values in product(*fields, versions)]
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
