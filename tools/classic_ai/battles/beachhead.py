"""Run a Bronze sea crossing followed by five minutes of real fighting on shore."""
import argparse
import csv
from dataclasses import dataclass
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import landings
import exchange

# Recreate two observed departures. Line, pair and battery each take
# 24 places. With the third ship, vanguard costs about the same as
# pair with two heavy escorts.
ARMIES = {"guns": (0, 2), "small": (7, 2), "line": (24, 0),
          "pair": (20, 2), "battery": (16, 4), "vanguard": (32, 2),
          "column": (30, 4), "large": (32, 6)}
SUPPORT = {"none": ("none", 0), "heavy": ("s04_bronze_battleship_pentakonter", 2),
           "frigate": ("s04_bronze_frigate", 2), "squadron": ("s04_bronze_frigate", 4),
           "galley": ("s04_bronze_galley", 2)}
TIMES = (30, 90, 300)
LINE, GUN, SHIP = "inf04_phalanx", "gun_siege04_catapult", "s04_bronze_transport"
TOWER, HORSE, BOW = "b_guard_tower_bronze", "cav03_horseman", "arch03_simple_bowman_flaming"


@dataclass(frozen=True)
class Assault:
    seed: int
    roster: str
    support: str
    horses: int
    depth: int
    bows: int = 0
    siege: int = 1
    seconds: int = 900
    epoch = 3
    range_trial = guard_upgrades = gun_levels = False

    @property
    def method(self):
        return f"{self.support}-{self.horses}-{self.bows}-{self.depth}-{self.siege}"

    def __post_init__(self):
        if not (0 <= self.horses <= 18 and 0 <= self.bows <= 12 and 4 <= self.depth <= 10):
            raise ValueError("defenders outside the deployment strip")
        if self.seconds < 310:
            raise ValueError("allow five minutes of follow-up")

    def settings(self):
        line, guns = ARMIES[self.roster]
        cover, n = SUPPORT[self.support]
        return dict(line=line, guns=guns, hulls=(line+2*guns+11)//12,
                    support=n, cover=cover, horses=self.horses, bows=self.bows, depth=self.depth, siege=self.siege,
                    latest=(self.seconds-304)*1000)


def controller():
    ai = HERE.parents[2] / "data" / "ai"
    return {"engagement.lua": (HERE / "beachhead.lua").read_bytes(),
            "landing_groups.lua": (ai / "lib/groups.lua").read_bytes(),
            "landing_navy.lua": (ai / "lib/navy.lua").read_bytes(),
            "landing_siege.lua": (ai / "classic_lua/siege.lua").read_bytes().replace(
                b'require("lib.groups")', b'require("landing_groups")')}


def costs(row, deaths, until, prices):
    """Score losses on both shores, including casualties before the last ship unloads."""
    owned = {LINE: row["line"], GUN: row["guns"], SHIP: row["hulls"]}
    if row["support"]:
        owned[row["cover"]] = row["support"]
    foes = {HORSE: row["horses"], BOW: row["bows"]}
    row.update(force_cost=sum(prices[name]*n for name, n in owned.items()),
               guard_cost=prices[TOWER] + sum(prices[name]*n for name, n in foes.items()))
    lost = slain = early = bombardment = guns_lost = soldiers_lost = 0
    for ms, player, name, by in deaths:
        if ms > until:
            continue
        if player == "p1" and name in owned:
            lost += prices[name]
            if name in (LINE, GUN) and ms < row["land_ms"]:
                early += 1
            guns_lost += name == GUN
            soldiers_lost += name in (LINE, GUN)
        if player == "p2" and name in foes:
            slain += prices[name]
            bombardment += by == row["cover"]
    # The final arrival list can omit a living passenger, e.g. one
    # still at home or off the selected island when unloading ends.
    outside = row["line"] + row["guns"] - soldiers_lost - row["line_300"] - row["guns_300"]
    if outside < 0 or row["guns_300"] + guns_lost > row["guns"]:
        raise ValueError("inconsistent death count")
    row.update(early_losses=early, guns_lost=guns_lost, escort_kills=bombardment,
               soldiers_lost=soldiers_lost, outside_group=outside,
               force_lost=lost, guard_lost=slain, field_exchange=slain-lost,
               tower_destroyed=int(row["hp_300"] == 0),
               cleared=int(row["hp_300"] == row["guards_300"] == 0
                           and row["line_300"] + row["guns_300"] > 0))


