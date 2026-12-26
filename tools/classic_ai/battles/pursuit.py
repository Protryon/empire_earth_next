"""Measure the cost of following raiders away from a working site."""
import argparse
from collections import Counter
from dataclasses import asdict, dataclass
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run
from score import checked_report, csv_file, fields, fingerprint, require


@dataclass(frozen=True)
class Chase:
    seed: int
    seat: int
    facing: int
    epoch: int
    count: int
    pull: int
    mode: int
    policy: str

    def __post_init__(self):
        require(all(type(v) is int for v in (self.seed, self.seat, self.facing, self.epoch, self.count,
                                             self.pull, self.mode)), "expected integer settings")
        require(0 < self.seed < 2**31 and self.seat in (1, 2) and self.facing in (-1, 1),
                "invalid map or seat")
        require(self.epoch in (0, 1, 2) and self.count in (4, 8) and self.pull in (0, 10, 32),
                "unexpected raid")
        require(0 <= self.mode < 8 and re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", self.policy),
                "invalid policy")

    def record(self):
        return asdict(self)

    def encounter(self):
        return self.seed, self.seat, self.facing, self.epoch, self.count, self.pull

    def settings(self):
        raider = "inf02_spearman" if self.epoch else "inf01_clubman"
        return dict(owner=self.seat, facing=self.facing, x=58, y=58, count=self.count, pull=self.pull,
                    raider=raider, policy=f"mode{self.mode}", token=fingerprint(self.record())[:16])


def cases(seeds, labels, quick=False):
    require(2 <= len(set(labels)) == len(labels) <= 8, "expected distinct policies")
    require(seeds and len(set(seeds)) == len(seeds), "expected distinct seeds")
    for seed in seeds:
        for seat in (1, 2):
            for facing in ((1,) if quick else (-1, 1)):
                for epoch, count in ((1, 8), (1, 4), (0, 4), (2, 4)):
                    for pull in ((32,) if quick else (0, 10, 32)):
                        for mode, label in enumerate(labels):
                            yield Chase(seed, seat, facing, epoch, count, pull, mode, label)


