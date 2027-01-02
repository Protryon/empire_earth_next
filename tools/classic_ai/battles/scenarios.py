"""Inputs for two-sided land engagements, using the same counter and price tables as Classic."""
import csv
from dataclasses import dataclass, asdict, replace
from functools import cache
import hashlib
import json
from pathlib import Path
import random
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import exchange
from artillery import BASILISK, BOMBARD, CATAPULT as GUN, SERPENTINE, TO_INDUSTRIAL as GUNS, TREBUCHET

MAX_SIDE = 48
RAM = "siege04_ram"
TOWER = "b_guard_tower_bronze"
WALL = "b_wall_bronze"
PIKE = "inf04_phalanx"
SWORD = "inf04_short_sword"
BOW = "arch03_simple_bowman"
ELEPHANT = "arch04_elephant_archer"
JAVELIN = "inf04_javelin"
HORSE = "cav03_horseman"
LANCER = "cav04_bronze_spear_cavalry"
PILUM = "inf05_pilum"
CATAPHRACT = "cav05_cataphract"
BARBARIAN = "inf05_barbarian"
COMPOSITE = "arch05_composite_bow"
BARRACKS = "b_barracks"
FIELD = (PIKE, SWORD, BOW, JAVELIN, HORSE, LANCER)
EARLY = ("reserve", "wing", "split", "both")
WINGS = ("focus", "flank", "pincer", *EARLY)
DARK = (PILUM, CATAPHRACT, BARBARIAN, COMPOSITE)
PIKEMAN = "inf06_pikeman"
HALBERDIER = "inf08_halberdier"
GRENADIER = "inf09_grenadier"
EARLY_TOWERS = ("b_guard_tower_paleo", "b_guard_tower_copper")
TOWERS = (TOWER, "b_guard_tower_middle", "b_guard_tower_imperial", *EARLY_TOWERS)
WALLS = (WALL, "b_wall_middle", "b_wall_imperial")
KNIGHT = "cav06_knight"
ROYAL = "cav07_royal_cuirassier_sword"
IMPERIAL = "cav09_imperial_cuirassier_sword"
CARABINEER = "cav07_carabineers_gun"
DRAGOON = "cav09_dragoon_gun"
LONGBOW = "arch06_long_bow"
ARQUEBUS = "inf07_arquebus"
MUSKETEER = "inf08_musketeer"
SHARPSHOOTER = "inf08_sharpshooter"
HAND_CANNONEER = "inf08_hand_cannoneer"
CULVERIN = "gun_cannon07_culverin_cannon"
BRONZE_CANNON = "gun_cannon09_bronze_cannon"
BUILDINGS = (*TOWERS, *WALLS, BARRACKS)
# Additional units observed in the tracked Bronze to Renaissance columns.
COLUMN_TROOPS = (ELEPHANT, "arch04_chariot_archer", "arch05_cross_bow", "arch06_cavalry_archer", "cav05_persian_cavalry",
                 "gun_spear04_stone_thrower", "gun_spear06_balistae", "inf05_viking", "inf06_longsword",
                 "siege06_heavy_ram", "cav04_war_elephant")
COPPER = ("inf02_sampson", "inf02_spearman", "inf03_maceman")
MODERN = ("inf10_doughboy", "inf10_machine_gun", "inf11_marine", "inf12_heavy_mortar",
          "tank12_leopard", "aa10_stinger_soldier", "a_helicopterat13_spectre",
          "gun_at13_thor_at_gun", "mech_furies", "mech_minotaur", "tank13_gladiator", "inf13_sentinel",
          "n10_aa_tank", "n13_aa_tank_skywatcher")
TROOPS = (*COPPER, *COLUMN_TROOPS, *FIELD, *DARK, *GUNS, RAM, PIKEMAN, HALBERDIER, GRENADIER, KNIGHT, ROYAL, IMPERIAL,
          LONGBOW, ARQUEBUS, MUSKETEER, SHARPSHOOTER, HAND_CANNONEER, CULVERIN, BRONZE_CANNON,
          CARABINEER, DRAGOON, *MODERN)
WEAPONS = (*TROOPS, *BUILDINGS)
EPOCHS = ("prehistoric_age", "stone_age", "copper_age", "bronze_age", "dark_age",
          "middle_ages", "renaissance", "imperial_age", "industrial_age", "atomic_age_ww1",
          "atomic_age_ww2", "atomic_age_modern", "digital_age")


