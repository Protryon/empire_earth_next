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

GUN = "gun_siege04_catapult"
RAM = "siege04_ram"
TOWER = "b_guard_tower_bronze"
WALL = "b_wall_bronze"
PIKE = "inf04_phalanx"
SWORD = "inf04_short_sword"
BOW = "arch03_simple_bowman"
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
BUILDINGS = (TOWER, WALL, BARRACKS)
TROOPS = (*FIELD, *DARK, GUN, RAM)
WEAPONS = (*TROOPS, *BUILDINGS)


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

    def __post_init__(self):
        if not isinstance(self.label, str) or not self.label or any(
                type(n) is not int for n in (self.seed, self.seat, self.facing, self.gap, self.width)):
            raise ValueError("expected a name and integer formation parameters")
        if (self.seat not in (1, 2) or self.facing not in (-1, 1) or self.gap not in range(12, 23, 2)
                or not 4 <= self.width <= 12 or not 1 <= self.seed < 2**31):
            raise ValueError("unsupported map, separation or frontage")
        if not self.attack or not self.defense or max(len(self.attack), len(self.defense)) > 48:
            raise ValueError("expected 1 to 48 units on each side")
        if set(self.attack) - set(TROOPS) or set(self.defense) - set(WEAPONS):
            raise ValueError("unsupported land roster")
        if self.defense.count(BARRACKS) > 1 or not set(self.defense)-{WALL, BARRACKS}:
            raise ValueError("expected an armed defense and at most one rear objective")
        if self.order not in ("classic", "rush", "pilot") or self.response not in ("classic", "defend", "hunt", "trial", *WINGS):
            raise ValueError("unsupported orders")
        if self.order == "pilot" and self.response == "trial":
            raise ValueError("change only one controller per test")
        if self.defense.count(TOWER) > 3 or self.defense.count(WALL) > 11:
            raise ValueError("fort too large")
        if len({(x, y) for _, _, x, y in self.slots()}) != len(self.attack)+len(self.defense):
            raise ValueError("overlapping deployment")

    def slots(self):
        """Return local coordinates relative to the centre. Towers stand on the enemy side of walls."""
        for seat, troops, sign in ((self.seat, self.attack, self.facing), (3-self.seat, self.defense, -self.facing)):
            line = -self.gap//2
            towers, walls = troops.count(TOWER), troops.count(WALL)
            for i in range(towers):
                yield seat, TOWER, sign*line, sign*(4*i-2*(towers-1))
            for _, _, y in ranks([WALL]*walls, 11):
                yield seat, WALL, sign*(line-2), sign*y
            if BARRACKS in troops:
                yield seat, BARRACKS, sign*(line-7), 0
            # In a fort the guard starts just behind its tower, in front of the wall.
            if towers or walls:
                line -= 1
            front = [u for u in troops if u != GUN and u not in BUILDINGS]
            for name, row, y in ranks(front, self.width):
                x = line - row - (row > 0 and walls > 0)
                yield seat, name, sign*x, sign*y
            depth = max(3, (len(front)+self.width-1)//self.width + 1)
            for name, row, y in ranks([GUN]*troops.count(GUN), self.width):
                yield seat, name, sign*(line-depth-row), sign*y

    @property
    def epoch(self):
        return 4 if set(self.attack+self.defense).intersection(DARK) else 3

    def encounter(self):
        """Labels and unused extra frontage do not give an identical fight another vote."""
        return self.seed, self.epoch, self.seat, self.gap, self.facing, tuple(self.slots()), self.order, self.response

    def settings(self):
        orders = [self.order, self.response]
        spec = dict(attacker=self.seat, gap=self.gap, facing=self.facing, types=sorted(set(self.attack+self.defense)),
                    units=list(self.slots()), orders=orders if self.seat == 1 else orders[::-1],
                    behind=7 if BARRACKS in self.defense else 0)
        spec["token"] = hashlib.sha256(json.dumps(asdict(self), sort_keys=True).encode()).hexdigest()[:16]
        return spec

    @classmethod
    def read(cls, row):
        if not isinstance(row, dict) or not all(isinstance(row.get(side), (tuple, list)) for side in ("attack","defense")):
            raise ValueError("expected a roster for each of two players")
        return cls(**{**row, "attack": tuple(row["attack"]), "defense": tuple(row["defense"])})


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


def cases(suite, seed, draws=12):
    if suite == "smoke":
        base = Battle("smoke", seed, army(2, 6), (TOWER,)+(HORSE,)*4)
        yield base
        yield replace(base, order="rush")
        yield base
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