def read(lines, case, engine, end):
    """Require the same deployment and first contact before judging the defense."""
    settings = case.settings()
    checks, roster, pulls, samples, stops, fights, kills, hits = [], [], [], [], [], [], {}, []
    players, scripts, starts = set(), {}, {}
    workers, attackers = {}, set()
    previous = None
    for raw in lines:
        line, _, stock = raw.removeprefix("debugstring ").partition(" |")
        require("next.error" not in line and "budget exceeded" not in line, "script error")
        if not line.startswith("EE-AI ") or line.startswith("EE-AI engine "):
            continue
        _, stamp, player, group, verb, *words = line.split()
        t, seat = int(stamp), int(player[1:])
        d = fields(line)
        tag = words[0] if words else ""
        own = seat == case.seat
        if (group, verb) == ("sim", "hash"):
            require(seat == 0 and (not checks or 9000 <= t-checks[-1][0] <= 11000), "bad check interval")
            checks.append((t, d["units"], d["rng"], d["inputs"], d["ai"]))
        elif verb == "next.script":
            require(seat not in scripts, "duplicate script")
            scripts[seat] = d["name"]
        elif (group, verb) == ("cp", "start"):
            require(seat not in starts and d["cheats"] == "none" and d["cheating"] == "0"
                    and d["cost100"] == "100" and d["difficulty"] == "1" and d["personality"] == "balanced",
                    "wrong player settings")
            starts[seat] = d["engine"]
        elif verb == "next.cmd":
            previous = t, seat, tag, d
        elif verb == "next.print" and tag == "chase.case":
            require(seat not in players and all(d[k] == settings[k] for k in ("token", "policy")),
                    "mismatched scenario")
            players.add(seat)
        elif verb == "next.print" and tag in ("chase.worker", "chase.raider"):
            uid, x, y = (int(d[k]) for k in ("id", "x", "y"))
            require(uid > 0 and uid not in workers and uid not in attackers, "duplicate unit")
            if tag == "chase.worker":
                require(own and t < 2000 and abs(x-58) <= 1 and abs(y-58) <= 7, "wrong crew")
                workers[uid] = int(d["site"])
            else:
                require(not own and 18000 <= t < 20100 and d["type"] == settings["raider"]
                        and abs(x-58+case.facing*4) <= 1 and abs(y-58) <= 5, "wrong raiders")
                attackers.add(uid)
            roster.append((t, seat, uid, x, y))
        elif verb == "next.print" and tag == "chase.sample":
            alive, jobs, fighting, far, amount = (int(d[k]) for k in ("alive", "working", "fighting", "far", "amount"))
            gold = int(fields(stock)["g"])
            require(own and 0 <= jobs + fighting <= alive <= 24 and 0 <= far <= alive
                    and min(jobs, fighting, gold, amount) >= 0, "invalid work sample")
            if samples:
                old = samples[-1]
                require(0 < t-old[0] <= 1200 and alive <= old[1] and amount <= old[5] and gold >= old[6],
                        "non-monotone mine history")
            samples.append((t, alive, jobs, fighting, far, amount, gold))
        elif verb == "next.print" and tag == "chase.pull":
            x, y, n = int(d["x"]), int(d["y"]), int(d["n"])
            require(not own and 27000 <= t < 28200 and case.pull and x == 58-case.facing*case.pull and y == 58
                    and previous and previous[:3] == (t, seat, "move")
                    and all(previous[3][k] == str(v) for k, v in dict(a=x, b=y, n=n, result="ok").items())
                    and 0 < n <= case.count, "missing or incorrect withdrawal")
            pulls.append((t, n))
            previous = None
        elif verb == "next.print" and words[:2] == ["classic_lua", "militia.pursuit"]:
            count = int(d["stopped"])
            require(own and previous and previous[:3] == (t, seat, "stop") and int(d["first"]) in workers
                    and int(d["target"]) in attackers and d["code"] == previous[3]["result"] == "ok"
                    and 0 < count == int(previous[3]["n"]) == int(d["selected"]), "bad stop receipt")
            stops.append((t, count))
            previous = None
        elif verb == "next.print" and words[:3] == ["classic_lua", "militia", "fight"]:
            require(own and int(d["soldiers"]) == 0 and 0 <= int(d["citizens"]) <= 24, "bad militia")
            fights.append((t, int(d["citizens"]), int(d["raiders"])))
        elif verb in ("unit.death", "next.death") and d["unit"] != "pathpoint":
            uid = int(d["id"])
            require(uid in (workers if own else attackers) and uid not in kills and
                    d["unit"] == ("citizen" if own else settings["raider"]), "unknown casualty")
            kills[uid] = (t, d["killer"], int(d["x"]), int(d["y"]))
        elif verb == "hit":
            hits.append((t, int(d["source"]), int(d["victim"]), int(d["hp"])))

    require(scripts == starts == {1: engine, 2: engine} and players == {1, 2}, "missing or changed controller")
    require(len(workers) == 24 and len(attackers) == case.count and
            sorted(Counter(workers.values()).values()) == [6]*4, "incomplete force")
    require(len(pulls) == int(bool(case.pull)), "missing or extra retreat")
    require(checks and checks[0][0] < 1000 and checks[0][1].startswith("2/")
            and 0 <= end-checks[-1][0] <= 11000, "incomplete simulation checks")
    require(samples and samples[0][0] < 2000 and 0 <= end-samples[-1][0] <= 1200
            and samples[0][1] == 24 and samples[0][6] == 0, "incomplete worker samples")
    require(all(alive == 24-sum(uid in workers and loss[0] < t for uid, loss in kills.items())
                for t, alive, *_ in samples if not any(loss[0] == t for loss in kills.values())),
            "unmatched worker casualty")
    lost = [value for uid, value in kills.items() if uid in workers]
    enemies = [value for uid, value in kills.items() if uid in attackers]
    # An excessively short leash can even stop workers during the first
    # fight. Count that as a response, while still checking for differences
    # before the first order and reporting differences before the move.
    def signature(until):
        return fingerprint([roster, workers, checks[:3],
                            *[[r for r in records if r[0] < until] for records in (samples, fights, hits)]])

    contact = min(27000, fights[0][0]+1) if fights else 27000
    require(not stops or stops[0][0] >= contact, "stop without preceding fight")
    opening = signature(contact)
    worked = sum((b[0]-a[0])*a[2] for a, b in zip(samples, samples[1:]))
    return dict(opening=opening, before_move=signature(27000),
                replay=fingerprint([checks, samples, fights, hits, kills, stops]),
                first_crew=fights[0][1] if fights else 0, rallies=len(fights),
                stop_ms=stops[0][0] if stops else None, stopped=sum(n for _, n in stops),
                attackers_lost=len(enemies), workers_lost=len(lost),
                distant_attackers_lost=sum((x-58)**2+(y-58)**2 > 225 for _, _, x, y in enemies),
                tower_kills=sum(":b_guard_tower_" in tag for _, tag, *_ in lost),
                distant_losses=sum((x-58)**2+(y-58)**2 > 225 for _, _, x, y in lost),
                max_far=max(s[4] for s in samples), work_ms=worked, final_jobs=samples[-1][2],
                extracted=samples[0][5]-samples[-1][5], delivered=samples[-1][6],
                worker_damage=sum(v for _, a, b, v in hits if a in workers and b in attackers))