def read_table(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        return {r["id"]: r for r in csv.DictReader(line for line in f if not line.startswith("#"))}


@cache
def objects():
    return read_table(exchange.TREE.with_name("dbobjects.csv"))


@cache
def families():
    return read_table(exchange.TREE.with_name("dbfamily.csv"))


@cache
def prices():
    values = exchange.prices()
    if any(not values.get(name) for name in WEAPONS):
        raise ValueError("missing or ambiguous list price")
    return values


def cost(army):
    return sum(prices()[u] for u in army)


def matchup(source, target):
    """Describe Classic's preference and the directional family lookup. Never roll damage here."""
    unit, foe = objects()[source], objects()[target]
    kind = int(unit["mAIKind"])
    counters = [int(foe[f"mCounterKind{i}"]) for i in range(1, 4)]
    weight = sum(w for k, w in zip(counters, (3, 2, 1), strict=True) if k and k == kind)
    family = families()[foe["mFamily"]]
    percent = int(family[f'mDamage[{unit["mAmmoType"]}]'])
    weapon = unit["mWeapon"]
    return dict(source=source, target=target, counter_weight=weight, family_pct=percent, weapon=weapon,
                attack=int(unit["mAttack"]), armor=int(foe[f"m{weapon.capitalize()}Armor"]),
                reach=float(unit["mRange"]), target_reach=float(foe["mRange"]),
                reload_s=float(unit["mReloadTime"]), speed=float(unit["mMaxVelocity"]),
                hp=int(unit["mHitPoints"]), target_hp=int(foe["mHitPoints"]),
                price=cost([source]), target_price=cost([target]))


def premade(battle):
    """Germany buffs tanks. Keep older battles and the separate crossing fixtures unchanged."""
    if hasattr(battle, "opponent_civ"):
        return battle.opponent_civ
    return "Carthage" if isinstance(battle, Battle) and battle.epoch >= 9 else "Germany"


def responses(enemy, candidates=FIELD):
    """Sort by Classic's 3/2/1 preference and break ties with the target family's damage factor."""
    ranks = [matchup(u, enemy) for u in candidates]
    return [r["source"] for r in sorted(ranks, key=lambda r: (-r["counter_weight"], -r["family_pct"]))
            if r["family_pct"] > 0]


def ranks(troops, width):
    for start in range(0, len(troops), width):
        row = troops[start:start+width]
        for i, name in enumerate(row):
            yield name, start // width, i - len(row)//2


@dataclass(frozen=True)
class Battle:
    label: str
    seed: int
    attack: tuple
    defense: tuple
    order: str = "classic"
    response: str = "defend"
    seat: int = 1
    gap: int = 14
    width: int = 10
    facing: int = 1
    start_epoch: int | None = None
    footprint: tuple = ()
    arrivals: tuple = ()
    arrival_spacing: int = 1
    repair: bool = False
    battery_lag: int = 0
    range_trial: str = ""
    tower_range: bool = False
    raid: bool = False
    retreat_tiles: int = 0
    battery_lead: int = 0
    guard_upgrades: str = ""
    gun_levels: tuple = ()

    def __post_init__(self):
        if not isinstance(self.label, str) or not self.label or any(
                type(n) is not int for n in (self.seed, self.seat, self.facing, self.gap, self.width)):
            raise ValueError("expected a name and integer formation parameters")
        if (self.seat not in (1, 2) or self.facing not in (-1, 1) or self.gap not in range(12, 23, 2)
                or not 4 <= self.width <= 12 or not 1 <= self.seed < 2**31):
            raise ValueError("unsupported map, separation or frontage")
        if not self.attack or not self.defense or max(len(self.attack), len(self.defense)) > MAX_SIDE:
            raise ValueError(f"expected 1 to {MAX_SIDE} units on each side")
        if set(self.attack) - set(TROOPS) or set(self.defense) - set(WEAPONS) - {"citizen"}:
            raise ValueError("unsupported land roster")
        if self.range_trial not in ("", "control", "ready", "late", "extra", "attack", "pikes") or (
                self.range_trial and (self.epoch != 3 or GUN not in self.attack or self.arrivals
                                      or set(self.attack) - {GUN, PIKE})):
            raise ValueError("expected a Bronze catapult range comparison")
        if self.range_trial in ("attack", "pikes") and PIKE not in self.attack:
            raise ValueError("expected Phalanx escorts")
        if not isinstance(self.gun_levels, tuple) or self.gun_levels and (
                len(self.gun_levels) != 2 or any(type(n) is not int or not 0 <= n <= 2 for n in self.gun_levels)
                or self.epoch != 3 or self.range_trial or self.arrivals or self.repair or self.raid
                or self.guard_upgrades or self.response not in ("defend", "classic", "hold_trial")
                or self.order not in ("classic", "pilot", "groups")
                or GUN not in self.attack or GUN not in self.defense
                or set(self.attack + self.defense).intersection(GUNS) != {GUN}):
            raise ValueError("expected a range level for each of two Bronze catapult groups")
        if type(self.tower_range) is not bool or self.tower_range and (not self.range_trial or TOWER not in self.defense):
            raise ValueError("tower range requires a battery comparison against towers")
        crew = self.defense.count("citizen")
        if type(self.raid) is not bool or self.raid and (
                self.order not in ("classic", "groups") or self.response != "hunt"
                or self.repair or self.arrivals or self.range_trial or set(self.defense).intersection(BUILDINGS)
                or not set(self.defense).intersection(TROOPS)):
            raise ValueError("expected an open raid against a field guard")
        if (type(self.retreat_tiles) is not int or not 0 <= self.retreat_tiles <= 24
                or self.retreat_tiles and not self.raid):
            raise ValueError("expected a short return lane for raiders")
        if type(self.repair) is not bool or (self.repair and not crew):
            raise ValueError("expected a repair crew")
        if crew and not self.raid:
            field = [u for u in self.defense if u not in BUILDINGS]
            if (self.response != "hunt" or not set(self.defense).intersection(TOWERS)
                    or not set(field).intersection(TROOPS)
                    or any(u == "citizen" and t for u, t in zip(field, self.arrivals))):
                raise ValueError("workers must start beside a guarded tower")
        if self.start_epoch is not None and (type(self.start_epoch) is not int
                                             or not self.minimum_epoch <= self.start_epoch < len(EPOCHS)):
            raise ValueError("starting epoch does not support these troops")
        if self.defense.count(BARRACKS) > 1 or not set(self.defense)-{*WALLS, BARRACKS}:
            raise ValueError("expected an armed defense and at most one rear objective")
        if (self.order not in ("classic", "rush", "pilot", "groups", "tower_stop", "tower_cross")
                or self.response not in ("classic", "defend", "hunt", "trial", "hold_trial", "charge_gun", *WINGS)):
            raise ValueError("unsupported orders")
        if self.response == "hold_trial" and (
                self.order != "classic" or not self.gun_levels or not set(self.defense).intersection(TOWERS)):
            raise ValueError("a defensive battery trial needs a classic attack on a counterbattery fort")
        if self.response == "charge_gun" and (
                self.order not in ("classic", "pilot") or not set(self.attack).intersection(GUNS)
                or set(self.defense) - {*BUILDINGS, PIKE, PIKEMAN} or not set(self.defense).intersection((PIKE, PIKEMAN))):
            raise ValueError("expected an infantry charge against siege weapons")
        if self.guard_upgrades not in ("", "stock", "attack", "line") or self.guard_upgrades and (
                self.response not in ("hunt", "charge_gun") or self.order not in ("classic", "pilot")
                or self.epoch != 5 or set(self.defense) - {*BUILDINGS, PIKE, HORSE, LANCER, CATAPHRACT, KNIGHT}
                or PIKE not in self.defense
                or self.range_trial or self.arrivals):
            raise ValueError("expected a Phalanx defense for the technology comparison")
        if self.order in ("tower_stop", "tower_cross") and (
                len(self.attack) != 1 or self.attack[0] in (*GUNS, RAM) or len(self.defense) != 1
                or self.defense[0] not in TOWERS or self.response != "defend" or self.range_trial):
            raise ValueError("expected one moving target and one tower")
        if self.order in ("pilot", "groups") and self.response == "trial":
            raise ValueError("change only one controller per test")
        if sum(u in TOWERS for u in self.defense) > 3 or sum(u in WALLS for u in self.defense) > 11:
            raise ValueError("fort too large")
        if type(self.arrival_spacing) is not int or self.arrival_spacing not in (1, 2, 3):
            raise ValueError("invalid reinforcement spacing")
        if (type(self.battery_lag) is not int or not 0 <= self.battery_lag <= 32
                or self.battery_lag and not set(self.attack).intersection(GUNS)):
            raise ValueError("invalid battery lag for this attack")
        if (type(self.battery_lead) is not int or not 0 <= self.battery_lead <= 5
                or self.battery_lead and (self.battery_lag or self.order not in ("classic", "pilot")
                    or not 0 < sum(u in GUNS for u in self.attack) <= self.width)):
            raise ValueError("expected one forward row of guns")
        if self.arrivals:
            guards = [u for u in self.defense if u not in BUILDINGS]
            tower = self.response in ("hunt", "trial") and bool(set(self.defense).intersection(TOWERS))
            relief = (self.response == "classic" and self.defense.count(BARRACKS) == 1
                      and len(guards) == len(self.defense)-1)
            if (not (tower or relief) or self.order not in ("classic", "pilot")
                    or any(u in GUNS for u in guards) or len(self.arrivals) != len(guards)
                    or (tower and self.arrivals[0] != 0) or (relief and not self.arrivals[0])
                    or not self.arrivals[-1]
                    or any(type(t) is not int or t != 0 and not 6 <= t <= 180 for t in self.arrivals)
                    or tuple(sorted(self.arrivals)) != self.arrivals):
                raise ValueError("expected ordered reinforcement times for a guarded tower or barracks")
        tiles = {(x, y) for _, _, x, y in self.slots()}
        if len(tiles) != len(self.attack)+len(self.defense):
            raise ValueError("overlapping deployment")
        if self.footprint and (len(self.footprint) > 256 or
                               any(len(p) != 2 or any(type(n) is not int or abs(n) > 64 for n in p)
                                   for p in self.footprint) or not tiles.issubset(self.footprint)):
            raise ValueError("invalid shared deployment tiles")

    def slots(self):
        """Return local coordinates relative to the centre. Towers stand on the enemy side of walls."""
        for seat, troops, sign in ((self.seat, self.attack, self.facing), (3-self.seat, self.defense, -self.facing)):
            line = -self.gap//2
            towers = [u for u in troops if u in TOWERS]
            walls = [u for u in troops if u in WALLS]
            for i, tower in enumerate(towers):
                yield seat, tower, sign*line, sign*(4*i-2*(len(towers)-1))
            for wall, _, y in ranks(walls, 11):
                yield seat, wall, sign*(line-2), sign*y
            if BARRACKS in troops:
                yield seat, BARRACKS, sign*(line-7), 0
            # In a fort the guard starts just behind its tower, in front of the wall.
            if towers or walls:
                line -= 1
            front = [u for u in troops if u not in GUNS and u not in BUILDINGS]
            for i, (name, row, y) in enumerate(ranks(front, self.width)):
                x = line - row - (row > 0 and bool(walls))
                if self.arrivals and seat != self.seat and self.arrivals[i]:
                    # Start the relief column well behind the barracks.
                    distance = 15 if self.response == "classic" else 9
                    x = line - distance - row
                    y *= self.arrival_spacing
                yield seat, name, sign*x, sign*y
            depth = max(3, (len(front)+self.width-1)//self.width + 1)
            if seat == self.seat:
                depth = -self.battery_lead if self.battery_lead else depth + self.battery_lag
            for name, row, y in ranks([u for u in troops if u in GUNS], self.width):
                yield seat, name, sign*(line-depth-row), sign*y

    def deployment(self):
        """Release new defenders in the rear lane at specified seconds on the game clock."""
        arrivals = iter(self.arrivals)
        for seat, name, x, y in self.slots():
            time = next(arrivals) if self.arrivals and seat != self.seat and name not in BUILDINGS else 0
            yield seat, name, x, y, time

    @property
    def minimum_epoch(self):
        return max(2, max(EPOCHS.index(objects()[u]["mEpoch"]) for u in set(self.attack+self.defense)))

    @property
    def epoch(self):
        # Preserve the original Bronze start on older replays with early units.
        return self.start_epoch if self.start_epoch is not None else max(3, self.minimum_epoch)

    def record(self):
        # Keep the exact case and script token for earlier replays.
        row = asdict(self)
        if self.start_epoch is None:
            row.pop("start_epoch")
        if not self.footprint:
            row.pop("footprint")
        if not self.arrivals:
            row.pop("arrivals")
        if self.arrival_spacing == 1:
            row.pop("arrival_spacing")
        if not self.repair:
            row.pop("repair")
        if not self.battery_lag:
            row.pop("battery_lag")
        if not self.range_trial:
            row.pop("range_trial")
        if not self.tower_range:
            row.pop("tower_range")
        if not self.raid:
            row.pop("raid")
        if not self.retreat_tiles:
            row.pop("retreat_tiles")
        if not self.battery_lead:
            row.pop("battery_lead")
        if not self.guard_upgrades:
            row.pop("guard_upgrades")
        if not self.gun_levels:
            row.pop("gun_levels")
        return row

    def encounter(self):
        """Labels and unused extra frontage do not give an identical fight another vote."""
        return (self.seed, self.epoch, self.seat, self.gap, self.facing, self.footprint,
                tuple(self.slots()), self.arrivals, self.order, self.response, self.repair, self.range_trial,
                self.tower_range, self.raid, self.retreat_tiles, self.guard_upgrades, self.gun_levels)

    def settings(self):
        orders = [self.order, self.response]
        spec = dict(attacker=self.seat, gap=self.gap, facing=self.facing, types=sorted(set(self.attack+self.defense)),
                    units=list(self.slots()), orders=orders if self.seat == 1 else orders[::-1],
                    behind=7 if BARRACKS in self.defense else 0)
        if self.footprint:
            spec["footprint"] = self.footprint
        if self.repair:
            spec["repair"] = 1
        if self.range_trial:
            spec["range_trial"] = self.range_trial
        if self.tower_range:
            spec["tower_range"] = 1
        if self.raid:
            spec["raid"] = 1
        if self.guard_upgrades:
            spec["guard_upgrades"] = self.guard_upgrades
        if self.gun_levels:
            spec["gun_levels"] = self.gun_levels
        if self.retreat_tiles:
            spec["retreat_tiles"] = self.retreat_tiles
        if self.arrivals:
            spec["units"] = [(p, u, x, y, t * 1000) for p, u, x, y, t in self.deployment()]
        spec["token"] = hashlib.sha256(json.dumps(self.record(), sort_keys=True).encode()).hexdigest()[:16]
        return spec

    @classmethod
    def read(cls, row):
        if not isinstance(row, dict) or not all(isinstance(row.get(side), (tuple, list)) for side in ("attack","defense")):
            raise ValueError("expected a roster for each of two players")
        if not isinstance(row.get("gun_levels", ()), (tuple, list)):
            raise ValueError("expected counterbattery range levels as an array")
        return cls(**{**row, "attack": tuple(row["attack"]), "defense": tuple(row["defense"]),
                      "arrivals": tuple(row.get("arrivals", ())),
                      "gun_levels": tuple(row.get("gun_levels", ())),
                      "footprint": tuple(tuple(p) for p in row.get("footprint", ()))})


def army(guns, foot, unit=PIKE):
    return (GUN,)*guns + (unit,)*foot


def siege(seed, guns=5, foot=25, *, strong=False):
    defense = (TOWER,)*2 + (HORSE,)*6 + (BOW,)*6
    if strong:
        defense = (TOWER,)*3 + (WALL,)*9 + (LANCER,)*6 + (SWORD,)*8 + (BOW,)*8
    return Battle("walled" if strong else "open", seed, army(guns, foot), defense)


def lineup(seed, strong=False):
    for guns in (2, 4, 5, 6, 8, 10):
        budget = 3000 - cost([GUN])*guns
        count, left = divmod(budget, cost([PIKE]))
        if count < 0 or left:
            raise ValueError("price table changed, revisit the equal-cost panel")
        yield siege(seed, guns, count, strong=strong)
    for guns in (4, 5):
        # Six + twenty is already in the equal-cost panel.
        yield siege(seed, guns, 20, strong=strong)


def escorts(seed):
    """Five guns. Spend exactly 1,680 on each mobile force, plus two defending towers."""
    guard = ((HORSE,)*14, (LANCER,)*14, (SWORD,)*28, (BOW,)*24,
             (HORSE,)*7 + (SWORD,)*7 + (BOW,)*6)
    screen = ((PIKE,)*28, (SWORD,)*28, (BOW,)*24, (JAVELIN,)*24,
              (PIKE, SWORD)*14, (PIKE,)*14 + (BOW,)*12, (PIKE,)*14 + (JAVELIN,)*12,
              (PIKE, SWORD)*7 + (BOW,)*12)
    if {cost(side) for side in guard+screen} != {1680}:
        raise ValueError("reprice the escort cases")
    for side in guard:
        for team in screen:
            yield Battle("escorts", seed, (GUN,)*5 + team, (TOWER,)*2 + side, response="hunt")


def spaced_reinforcements(cases, spacing):
    """Fix the entrance lanes before running either policy, including shared staging checks."""
    cases = list(cases)
    if not any(b.arrivals for b in cases):
        raise ValueError("expected timed reinforcements")
    wider = [replace(b, arrival_spacing=spacing, footprint=()) for b in cases]
    footprints = {}
    for old, new in zip(cases, wider, strict=True):
        if old.footprint:
            footprints.setdefault(old.footprint, set()).update((x, y) for _, _, x, y in new.slots())
    for old, new in zip(cases, wider, strict=True):
        if old.footprint:
            new = replace(new, footprint=tuple(sorted(footprints[old.footprint])))
        yield new


def relief_cases(seed, large):
    """Stagger mounted reinforcements behind a mixed guard. Only the fixture knows their ETA."""
    for gun, screen, tower, wall, rider, foot, shooter in (
            (GUN, PIKE, TOWER, WALL, LANCER, SWORD, BOW),
            (TREBUCHET, PIKEMAN, TOWERS[1], WALLS[1], KNIGHT, PIKEMAN, LONGBOW),
            (BASILISK, HALBERDIER, TOWERS[1], WALLS[1], KNIGHT, HALBERDIER, ARQUEBUS)):
        fort = (tower, tower, BARRACKS)
        for times in ((39, 42, 50, 57, 62), (58, 65, 65, 76, 89)):
            if large:
                for walled in (False, True):
                    for n, start in ((6, 1), (12, 2), (18, 4)):
                        guard = fort + (wall,)*(9 if walled else 0) + (foot, foot, shooter)*(n//3)
                        yield Battle("relief-wall" if walled else "relief-open", seed,
                                     (gun,)*4 + (screen,)*30, guard + (rider,)*6,
                                     response="hunt", gap=16, width=9,
                                     arrivals=(0,)*(n+start) + times[:6-start])
            else:
                for n, guns in ((6, 2), (14, 4), (30, 4)):
                    for total, start in ((4, 1), (6, 4)):
                        guard = fort + (foot, foot, shooter) + (rider,)*total
                        yield Battle("mixed" if times[0] == 39 else "mixed-late", seed,
                                     (gun,)*guns + (screen,)*n, guard,
                                     response="hunt", gap=16, width=9,
                                     arrivals=(0,)*(3+start) + times[:total-start])


def battery_range(seed):
    """Same approach and escort in all four arms, including the extra gun."""
    rng = random.Random(seed)
    for guns in (3, 4, 5):
        for walls in (False, True):
            guards = (LANCER,)*rng.randint(4, 9) + (SWORD,)*rng.randint(5, 10) + (BOW,)*rng.randint(5, 10)
            fort = (TOWER,)*rng.randint(2, 3) + (WALL,)*(9 if walls else 0)
            base = Battle("walled" if walls else "open", seed, army(guns, rng.choice((20, 24, 30, 36))),
                          fort + guards, gap=rng.randrange(14, 23, 2), width=rng.randint(8, 12),
                          facing=rng.choice((-1, 1)))
            extra = replace(base, attack=(GUN,) + base.attack)
            tiles = tuple(sorted({(x, y) for b in (base, extra) for _, _, x, y in b.slots()}))
            for arm in ("control", "ready", "late", "extra"):
                yield replace(extra if arm == "extra" else base, footprint=tiles, range_trial=arm)


def counterbattery(seed):
    """Pay for 0–2 range upgrades on each side of the same approach."""
    rng = random.Random(seed)
    for towers in (0, 2):
        for opposing in (2, 4):
            blades = rng.randint(10, 20)
            guards = (PIKE,)*blades + (BOW,)*(20-blades)
            case = Battle("fort" if towers else "field", seed, army(4, 20),
                          (TOWER,)*towers + (GUN,)*opposing + guards,
                          gap=rng.choice((16, 18, 20, 22)), width=rng.choice((8, 10, 12)),
                          facing=rng.choice((-1, 1)), response="defend" if towers else "classic")
            for defense in range(3):
                for attack in range(3):
                    yield replace(case, gun_levels=(attack, defense))


def cases(suite, seed, draws=12):
    if suite == "smoke":
        base = Battle("smoke", seed, army(2, 6), (TOWER,)+(HORSE,)*4)
        yield base
        yield replace(base, order="rush")
        yield base
    elif suite == "counterbattery":
        yield from counterbattery(seed)
    elif suite == "battery-range":
        yield from battery_range(seed)
    elif suite == "tower-range":
        for battle in battery_range(seed):
            yield replace(battle, tower_range=True)
    elif suite == "escort-value":
        for case in battery_range(seed):
            if case.range_trial != "control":
                continue
            more = replace(case, attack=case.attack + (PIKE,)*2, footprint=())
            tiles = tuple(sorted({(x, y) for b in (case, more) for _, _, x, y in b.slots()}))
            for arm in ("control", "attack", "pikes"):
                yield replace(more if arm == "pikes" else case, range_trial=arm, footprint=tiles, tower_range=True)
    elif suite == "reinforcements":
        # Keep the supply of defenders fixed across the paired orders.
        # A lone defender with no future arrivals tests the cost of waiting.
        for raiders in (army(2, 4), army(4, 12), army(4, 30)):
            for unit in (LANCER, SWORD):
                for label, times in (("alone", ()), ("ready", (0,)*8),
                                     ("pairs", (0, 40, 40, 54, 54, 68, 68, 82)),
                                     ("single", (0, 35, 42, 49, 56, 63, 70, 77)),
                                     ("late", (0, 65, 65, 65, 90, 90, 90, 90))):
                    guard = (TOWER, TOWER, BARRACKS) + (unit,)*max(1, len(times))
                    yield Battle(label, seed, raiders, guard, gap=16, width=8, response="hunt",
                                 arrivals=times if any(times) else ())
    elif suite in ("mixed-relief", "town-relief"):
        yield from relief_cases(seed, suite == "town-relief")
    elif suite == "stable":
        # Bronze spear cavalry take 43 seconds apiece. Keep the same roster
        # and ground while varying the number available before contact.
        for guns, escort in ((2, 6), (4, 14), (4, 30)):
            for foot in (3, 9, 18):
                guard = (TOWER, TOWER, BARRACKS) + (SWORD, SWORD, BOW)*(foot//3) + (LANCER,)*6
                series = []
                for now in (2, 4, 6):
                    times = (0,)*(foot+now) + tuple(43*i for i in range(1, 7-now))
                    series.append(Battle(f"stable-{now}", seed, army(guns, escort), guard, gap=16, width=9,
                                         response="hunt", arrivals=times if any(times) else ()))
                tiles = tuple(sorted({(x, y) for b in series for _, _, x, y in b.slots()}))
                for b in series:
                    yield replace(b, footprint=tiles)
    elif suite == "siege":
        for strong in (False, True):
            for b in lineup(seed, strong):
                yield b
                yield replace(b, order="rush")
    elif suite == "breach":
        # A visible target behind a finite wall. A gun can shoot over
        # the wall and the escort may go round either end.
        for b in lineup(seed, True):
            assault = replace(b, label="breach", defense=b.defense+(BARRACKS,))
            yield assault
            yield replace(assault, order="rush")
    elif suite == "escorts":
        yield from escorts(seed)
    elif suite == "columns":
        # Give the observer the same approaching troops with and without
        # a second line of guns. Score each fight against its own control.
        rng = random.Random(seed)
        for i in range(draws):
            n = rng.choice((3, 4, 6, 7))
            riders = (rng.choice((HORSE, LANCER)),)*n
            foot, bows = rng.choice(((21, 6), (32, 13)))
            guard = (TOWER,)*2 + riders + (rng.choice((PIKE, SWORD)),)*(foot-2*n) + (BOW,)*bows
            vanguard = rng.choice(((PIKE,)*28, (SWORD,)*28, (SWORD, PIKE)*14,
                                   (PIKE,)*14 + (BOW,)*12, (PIKE,)*14 + (HORSE,)*7))
            if cost(guard) not in (2030, 3180) or cost(vanguard) != 1680:
                raise ValueError("reprice the approaching columns")
            front = Battle("vanguard", seed, vanguard, guard, response="hunt",
                           gap=rng.randrange(12, 21, 2), width=rng.randint(6, 12), facing=rng.choice((-1, 1)))
            yield front
            yield replace(front, label="train", attack=(GUN,)*(4+i%3) + vanguard)
    elif suite in ("town-ages", "town-varied", "town-budget"):
        # Same approach and objective through Industrial. The starting
        # epoch also applies to the infantry-only control even when all
        # units were available in the previous age.
        for epoch, engine, foot, horse, shot, fort in (
                (3, GUN, PIKE, LANCER, BOW, 0),
                (4, GUN, PIKE, CATAPHRACT, COMPOSITE, 0),
                (5, TREBUCHET, PIKEMAN, KNIGHT, LONGBOW, 1),
                (6, BASILISK, PIKEMAN, ROYAL, ARQUEBUS, 1),
                (7, BASILISK, HALBERDIER, ROYAL, MUSKETEER, 2),
                (8, SERPENTINE, GRENADIER, IMPERIAL, GRENADIER, 2)):
            if suite in ("town-varied", "town-budget"):
                # Keep the defenders and approach fixed. Compare either
                # the same infantry or the same resource allowance.
                rng = random.Random((seed << 8) + epoch)
                budget = 35*prices()[foot] + 4*prices()[engine]
                for i in range(draws):
                    walls = rng.choice((7, 9, 11)) if i % 2 else 0
                    soldiers = (0, 12, 24, 30)[i//2 % 4]
                    relief = tuple(rng.choice((horse, foot, shot)) for _ in range(soldiers))
                    defense = (TOWERS[fort],)*rng.randint(1, 3) + (WALLS[fort],)*walls + (BARRACKS,) + relief
                    label = ("wall" if walls else "open") + f"-{soldiers}"
                    count = rng.randint(30, 40)
                    settings = dict(gap=rng.randrange(12, 23, 2), width=rng.randint(8, 12),
                                    facing=rng.choice((-1, 1)), response="hunt", start_epoch=epoch)
                    triple = []
                    for guns in (2, 4, 6):
                        n = (budget - guns*prices()[engine]) // prices()[foot] if suite == "town-budget" else count
                        triple.append(Battle(label, seed, (engine,)*guns + (foot,)*n, defense, **settings))
                    # A lake under the last gun must move the whole
                    # comparison to the next suitable site.
                    tiles = tuple(sorted({(x, y) for b in triple for _, _, x, y in b.slots()}))
                    for b in triple:
                        yield replace(b, footprint=tiles)
                continue
            for walls in (0, 9):
                for relief in ((), (horse,)*6 + (foot,)*6 + (shot,)*6):
                    defense = (TOWERS[fort],)*3 + (WALLS[fort],)*walls + (BARRACKS,) + relief
                    label = ("wall" if walls else "open") + ("-guard" if relief else "-static")
                    for guns in (0, 2, 4, 6):
                        yield Battle(label, seed, (engine,)*guns + (foot,)*35, defense,
                                     response="hunt", start_epoch=epoch)
    elif suite == "town":
        # The objective is a Barracks behind three towers. A town can
        # have towers without a standing garrison or a wall. Compare at
        # the same escort size and include a 2,400-resource comparison.
        for walls in (0, 9):
            for relief in ((), (LANCER,)*6 + (SWORD,)*6 + (BOW,)*6):
                defense = (TOWER,)*3 + (WALL,)*walls + (BARRACKS,) + relief
                label = ("wall" if walls else "open") + ("-guard" if relief else "-static")
                for foot in (20, 30, 35, 40):
                    for guns in ((4,) if foot == 20 else (0, 2, 4, 6)):
                        yield Battle(label, seed, army(guns, foot), defense, response="hunt")
    elif suite == "escort-size":
        # Vary the screen in front of the same battery. Common mixed
        # escorts cost a little more per head than a pure spear line.
        for towers, riders, foot, bows in ((1, 3, 3, 3), (2, 4, 5, 4)):
            guard = (TOWER,)*towers + (LANCER,)*riders + (SWORD,)*foot + (BOW,)*bows
            for n in (6, 9, 12, 15, 18):
                mixed = (PIKE, SWORD)*(n//3) + (BOW,)*(n//3)
                for label, screen in (("pike", (PIKE,)*n), ("mixed", mixed)):
                    for guns in (2, 4, 6):
                        yield Battle(label, seed, (GUN,)*guns + screen, guard, response="hunt")
    elif suite == "muster":
        # The 87 land departures averaged 14.2 troops. Change engine
        # count at constant headcount, escort size or resource cost.
        for towers, riders, foot, bows in ((1, 3, 3, 3), (2, 4, 5, 4)):
            guard = (TOWER,)*towers + (LANCER,)*riders + (SWORD,)*foot + (BOW,)*bows
            for guns in (0, 1, 2, 4, 6):
                for label, count in (("members", 16-guns), ("escort", 13),
                                     ("small", 25-5*guns), ("large", 35-5*guns)):
                    if count <= 0:
                        continue
                    force = army(guns, count)
                    price = {"small": 1500, "large": 2100}.get(label)
                    if price and cost(force) != price:
                        raise ValueError("reprice the muster budget")
                    yield Battle(label, seed, force, guard, response="hunt")
    elif suite == "patrol":
        # A real warning can be a small raid, a single gun or the head
        # of a battery. Vary the rear rank behind the same visible front.
        rng = random.Random(seed)
        for i in range(draws):
            riders = (CATAPHRACT,)*6
            n = rng.choice((10, 14, 18))
            guard = (TOWER,)*rng.randint(1, 2) + riders + (BARBARIAN,)*(n//2) + (COMPOSITE,)*(n//2)
            count = (6, 12, 20, 28)[i % 4]
            front = rng.choice(((PILUM,), (BARBARIAN, CATAPHRACT), (PILUM, COMPOSITE), (PIKE, SWORD)))
            base = Battle("raid", seed, front*(count//len(front)), guard, response="hunt",
                          gap=rng.randrange(12, 21, 2), width=rng.randint(6, 12), facing=rng.choice((-1, 1)))
            yield base
            yield replace(base, label="single", attack=(GUN,) + base.attack)
            yield replace(base, label="battery", attack=(GUN,)*5 + base.attack)
    elif suite == "feint":
        # What does a premature sortie cost? The first line resembles
        # an escort, but there is no gun to find behind it. Test a
        # staffed outpost both with and without support from towers.
        for towers in (0, 2):
            for riders in (HORSE, LANCER):
                defense = (TOWER,)*towers+(riders,)*7+(PIKE,)*7+(BOW,)*6
                for team in ((PIKE,)*28, (HORSE,)*14, (SWORD,)*14+(BOW,)*12, (PIKE,)*14+(HORSE,)*7):
                    if cost(team) != 1680 or cost(defense[towers:]) != cost(team):
                        raise ValueError("reprice the siege-free control")
                    yield Battle("feint", seed, team, defense, response="hunt")
    elif suite == "few":
        for count in (1, 2, 3, 4, 6):
            for riders in (HORSE, LANCER):
                for base, bows in ((21,6), (32,13)):
                    defenders = (TOWER,)*2+(riders,)*count+(SWORD,)*(base-2*count)+(BOW,)*bows
                    if cost(defenders) not in (2030,3180):
                        raise ValueError("reprice the smaller detachments")
                    for response in ("hunt","focus","wing","split","both"):
                        yield Battle("few-riders", seed, army(5,28), defenders, response=response)
    elif suite == "relief":
        # Hold the attack fixed. In the light defense, the mobile force
        # costs as much as the escort. In the full defense, the whole
        # defense including two towers costs as much as the whole attack.
        for riders in (HORSE, LANCER):
            for fighter in (PIKE, SWORD):
                for n, bows, price in ((7, 6, 2030), (18, 13, 3180)):
                    defenders = (TOWER,)*2+(riders,)*7+(fighter,)*n+(BOW,)*bows
                    if cost(defenders) != price or cost(army(5,28)) != 3180:
                        raise ValueError("reprice the relief cases")
                    for response in ("hunt", "focus", "wing", "split", "both"):
                        yield Battle("relief", seed, army(5,28), defenders, response=response)
    elif suite == "flank":
        for riders in (HORSE, LANCER):
            for guard in ((PIKE,)*28, (PIKE, SWORD)*14, (PIKE,)*14+(BOW,)*12):
                for response in ("hunt", *WINGS):
                    yield Battle("flank", seed, (GUN,)*5+guard, (TOWER,)*2+(riders,)*14, response=response)
    elif suite == "battery":
        # The first two reproduce the troop counts released from attack 44
        # in 1844. Hold each of their budgets for the alternative mixes.
        guard = (TOWER,)*2 + (WALL,)*9 + (BARRACKS,) + (CATAPHRACT,)*4 + (COMPOSITE,)*6
        for force in ((GUN,)*12, (GUN,)*2 + (RAM,)*7 + (PILUM,)*4 + (CATAPHRACT,)*2,
                      (GUN,)*5 + (PILUM,)*15 + (BARBARIAN,)*15,
                      (GUN,)*4 + (PILUM,)*8 + (CATAPHRACT,)*4,
                      (GUN,)*3 + (PILUM,)*14 + (CATAPHRACT,)*3):
            yield Battle("battery", seed, force, guard)
    elif suite == "field":
        # 840 is divisible by all six field unit prices.
        for target in FIELD:
            for source in responses(target):
                a, b = 840 // prices()[source], 840 // prices()[target]
                if cost([source]*a) != cost([target]*b):
                    raise ValueError("different budgets for field troops")
                yield Battle("field", seed, (source,)*a, (target,)*b, response="classic")
    elif suite == "mixed":
        # Can a ranged unit keep its advantage in the second rank?
        # Hold the friendly screen and both budgets fixed. Pure lines
        # provide controls at the same scale as these larger formations.
        front = (PIKE,)*14
        threats = (front, (SWORD,)*14, (HORSE,)*7, (BOW,)*12)
        options = (front*2, (BOW,)*24, (JAVELIN,)*24, front+(BOW,)*12, front+(JAVELIN,)*12)
        for flank in threats:
            for team in options:
                if cost(team) != 1680 or cost(front+flank) != 1680:
                    raise ValueError("reprice the mixed formations")
                for facing in (-1, 1):
                    yield Battle("mixed", seed, team, front+flank, facing=facing, response="classic")
    elif suite == "frontage":
        # Within each matchup, keep price, numbers, orders, separation
        # and map fixed while changing the depth and direction of both lines.
        for b in cases("field", seed):
            for width in (4, 8, 12):
                for facing in (-1, 1):
                    yield replace(b, label="frontage", width=width, facing=facing)
    elif suite == "fuzz":
        rng = random.Random(seed)
        for i in range(draws):
            foe = rng.choice(FIELD)
            options = responses(foe)
            own = [rng.choice(options[:2]), rng.choice(options)]
            guns = rng.randrange(1, 8)
            count = rng.randint(3, 24)
            attack = (GUN,)*guns+tuple(rng.choices(own, k=count))
            defense = (TOWER,)*rng.randrange(4)+(foe,)*rng.randint(2, 12)
            b = Battle(f"fuzz-{i}", seed, attack, defense, gap=rng.randrange(12, 21, 2),
                       facing=rng.choice([-1, 1]), width=rng.randint(6, 11))
            yield b
            yield replace(b, order="rush")
    else:
        raise ValueError(f"unknown suite {suite}")
