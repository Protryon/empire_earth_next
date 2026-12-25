"""Compare local worker defenses in the battle runner's cleared Plains arena."""
import argparse
from concurrent.futures import ThreadPoolExecutor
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

    def __post_init__(self):
        require(all(type(x) is int for x in (self.seed, self.seat, self.facing, self.count, self.delay,
                                             self.help, self.mode, self.epoch)), "expected integer parameters")
        require(0 < self.seed < 2**31 and self.seat in (1, 2) and self.facing in (1, -1) and self.epoch == 3,
                "invalid deployment")
        require(self.raider in spec.FIELD and 1 <= self.count <= 6 and 0 <= self.help <= 8 and
                0 <= self.delay <= 30_000 and (self.help or not self.delay), "invalid forces")
        require(0 <= self.mode < 8 and re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", self.policy), "invalid policy")

    def record(self):
        return asdict(self)

    def settings(self):
        return dict(owner=self.seat, x=58, y=58, facing=self.facing, count=self.count, raider=self.raider,
                    delay=self.delay, policy=f"mode{self.mode}", guard=spec.PIKE, help=self.help,
                    token=fingerprint(self.record())[:16])

    def encounter(self):
        return self.seed, self.seat, self.facing, self.count, self.raider, self.delay, self.help


def cases(seeds, labels):
    require(len(labels) == len(set(labels)) and 2 <= len(labels) <= 8, "expected distinct policies")
    require(seeds and len(seeds) == len(set(seeds)), "expected distinct seeds")
    for seed in seeds:
        for seat in (1, 2):
            for facing in (-1, 1):
                for count, raider in RAIDERS:
                    for delay, guards in ((0, 0), (4000, 1), (3000, count+2), (10000, count+2), (21000, count+2)):
                        for mode, label in enumerate(labels):
                            yield Case(seed, seat, facing, count, raider, delay, guards, mode, label)


def run_games(args):
    """Freeze the supplied modules and reuse the battle runner's private map and process pool."""
    labels = [label for label, _ in args.policy]
    games = list(cases(args.seeds, labels))
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    args.controller = {"engagement.lua": (HERE / "miners.lua").read_bytes()}
    for i, (_, path) in enumerate(args.policy):
        script = f"mode{i}.lua"
        args.controller[script] = Path(path).read_bytes()
        (args.out / script).write_bytes(args.controller[script])
    run.dump(args.out / "cases.json", [g.record() for g in games])
    args.arena = run.arena_digest(run.ground_scripts(run.sim.data_tree(args.data)))
    digest = run.duel.copper.digest

    def setup():
        return dict(exe=digest(args.exe), overlay=run.sim.overlay_hash(run.sim.data_tree(args.data)),
                    arena=args.arena, policies=labels, seconds=args.seconds, jobs=args.jobs,
                    inputs={p.name: digest(p) for p in [Path(__file__), HERE / "miners.lua", HERE / "score.py",
                            HERE / "run.py", HERE / "economy.civ", *args.out.glob("mode*.lua")]})

    record = setup()
    run.dump(args.out / "setup.json", record)
    indexed = list(enumerate(games))
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        list(pool.map(lambda shard: run.run_worker(args, shard), [indexed[i::args.jobs] for i in range(args.jobs)]))
    require(record == setup(), "inputs changed during the run")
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
    hits, steps, samples, focus, checks, roster = [], [], [], [], [], []
    dead, site, amount, resume = {}, None, None, 0
    attacked = set()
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
            elif tag in ("mine.miner", "mine.soldier"):
                i, x, y, hp = (int(data[k]) for k in ("id", "x", "y", "hp"))
                require(i not in roles and hp > 0, "duplicate or dead unit")
                roles[i] = seat
                if tag == "mine.miner":
                    require(own and t < 2000 and abs(x-58) <= 1 and abs(y-58) == 2, "wrong crew")
                    miners.add(i)
                else:
                    at = SPAWN + (case.delay if own else 0)
                    require(at <= t < at+2100 and data["type"] == (spec.PIKE if own else case.raider)
                            and abs(x-58-(7 if own else -5)*case.facing) <= 1 and abs(y-58) <= 5,
                            "unexpected deployment")
                    (guards if own else raiders).add(i)
                if i not in guards:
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
                steps.append((t, i, int(data["guard"])))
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
            require(roles.get(source) == seat and roles.get(victim) == int(data["owner"])
                    and seat != int(data["owner"]) and hp > 0, "outside interference")
            hits.append((t, source, victim, hp))
        elif code in ("unit.death", "next.death", "building.lost"):
            victim = int(data["id"])
            require(roles.get(victim) == seat and victim not in dead, "unrecognized loss")
            dead[victim] = t
    require(scripts == starts == {1: engine, 2: engine} and checked == {1, 2}, "wrong scripts")
    require(len(miners) == 6 and len(raiders) == case.count and len(guards) == case.help, "missing troops")
    require(len(roles) == 7 + case.count + case.help, "duplicate deployment")
    require(checks and 0 <= end-checks[-1] < 11000 and samples and focus and
            samples[0].time < 2000 and samples[0].alive == 6 and focus[0][0] < SPAWN + 2100 and
            0 <= end-samples[-1].time <= 1300 and 0 <= end-focus[-1][0] <= 900, "incomplete trace")
    for s in samples:
        require(s.alive == sum(dead.get(i, end+1) >= s.time for i in miners) or
                s.alive == sum(dead.get(i, end+1) > s.time for i in miners), "wrong survivor count")
    for t, active in focus:
        require(all(i in active for i in raiders if dead.get(i, end+1) > t)
                and all(dead.get(i, end+1) >= t for i in active), "missing or dead attacker")
    return measure(case, samples, focus, miners, raiders, guards, hits, dead, steps, resume, roster, amount, end)


def commitment(focus, dead, attacker, victim, start, end):
    """Time spent attacking this worker after contact, clipped to either death."""
    until = min(end, dead.get(attacker, end), dead.get(victim, end))
    locked = 0
    for (lo, active), (hi, _) in zip(focus, focus[1:]):
        if active.get(attacker) == victim:
            locked += max(0, min(until, hi) - max(start, lo))
    return locked


def measure(case, samples, focus, miners, raiders, guards, hits, dead, steps, resume, roster, amount, end):
    blows = [(t, a, i, hp) for t, a, i, hp in hits if a in raiders and i in miners]
    require(blows and blows[0][0] + WINDOW < samples[-1].time, "no complete contact window")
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
    s = samples[-1]
    require(all(t >= SPAWN+case.delay and g in guards and dead.get(g, end) >= t for t, _, g in steps),
            "unavailable guard")
    before = latest(start)
    opening = (roster, amount, blows[0], before.alive, before.jobs, before.amount)
    row = dict(opening=fingerprint(opening)[:16], first_ms=start, worker=first,
               first_dead=loss(first, end), first_life_ms=min(stop, dead.get(first, end))-start,
               focus_ms=sum(v["focus_ms"] for v in pursuit),
               dead_ms=sum(v["dead_ms"] for v in pursuit),
               opener_ms=commitment(focus, dead, leader, first, start, stop),
               other_losses=sum(loss(i, stop) for i in miners-{first}),
               other_damage=sum(hp for t, a, i, hp in blows if start <= t < stop and i != first),
               other_work_ms=coworkers(stop), gold=before.amount-latest(stop).amount,
               store_damage=sum(hp for _, a, i, hp in hits if a in raiders and i not in (guards | miners)),
               guard_near_ms=near-start if near else None, guard_hit_ms=guard_hit-start if guard_hit else None,
               until_help_ms=relief-start, focus_before_help_ms=focus_on(first, relief),
               other_work_before_help_ms=coworkers(relief), gold_before_help=before.amount-latest(relief).amount,
               steps=len(steps), dodgers=len({i for _, i, _ in steps}), resumes=resume,
               alive=6-sum(loss(i, end) for i in miners), hp=s.hp, jobs=s.jobs, extracted=amount-s.amount,
               guards_left=case.help-sum(loss(i, end) for i in guards),
               raiders_left=case.count-sum(loss(i, end) for i in raiders))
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
    csv_file(root / "attackers.csv", attackers)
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
    p.add_argument("--rescore", action="store_true")
    args = p.parse_args()
    if args.rescore:
        score_games(args.out)
    else:
        run_games(args)


if __name__ == "__main__":
    main()
