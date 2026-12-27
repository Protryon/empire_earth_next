"""Compare local worker defenses in the battle runner's cleared Plains arena."""
import argparse
from dataclasses import asdict, dataclass
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run
import scenarios as spec
from score import checked_report, csv_file, fields, fingerprint, require

RAIDERS = ((3, spec.SWORD), (3, spec.HORSE), (4, spec.PIKE), (2, spec.LANCER))
SPAWN = 18_000
WINDOW = 30_000
PLACEMENTS = ((-3, 0), (-3, 2), (-1, 4), (3, 3), (-3, 5), (3, 5), (7, 5))
SIDE_SITES = ((-3, 0), (-3, 2), (-1, 4), (3, 3), (-3, 4), (3, 4), (-3, 5))
MASS_SITES = ((-3, 0), (-3, 2), (3, 3))


@dataclass(frozen=True)
class Case:
    seed: int
    seat: int
    facing: int
    count: int
    raider: str
    delay: int
    help: int
    mode: int
    policy: str
    epoch: int = 3
    tower: int = 0
    tower_y: int | None = None
    approach: int = 0
    initial: int = 0
    formations: bool = False

    def __post_init__(self):
        require(all(type(x) is int for x in (self.seed, self.seat, self.facing, self.count, self.delay,
                                             self.help, self.mode, self.epoch)), "expected integer parameters")
        require(0 < self.seed < 2**31 and self.seat in (1, 2) and self.facing in (1, -1) and self.epoch == 3,
                "invalid deployment")
        require(self.raider in spec.FIELD and (1 <= self.count <= 6 or self.count in (10, 20))
                and 0 <= self.help <= (16 if self.initial else 8)
                and 0 <= self.delay <= 30_000 and (self.help or not self.delay),
                "invalid forces")
        require(0 <= self.mode < 8 and re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", self.policy), "invalid policy")
        require(type(self.tower) is int, "invalid tower offset")
        require(type(self.approach) is int and self.approach in (-1, 0, 1), "invalid approach")
        require(type(self.initial) is int and type(self.formations) is bool and
                (self.initial or not self.formations), "invalid reinforcement order")
        if self.initial:
            require(1 <= self.initial <= 3 and self.count == 20
                    and self.initial < self.help and self.delay >= 8000
                    and (self.tower, self.tower_y) in ((3, 3), (3, 5), (7, 5)) and not self.approach, "invalid reserve")
        elif self.count > 6:
            require(not self.approach and (self.tower, self.tower_y) in MASS_SITES, "invalid large raid")
        if self.tower_y is None:
            require(not self.approach and self.tower in (0, -3, 3, 7), "invalid tower position")
        else:
            sites = SIDE_SITES if self.approach else PLACEMENTS
            require(type(self.tower_y) is int and (self.tower, self.tower_y) in sites,
                    "invalid tower position")

    def record(self):
        data = asdict(self)
        if not self.initial:
            del data["initial"]
            del data["formations"]
        if not self.approach:
            del data["approach"]
        if self.tower_y is None:
            del data["tower_y"]
        if not self.tower:
            del data["tower"]
        return data

    def settings(self):
        return dict(owner=self.seat, x=58, y=58, facing=self.facing, count=self.count, raider=self.raider,
                    delay=self.delay, initial=self.initial, formations=int(self.formations),
                    policy=f"mode{self.mode}", guard=spec.PIKE, help=self.help,
                    tower=self.tower, tower_y=5 if self.tower_y is None else self.tower_y,
                    approach=self.approach, token=fingerprint(self.record())[:16])

    def encounter(self):
        return (self.seed, self.seat, self.facing, self.count, self.raider, self.delay, self.help,
                self.tower, self.tower_y, self.approach, self.initial, self.formations)


def cases(seeds, labels, towers=False, placement=False, sides=False, mass=False):
    require(len(labels) == len(set(labels)) and 2 <= len(labels) <= 8, "expected distinct policies")
    require(seeds and len(seeds) == len(set(seeds)), "expected distinct seeds")
    require(sum((towers, placement, sides, mass)) <= 1, "choose one deployment")
    raids = [(n, name) for _, name in RAIDERS for n in (6, 10, 20)] if mass else RAIDERS
    sites = ((0, None),)
    if mass:
        sites = MASS_SITES
    elif sides:
        sites = SIDE_SITES
    elif placement:
        sites = PLACEMENTS
    elif towers:
        sites = ((-3, None), (3, None), (7, None))
    for seed in seeds:
        for seat in (1, 2):
            for facing in (-1, 1):
                for count, raider in raids:
                    if mass or placement or towers or sides:
                        forces = ((0, 0), (21000, 6 if mass else count+2))
                    else:
                        forces = ((0, 0), (4000, 1), (3000, count+2), (10000, count+2), (21000, count+2))
                    for offset, side in sites:
                        for approach in ((-1, 1) if sides else (0,)):
                            for delay, guards in forces:
                                for mode, label in enumerate(labels):
                                    yield Case(seed, seat, facing, count, raider, delay, guards, mode, label,
                                               tower=offset, tower_y=side, approach=approach)


def waves(seeds, labels):
    """Start with a small guard. At the scheduled time the rest of the platoon joins it."""
    require(len(labels) == len(set(labels)) and 2 <= len(labels) <= 8, "expected distinct policies")
    require(seeds and len(seeds) == len(set(seeds)), "expected distinct seeds")
    for index, seed in enumerate(seeds):
        seat = 1 + index % 2
        facing = 1 if index % 4 in (0, 3) else -1
        for grouped in (False, True):
            for x, y in ((3, 3), (7, 5)):
                for raider in (spec.SWORD, spec.HORSE, spec.PIKE):
                    for initial in (1, 3):
                        for delay in (12_000, 24_000):
                            for mode, policy in enumerate(labels):
                                yield Case(seed, seat, facing, 20, raider, delay, 12, mode, policy,
                                           tower=x, tower_y=y, initial=initial, formations=grouped)


def run_games(args):
    labels = [label for label, _ in args.policy]
    if args.waves:
        games = waves(args.seeds, labels)
    else:
        games = cases(args.seeds, labels, args.towers, args.placement, args.sides, args.mass)
    run.policy_games(args, list(games), HERE / "miners.lua", Path(__file__))
    score_games(args.out)


@dataclass(frozen=True)
class Sample:
    time: int
    alive: int
    hp: int
    jobs: int
    amount: int
    far: int
    near: int
    guards: int
    pit: frozenset


def targets(data):
    if not data:
        return {}
    require(re.fullmatch(r"\d+:\d+(,\d+:\d+)*", data), "malformed attacker sample")
    pairs = [tuple(map(int, pair.split(":"))) for pair in data.split(",") if pair]
    result = dict(pairs)
    require(len(pairs) == len(result), "repeated attacker")
    return result


def read_trace(lines, case, engine, end):
    roles, scripts, starts, checked = {}, {}, {}, set()
    miners, raiders, guards = set(), set(), set()
    initial, assemblies = set(), []
    screens = []
    impacts, steps, samples, focus, checks, roster = [], [], [], [], [], []
    dead, site, amount, resume = {}, None, None, 0
    attacked = set()
    tower = None
    pathpoints, structures = {}, set()
    last_order = None
    for raw in lines:
        line = raw.removeprefix("debugstring ").partition(" |")[0].rstrip()
        require("next.error" not in line and "budget exceeded" not in line, "script error")
        if not line.startswith("EE-AI ") or line.startswith("EE-AI engine "):
            continue
        _, stamp, player, group, code, *words = line.split()
        t, seat = int(stamp), int(player[1:])
        own = seat == case.seat
        data = fields(line)
        if group == "sim" and code == "hash":
            require(seat == 0 and (not checks or 9000 <= t - checks[-1] <= 11000), "missing state check")
            if not checks:
                require(t < 1000 and data["units"].startswith("2/"), "expected two capitals")
            checks.append(t)
        elif code == "next.script":
            require(seat not in scripts, "duplicate script")
            scripts[seat] = data["name"]
        elif group == "cp" and code == "start":
            require(seat not in starts and data["cheats"] == "none" and data["cheating"] == "0"
                    and data["cost100"] == "100" and data["difficulty"] == "1"
                    and data["personality"] == "balanced", "wrong setup")
            starts[seat] = data["engine"]
        elif code == "next.cmd":
            last_order = (t, seat, words[0], data)
        elif code == "next.print" and words:
            tag = words[1] if words[0] == "classic_lua" and len(words) > 1 else words[0]
            if tag == "mine.case":
                settings = case.settings()
                require(seat not in checked and data["token"] == settings["token"]
                        and data["policy"] == settings["policy"], "wrong policy")
                checked.add(seat)
            elif tag == "mine.start":
                require(own and not site and int(data["mine"]) > 0 and (data["x"], data["y"]) == ("58", "58"),
                        "invalid mine")
                site, amount = int(data["mine"]), int(data["amount"])
                roles[int(data["store"])] = seat
            elif tag == "mine.tower":
                ident, x, y = (int(data[k]) for k in ("id", "x", "y"))
                require(own and t < 2000 and case.tower and not tower and ident > 0 and ident not in roles
                        and (x, y) == (58+case.tower*case.facing, 58+case.settings()["tower_y"]*case.facing)
                        and int(data["range"]) > 0 and int(data["attack"]) > 0, "invalid tower")
                tower = ident
                roles[tower] = seat
                roster.append((t, seat, tower, x, y, int(data["range"]), int(data["attack"])))
            elif tag in ("mine.miner", "mine.soldier"):
                i, x, y, hp = (int(data[k]) for k in ("id", "x", "y", "hp"))
                require(i not in roles and hp > 0, "duplicate or dead unit")
                roles[i] = seat
                if tag == "mine.miner":
                    require(own and t < 2000 and abs(x-58) <= 1 and abs(y-58) == 2, "wrong crew")
                    miners.add(i)
                else:
                    at = SPAWN + (case.delay if own else 0)
                    if case.initial and own:
                        depth = (x-58)*case.facing
                        if t < at:
                            initial.add(i)
                            at = SPAWN
                            placed = 6 <= depth <= 8 and abs(y-58) <= 2
                        else:
                            placed = 10 <= depth <= 14 and abs(y-58) <= 3
                    elif case.count > 6 and not own:
                        depth = (58-x)*case.facing
                        placed = 4 <= depth <= 5+case.count//5 and abs(y-58) <= 3
                    elif case.approach and not own:
                        placed = abs(y-58-6*case.approach*case.facing) <= 1 and abs(x-58) <= 3
                    else:
                        placed = abs(x-58-(7 if own else -5)*case.facing) <= 1 and abs(y-58) <= 5
                    require(at <= t < at+2100 and data["type"] == (spec.PIKE if own else case.raider)
                            and placed, "unexpected deployment")
                    (guards if own else raiders).add(i)
                if i not in guards or i in initial:
                    roster.append((t, seat, i, x, y, hp))
            elif tag == "mine.sample":
                nums = [int(data[k]) for k in ("alive", "hp", "jobs", "amount", "far", "near", "guards")]
                pit = [int(v) for v in data["pit"].split(",") if v]
                s = Sample(t, *nums, frozenset(pit))
                require(own and site and len(pit) == len(s.pit) and s.pit <= miners and
                        0 <= len(pit) <= s.jobs <= s.alive <= 6 and s.hp >= 0 and
                        0 <= s.near <= s.guards <= case.help and s.far >= 0, "invalid crew sample")
                require(0 <= s.amount <= (samples[-1].amount if samples else amount)
                        and (not samples or 900 <= t-samples[-1].time <= 1200
                             and s.alive <= samples[-1].alive), "missing sample or ore increased")
                samples.append(s)
            elif tag == "mine.focus":
                current = targets(data["targets"])
                require(not own and current.keys() <= raiders and (not focus or 400 <= t-focus[-1][0] <= 800),
                        "missing attacker sample")
                focus.append((t, current))
            elif case.initial and tag == "militia.assemble":
                require(own and 0 < int(data["n"]) <= 3 and int(data["raiders"]) >= 14
                        and int(data["tower"]) in (tower, 0), "unknown assembly")
                assemblies.append((t, int(data["first"]), int(data["n"]), int(data["tower"])))
            elif case.initial and tag == "militia.screen":
                require(own and last_order and last_order[:3] == (t, seat, "attack")
                        and last_order[3]["result"] == "ok" and last_order[3]["n"] == data["sent"],
                        "missing screen order")
                cmd = last_order[3]
                screens.append((t, int(cmd["first"]), int(cmd["n"]), int(cmd["a"])))
                last_order = None
            elif tag == "mine.hit":
                require(own and int(data["worker"]) in miners, "hit on an unknown miner")
                attacked.add(int(data["worker"]))
            elif tag == "militia.step":
                i = int(data["worker"])
                x, y = map(int, data["from"].split(","))
                a, b = map(int, data["to"].split(","))
                require(own and i in attacked and site == int(data["mine"]) and data["site"] == "58,58"
                        and (x-58)**2+(y-58)**2 <= 9
                        and 0 < (x-a)**2+(y-b)**2 <= 4 and (a-58)**2+(b-58)**2 <= 9,
                        "out-of-bounds step or wrong crew")
                require(last_order and last_order[:3] == (t, seat, "move") and
                        all(last_order[3][k] == str(v) for k, v in dict(result="ok", first=i, n=1, a=a, b=b).items()),
                        "missing step receipt")
                last_order = None
                # A micro step can already see the reinforcement before
                # its seat logs the roster on the next regular step.
                guard = int(data["guard"])
                require((data.get("cover") == "tower") == (guard == tower), "incorrect tower support")
                steps.append((t, i, guard))
            elif tag == "militia.resume":
                i = int(data["worker"])
                require(own and i in attacked and int(data["mine"]) == site and last_order
                        and last_order[:3] == (t, seat, "gather") and
                        all(last_order[3][k] == str(v) for k, v in dict(result="ok", first=i, n=1, a=site).items()),
                        "missing same-mine return")
                last_order = None
                resume += 1
        elif group == "combat" and code in ("hit", "own_hit"):
            source, victim, hp = (int(data[k]) for k in ("source", "victim", "hp"))
            impacts.append((t, seat, source, int(data["owner"]), victim, hp))
        elif code in ("unit.death", "next.death", "building.lost"):
            victim = int(data["id"])
            if code == "unit.death" and data["unit"] == "pathpoint":
                # A destroyed building also loses its noncombat rally point.
                require(victim not in pathpoints, "duplicate rally point")
                pathpoints[victim] = (t, seat, int(data["x"]), int(data["y"]))
                continue
            require(roles.get(victim) == seat and victim not in dead, "unrecognized loss")
            if code == "building.lost":
                require(own and victim not in miners | guards, "lost unit is not a building")
                structures.add((t, seat, int(data["x"]), int(data["y"])))
            dead[victim] = t
    require(scripts == starts == {1: engine, 2: engine} and checked == {1, 2}, "wrong scripts")
    require(len(initial) == case.initial, "wrong initial guard count")
    require(len(miners) == 6 and len(raiders) == case.count and len(guards) == case.help, "missing troops")
    require(not pathpoints.keys() & roles.keys() and len(set(pathpoints.values())) == len(pathpoints)
            and set(pathpoints.values()) <= structures, "unmatched rally point")
    require(bool(tower) == bool(case.tower), "missing or unexpected tower")
    require(len(roles) == 7 + case.count + case.help + bool(tower), "duplicate deployment")
    # An automatic tower shot can land between the spawn and the
    # attacker's first regular update. Check every hit against the
    # completed roster and the scheduled arrival of both units.
    hits = []
    late = guards - initial
    for t, seat, source, owner, victim, hp in impacts:
        arrived = SPAWN + (case.delay if source in late or victim in late else 0)
        require(t >= arrived and roles.get(source) == seat and roles.get(victim) == owner
                and seat != owner and hp > 0, "outside interference")
        hits.append((t, source, victim, hp))
    require(checks and 0 <= end-checks[-1] < 11000 and samples and focus and
            samples[0].time < 2000 and samples[0].alive == 6 and focus[0][0] < SPAWN + 2100 and
            0 <= end-samples[-1].time <= 1300 and 0 <= end-focus[-1][0] <= 900, "incomplete trace")
    for s in samples:
        require(s.alive == sum(dead.get(i, end+1) >= s.time for i in miners) or
                s.alive == sum(dead.get(i, end+1) > s.time for i in miners), "wrong survivor count")
    for t, active in focus:
        require(all(i in active for i in raiders if dead.get(i, end+1) > t)
                and all(dead.get(i, end+1) >= t for i in active), "missing or dead attacker")
    row, chase = measure(case, samples, focus, miners, raiders, guards, hits, dead, steps, resume, roster, amount, end,
                         tower=tower, initial=initial)
    if case.initial:
        for t, first, count, objective in assemblies + screens:
            available = {i for i in guards if t >= SPAWN + (case.delay if i in late else 0)
                         and dead.get(i, end) >= t}
            require(first in available and 0 < count <= len(available), "unavailable defender")
            require(dead.get(objective, end) >= t, "dead objective")
        require(all(target in raiders for _, _, _, target in screens), "wrong screen target")
        prices = spec.prices()
        own = (case.help - row["guards_left"]) * prices[spec.PIKE]
        enemy = (case.count - row["raiders_left"]) * prices[case.raider]
        row.update(military_exchange=enemy - own, assemblies=len(assemblies), screens=len(screens),
                   initial_left=len(initial - dead.keys()),
                   guard_damage=sum(hp for _, a, i, hp in hits if a in guards and i in raiders),
                   first_damage=sum(hp for _, a, i, hp in hits if a in initial and i in raiders),
                   relief_damage=sum(hp for _, a, i, hp in hits if a in late and i in raiders),
                   initial_at_relief=sum(dead.get(i, end+1) > SPAWN+case.delay for i in initial),
                   miners_at_relief=sum(dead.get(i, end+1) > SPAWN+case.delay for i in miners))
    return row, chase


def commitment(focus, dead, attacker, victim, start, end):
    """Time spent attacking this worker after contact, clipped to either death."""
    until = min(end, dead.get(attacker, end), dead.get(victim, end))
    locked = 0
    for (lo, active), (hi, _) in zip(focus, focus[1:]):
        if active.get(attacker) == victim:
            locked += max(0, min(until, hi) - max(start, lo))
    return locked


def first_minute(samples, focus, miners, raiders, dead, hits):
    """Use one clock from the spawn even when no attacker can reach a worker."""
    stop = SPAWN+60_000
    require(samples[0].time <= SPAWN and samples[-1].time >= stop and focus[-1][0] >= stop,
            "incomplete minute after raid")
    working = sum(max(0, min(stop, t.time, dead.get(i, stop))-max(SPAWN, s.time))
                  for s, t in zip(samples, samples[1:]) for i in s.pit)
    busy = sum(commitment(focus, dead, a, i, SPAWN, stop) for a in raiders for i in miners)
    alive = sum(max(0, min(stop, dead.get(i, stop))-SPAWN) for i in miners)
    damage = sum(hp for t, a, i, hp in hits if SPAWN <= t < stop and a in raiders and i in miners)

    def at(time):
        return next(s.amount for s in reversed(samples) if s.time <= time)

    return dict(crew_alive_ms=alive, crew_work_ms=working, crew_focus_ms=busy, crew_damage=damage,
                crew_gold=at(SPAWN)-at(stop), crew_lost=sum(dead.get(i, stop) < stop for i in miners),
                killed=sum(dead.get(i, stop) < stop for i in raiders))


def measure(case, samples, focus, miners, raiders, guards, hits, dead, steps, resume, roster, amount, end, *,
            tower=None, initial=frozenset()):
    """Always count defended starts, including a tower that stops the entire raid."""
    s = samples[-1]
    require(all((g == tower or (g in guards and t >= SPAWN + (0 if g in initial else case.delay)))
                and dead.get(g, end) >= t for t, _, g in steps), "unavailable guard")
    blows = [(t, a, i, hp) for t, a, i, hp in hits if a in raiders and i in miners]
    store_damage = sum(hp for _, a, i, hp in hits if a in raiders and i not in (guards | miners | {tower}))
    if blows:
        row, pursuit = contact(samples, focus, miners, raiders, guards, hits, dead, blows, roster,
                               amount, end, store_damage)
    else:
        # Count an interception only with a verified fight and every raider killed.
        require(tower and not steps and not resume and raiders <= dead.keys() and s.alive == 6
                and any(a == tower and i in raiders for _, a, i, _ in hits), "missing contact")
        row = dict(opening=fingerprint((roster, amount, None))[:16])
        for name in ("first_ms worker first_dead first_life_ms focus_ms dead_ms opener_ms other_losses "
                     "other_damage other_work_ms gold store_damage guard_near_ms guard_hit_ms until_help_ms "
                     "focus_before_help_ms other_work_before_help_ms gold_before_help").split():
            row[name] = None
        row["store_damage"] = store_damage
        pursuit = []
    row.update(steps=len(steps), dodgers=len({i for _, i, _ in steps}), resumes=resume,
               alive=6-sum(dead.get(i, end+1) <= end for i in miners), hp=s.hp, jobs=s.jobs, extracted=amount-s.amount,
               guards_left=case.help-sum(dead.get(i, end+1) <= end for i in guards),
               raiders_left=case.count-sum(dead.get(i, end+1) <= end for i in raiders))
    if tower:
        shots = [(t, hp) for t, a, i, hp in hits if a == tower and i in raiders]
        start = row["first_ms"]
        row.update(tower_steps=sum(g == tower for _, _, g in steps),
                   tower_damage=sum(hp for _, hp in shots),
                   tower_damage_30s=sum(hp for t, hp in shots if start <= t < start+WINDOW) if blows else None,
                   tower_received=sum(hp for _, a, i, hp in hits if a in raiders and i == tower),
                   tower_lost=int(dead.get(tower, end+1) <= end),
                   tower_first_ms=shots[0][0] if shots else None,
                   tower_before=sum(hp for t, hp in shots if start is None or t < start))
        row.update(first_minute(samples, focus, miners, raiders, dead, hits))
    return row, pursuit


def contact(samples, focus, miners, raiders, guards, hits, dead, blows, roster, amount, end, store_damage):
    require(blows[0][0] + WINDOW < samples[-1].time, "no complete contact window")
    start, leader, first, _ = blows[0]
    stop = start + WINDOW
    guard_hit = next((t for t, a, i, _ in hits if a in guards and i in raiders), None)
    near = next((s.time for s in samples if s.near), None)
    relief = min(stop, max(start, guard_hit)) if guard_hit else stop

    def latest(time):
        return next(s for s in reversed(samples) if s.time <= time)

    def coworkers(until):
        return sum(len(s.pit - {first}) * max(0, min(t.time, until) - max(start, s.time))
                   for s, t in zip(samples, samples[1:]))

    def loss(i, until):
        return int(i in dead and dead[i] <= until)

    def focus_on(victim, until):
        return sum(commitment(focus, dead, i, victim, start, until) for i in raiders)

    pursuit = []
    for a in sorted(raiders):
        same = [t for t, attacker, target, _ in blows if attacker == a and target == first and t < stop]
        switch = next((t for t, attacker, target, _ in hits if start <= t < stop and attacker == a and target != first), None)
        next_miner = next((t for t, attacker, target, _ in blows if start <= t < stop and attacker == a and target != first), None)
        pursuit.append(dict(attacker=a, opened=int(a == leader), target=first,
                            focus_ms=commitment(focus, dead, a, first, start, stop), hits=len(same),
                            dead_ms=stop-max(start, min(stop, dead.get(a, end))),
                            next_victim_ms=switch-start if switch is not None else None,
                            next_miner_ms=next_miner-start if next_miner is not None else None,
                            died=loss(a, stop)))
    before = latest(start)
    opening = (roster, amount, blows[0], before.alive, before.jobs, before.amount)
    row = dict(opening=fingerprint(opening)[:16], first_ms=start, worker=first,
               first_dead=loss(first, end), first_life_ms=min(stop, dead.get(first, end))-start,
               focus_ms=sum(v["focus_ms"] for v in pursuit),
               dead_ms=sum(v["dead_ms"] for v in pursuit),
               opener_ms=commitment(focus, dead, leader, first, start, stop),
               other_losses=sum(loss(i, stop) for i in miners-{first}),
               other_damage=sum(hp for t, a, i, hp in blows if start <= t < stop and i != first),
               other_work_ms=coworkers(stop), gold=before.amount-latest(stop).amount, store_damage=store_damage,
               guard_near_ms=near-start if near else None, guard_hit_ms=guard_hit-start if guard_hit else None,
               until_help_ms=relief-start, focus_before_help_ms=focus_on(first, relief),
               other_work_before_help_ms=coworkers(relief), gold_before_help=before.amount-latest(relief).amount)
    return row, pursuit


def score_games(root):
    setup = json.loads((root / "setup.json").read_text())
    require(len(set(setup["policies"])) == len(setup["policies"]) >= 2, "expected distinct policies")
    for mode, _ in enumerate(setup["policies"]):
        file = f"mode{mode}.lua"
        require(run.duel.copper.digest(root / file) == setup["inputs"][file], "policy file changed")
    rows, attackers, openings, modes = [], [], {}, {}
    for index, record in enumerate(json.loads((root / "cases.json").read_text())):
        case = Case(**record)
        path = root / f"{index:05}"
        try:
            require(setup["policies"][case.mode] == case.policy, "policy changed")
            engine, end = checked_report(path, case, setup["seconds"])
            with (path / "trace").open() as lines:
                result, chase = read_trace(lines, case, engine, end)
            key = case.encounter()
            require(openings.setdefault(key, result["opening"]) == result["opening"], "different openings")
            seen = modes.setdefault(key, set())
            require(case.policy not in seen, "duplicate fight")
            seen.add(case.policy)
        except (ValueError, KeyError, IndexError) as exc:
            raise ValueError(f"case {index}: {exc}") from exc
        rows.append(record | result)
        attackers.extend(dict(index=index, policy=case.policy) | v for v in chase)
    require(rows and all(group == set(setup["policies"]) for group in modes.values()), "missing pairs")
    csv_file(root / "mines.csv", rows)
    if attackers:
        csv_file(root / "attackers.csv", attackers)
    else:
        (root / "attackers.csv").write_text(
            "index,policy,attacker,opened,target,focus_ms,hits,dead_ms,next_victim_ms,next_miner_ms,died\n")
    print(len(rows), "verified fights on", len(openings), "matched starts")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--exe", type=Path, default=run.sim.DEFAULT_EXE)
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--jobs", type=int, choices=range(1, 17), default=1)
    p.add_argument("--seconds", type=int, choices=(120, 150, 180), default=150)
    p.add_argument("--policy", nargs=2, action="append", metavar=("NAME", "MILITIA"), default=[])
    p.add_argument("--seeds", type=int, nargs="+", default=[1843])
    variant = p.add_mutually_exclusive_group()
    variant.add_argument("--waves", action="store_true", help="reinforce a small guard under a large raid")
    variant.add_argument("--placement", action="store_true", help="test seven positions around the mine")
    variant.add_argument("--sides", action="store_true", help="attack across the line from mine to drop site")
    variant.add_argument("--mass", action="store_true", help="send six, ten or twenty attackers against one tower")
    variant.add_argument("--towers", action="store_true", help="guard tower trials, with and without late relief")
    p.add_argument("--rescore", action="store_true")
    args = p.parse_args()
    if args.rescore:
        score_games(args.out)
    else:
        run_games(args)


if __name__ == "__main__":
    main()