def score(case, trace, prices=None):
    if "next.error" in trace:
        raise ValueError("script failure")
    row = dict(seed=case.seed, roster=case.roster, escort=case.support, **case.settings())
    defense, follow, landed, stop = [], {}, None, None
    deaths, exits = [], {}
    for line in trace.splitlines():
        if " cp unit.death " in line:
            _, msg = line.split("EE-AI ", 1)
            ms, player, rest = msg.split(None, 2)
            args = dict(arg.split("=", 1) for arg in rest.split() if "=" in arg)
            killer = args.get("killer", "").split(":")
            deaths.append((int(ms), player, args["unit"], killer[1] if len(killer) > 1 else ""))
        if "next.print beach." not in line:
            continue
        msg = line.partition("next.print beach.")[2].partition(" |")[0]
        event, _, text = msg.partition(" ")
        if event == "skip":
            return dict(row, result=text.strip())
        f = dict(field.split("=", 1) for field in text.split() if "=" in field)
        if event == "off":
            if f["unit"] in exits:
                raise ValueError("duplicate passenger")
            exits[f["unit"]] = (int(f["ms"]), int(f["gun"]))
        if event == "defense":
            defense.append((int(f["ms"]), int(f["hp"]), int(f["guards"])))
        if event == "guard":
            row.update(initial_hp=int(f["hp"]), tower_range=int(f["range"]))
        if event == "stop":
            stop = f["reason"]
        if event == "land":
            if landed is not None:
                raise ValueError("multiple landings")
            landed = int(f["ms"])
            row.update(land_ms=landed, landed_line=int(f["line"]), landed_guns=int(f["guns"]))
        if event == "follow":
            at = int(f["at"])
            if at in follow:
                raise ValueError("duplicate follow-up")
            follow[at] = f
    if not defense or (landed is None) == (stop is None):
        raise ValueError("incomplete or contradictory encounter")
    row.update(exits=len(exits), guns_off=sum(t[1] for t in exits.values()),
               first_ms=min((t[0] for t in exits.values()), default=None))
    if stop:
        return dict(row, result=stop)
    if row["first_ms"] is None:
        raise ValueError("missing passenger exit")
    row["span_ms"] = landed - row["first_ms"]
    if set(follow) != set(TIMES) or "initial_hp" not in row:
        raise ValueError("missing follow-up")
    if not (0 <= row["landed_guns"] <= row["guns_off"] <= row["guns"]
            and 0 <= row["landed_line"] <= row["exits"] - row["guns_off"] <= row["line"]
            and all(ms <= landed for ms, _ in exits.values())):
        raise ValueError("inconsistent passenger counts")
    row["result"] = "landed"
    previous = dict(line=row["landed_line"], guns=row["landed_guns"], ships=row["support"])
    for t in (0, *TIMES):
        at = int(follow[t]["ms"]) if t else landed
        if t:
            if not landed+1000*t <= at < landed+1000*t+3000:
                raise ValueError("incorrect follow-up time")
            for key in previous:
                alive = int(follow[t][key])
                if not 0 <= alive <= previous[key]:
                    raise ValueError("inconsistent survivors")
                row[f"{key}_{t}"] = previous[key] = alive
        seen = next((r for r in reversed(defense) if r[0] <= at), None)
        if seen is None:
            raise ValueError("missing initial defense")
        _, hp, guards = seen
        row[f"hp_{t}"] = hp
        row[f"guards_{t}"] = guards
    costs(row, deaths, int(follow[300]["ms"]), prices or exchange.prices())
    return row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--data", type=Path, required=True)
    p.add_argument("--exe", type=Path, required=True)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    p.add_argument("--armies", nargs="+", choices=ARMIES, default=["small", "column"])
    p.add_argument("--ships", nargs="+", choices=SUPPORT, default=["none"])
    p.add_argument("--horses", type=int, nargs="+", default=[4])
    p.add_argument("--bows", type=int, default=0)
    p.add_argument("--depth", type=int, default=6)
    args = p.parse_args()
    cases = [Assault(seed, army, support, horses, args.depth, args.bows)
             for seed in args.seeds for army in args.armies for support in args.ships for horses in args.horses]
    if len(set(cases)) != len(cases):
        p.error("use distinct seeds, armies and escorts")
    prices = exchange.prices()
    out = args.out.resolve()
    out.mkdir(parents=True)
    rows = []
    for case, trace in landings.island_games(out, args.data, args.exe, cases, controller()):
        row = score(case, trace, prices)
        print(case.seed, case.roster, case.method, row["result"], row.get("line_300"), row.get("hp_300"), flush=True)
        rows.append(row)
    with (out / "beach.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(dict.fromkeys(k for r in rows for k in r)), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