def rescore(root):
    setup = json.loads((root / "setup.json").read_text())
    names = setup["policies"]
    require(2 <= len(set(names)) == len(names) <= 8, "invalid policy list")
    for i in range(len(names)):
        filename = f"mode{i}.lua"
        require(run.duel.copper.digest(root / filename) == setup["inputs"][filename], "policy changed")
    rows, paired = [], {}
    plan = json.loads((root / "cases.json").read_text())
    seeds = list(dict.fromkeys(r["seed"] for r in plan))
    require(plan and any(plan == [c.record() for c in cases(seeds, names, quick)] for quick in (True, False)),
            "incomplete or reordered schedule")
    for i, data in enumerate(plan):
        path = root / f"{i:05}"
        try:
            case = Chase(**data)
            require(case.mode < len(names) and names[case.mode] == case.policy, "policy mismatch")
            engine, end = checked_report(path, case, setup["seconds"])
            with (path / "trace").open() as lines:
                stats = read(lines, case, engine, end)
            group = paired.setdefault(case.encounter(), {})
            require(case.policy not in group, "duplicate policy")
            group[case.policy] = stats["opening"]
            rows.append(dict(index=i) | data | stats)
        except (ValueError, KeyError, OSError) as exc:
            raise ValueError(f"{path}: {exc}") from exc
    for key, group in paired.items():
        require(set(group) == set(names) and len(set(group.values())) == 1,
                f"{key}: incomplete or different starting states")
    csv_file(root / "chases.csv", rows)
    print(len(rows), "verified encounters on", len(paired), "starts")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--exe", type=Path, default=run.sim.DEFAULT_EXE)
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--jobs", type=int, choices=range(1, 17), default=1)
    p.add_argument("--seconds", type=int, choices=(150, 180, 210, 300), default=180)
    p.add_argument("--policy", nargs=2, action="append", metavar=("NAME", "MILITIA"), default=[])
    p.add_argument("--seeds", type=int, nargs="+", default=[1843])
    p.add_argument("--quick", action="store_true", help="one direction, distant retreats only")
    p.add_argument("--rescore", action="store_true")
    args = p.parse_args()
    if not args.rescore:
        games = list(cases(args.seeds, [label for label, _ in args.policy], args.quick))
        run.policy_games(args, games, HERE / "pursuit.lua", Path(__file__))
    rescore(args.out)


if __name__ == "__main__":
    main()
