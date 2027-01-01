"""Run controlled engagements through the real EE-SIM, retaining a replayable case file and trace per game."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import re
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scenarios as spec
import score
import local_duel as duel

sim = duel.sim


def ground_scripts(stage):
    """Validate all scripts before changing any of them."""
    path = stage / "Data" / "Random Map Scripts" / "Plains.rmv"
    raw = path.read_bytes()
    for key in (b"MaxIntElevation", b"ForestsPerPlayer", b"PlayerTreePercentage",
                b"InnerNeutralTreePercentage", b"OuterNeutralTreePercentage"):
        new = b"1" if key == b"MaxIntElevation" else b"0"
        raw, n = re.subn(rb"(?m)^" + key + rb"[ \t]+\w+", key + b" " + new, raw)
        if n != 1:
            raise ValueError(f"expected one setting for {key} in {path}")
    raw, n = re.subn(rb"(?m)^(ResourcePer(?:Player|NeutralLand)\s+\(\w+,)[ \t]+\w+\)", rb"\g<1> 0)", raw)
    if n != 12:
        raise ValueError(f"unexpected resource settings in {path}")
    # The small-map script also places animals and deposits explicitly.
    # In particular, a tiger can attack a stationary gun from behind.
    size = path.parent / "Plains" / "Plains Small.rmv"
    layout = size.read_bytes()
    for command, expected in ((b"PlaceWorldUnitInRing", 14), (b"PlaceResourceInRing", 10)):
        layout, n = re.subn(rb"(?mi)^[ \t]*" + command + rb"[ \t]*\([^\r\n]*\)[ \t]*\r?$", b"", layout)
        if n != expected:
            raise ValueError(f"unexpected {command} count in {size}")
    if re.search(rb"(?mi)^[ \t]*Place", layout):
        raise ValueError(f"unexpected placement in {size}")
    # Player and neutral herds are independent of the animal settings
    # above. Only the two capitals are needed to locate the battlefield.
    initial = path.parent / "Common" / "Tourney Common Initial Units.rmv"
    setup = initial.read_bytes()
    for cmd, expected in ((rb"RandomHerdPer(?:Player|Neutral)\s+[0-9]+", 6),
                          (rb"PlaceUnit\s+\((?:Female)?Citizen,[^\r\n]*\)", 20)):
        setup, n = re.subn(rb"(?mi)^[ \t]*" + cmd + rb"[ \t]*\r?$", b"", setup)
        if n != expected:
            raise ValueError(f"unexpected starting units in {initial}")
    if re.search(rb"(?mi)^[ \t]*(?:\w*HerdPer|Place(?!Unit\s+\(bCapitol,))", setup):
        raise ValueError(f"unexpected placement in {initial}")
    return {path: raw, size: layout, initial: setup}


def arena_digest(scripts):
    return {p.name: hashlib.sha256(raw).hexdigest() for p, raw in scripts.items()}


def clear_ground(stage):
    # sim.stage_tree hardlinks random map files. Replace the path only
    # inside this temporary stage, never write to the original inode.
    scripts = ground_scripts(stage)
    for path, raw in scripts.items():
        private = path.with_suffix(".private")
        with private.open("xb") as f:
            f.write(raw)
        private.replace(path)
    return arena_digest({p: p.read_bytes() for p in scripts})


def literal(value):
    """Serialize only fields of a validated Battle, never arbitrary executable input."""
    if isinstance(value, str) and re.fullmatch(r"[a-z0-9_]+", value):
        return '"' + value + '"'
    if type(value) is int:
        return str(value)
    if isinstance(value, (list, tuple)):
        return "{" + ",".join(map(literal, value)) + "}"
    raise ValueError(f"bad engagement setting {value!r}")


def manifest(scripts, games, controller):
    data = json.loads((duel.pair.AI / "ais.json").read_text())
    classic, = [a for a in data["ais"] if a["id"] == "classic_lua"]
    if len(data["ais"]) + len(games) > 64:
        raise ValueError("too many different encounters for a single manifest")
    scripts.mkdir()
    for name, content in controller.items():
        (scripts / name).write_bytes(content)
    for index, battle in enumerate(games):
        name = f"match{index}"
        params = ",".join(f"{key}={literal(value)}" for key, value in battle.settings().items())
        (scripts / f"{name}.lua").write_text('return require("engagement").configure{' + params + '}\n')
        data["ais"].append(dict(classic, id=name, name=name, script=name, classic=False,
                                hidden=True, sees_all=False, fills_garrison=False))
    (scripts / "ais.json").write_text(json.dumps(data, indent=2) + "\n")


def flags(battle, engine, seconds, path, terrain="Plains"):
    resources = "High" if battle.range_trial else "Low"
    preset = "Deathmatch" if battle.guard_upgrades or battle.gun_levels else f"Standard - {resources}"
    # Both seats otherwise draw premades, which can change range, armor
    # or HP between identical games. Neither choice buffs this roster.
    return ["--seed", battle.seed, "--ai", 1, "--local-ai", engine, "--engine", engine,
            "--local-civ", HERE / "economy.civ", "--opponent-civ", "Germany",
            "--map-size", "Small", "--map-type", terrain, "--lobby", f"181={preset}",
            "--lobby", f"183=#{battle.epoch}",
            "--difficulty", "Medium", "--pt-rate", 44, "--cheats", "none", "--personality", "balanced",
            "--game-seconds", seconds, "--sample-seconds", 30, "--wall-timeout", 90, "--ai-trace",
            "--trace", path / "trace", "--report", path / "report.json"]


def dump(path, record):
    path.write_text(json.dumps(record, indent=2) + "\n")


def run_worker(args, shard):
    # Isolate the writable stage and edited map for the lifetime of one worker.
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="battle-") as temp:
        work = Path(temp).resolve()
        stage = sim.stage_tree(sim.data_tree(args.data), work / "stage")
        if clear_ground(stage) != args.arena:
            raise RuntimeError("staged arena changed")
        for start in range(0, len(shard), 48):
            block = shard[start:start+48]
            scripts = work / f"scripts-{start}"
            manifest(scripts, [case for _, case in block], args.controller)
            env = {k: v for k, v in duel.copper.game_env(scripts).items() if not k.startswith("EE_AI_")}
            env.update(EE_AI_SCRIPTS=str(scripts), EE_AI_TEST_SPAWN="1")
            with sim.Batch(stage, exe=args.exe.resolve(), log=args.out / f"startup-{block[0][0]}") as batch:
                for slot, (index, battle) in enumerate(block):
                    path = args.out / f"{index:05}"
                    path.mkdir()
                    name = f"match{slot}"
                    dump(path / "case.json", battle.record())
                    result = batch.play(flags(battle, name, args.seconds, path), err=path / "log", env=env, timeout=120)
                    if result["rc"] or not result["report"]:
                        raise RuntimeError(f"failed encounter {index}, see {path / 'log'}")
                    if "next.error" in (path / "log").read_text(errors="replace"):
                        raise RuntimeError(f"Lua error during encounter {index}, see {path / 'trace'}")
                    dump(path / "run.json", dict(engine=name, wall=result["wall"], restarted=result["restarted"]))


def policy_games(args, games, harness, scorer):
    """Use the same private map and process pool for alternative militia controllers."""
    labels = [label for label, _ in args.policy]
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    args.controller = {"engagement.lua": harness.read_bytes()}
    for i, (_, path) in enumerate(args.policy):
        script = f"mode{i}.lua"
        args.controller[script] = Path(path).read_bytes()
        (args.out / script).write_bytes(args.controller[script])
    dump(args.out / "cases.json", [g.record() for g in games])
    args.arena = arena_digest(ground_scripts(sim.data_tree(args.data)))
    digest = duel.copper.digest

    def setup():
        return dict(exe=digest(args.exe), overlay=sim.overlay_hash(sim.data_tree(args.data)),
                    arena=args.arena, policies=labels, seconds=args.seconds, jobs=args.jobs,
                    inputs={p.name: digest(p) for p in [scorer, harness, HERE / "score.py",
                            HERE / "run.py", HERE / "economy.civ", *args.out.glob("mode*.lua")]})

    record = setup()
    dump(args.out / "setup.json", record)
    indexed = list(enumerate(games))
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        list(pool.map(lambda shard: run_worker(args, shard), [indexed[i::args.jobs] for i in range(args.jobs)]))
    score.require(record == setup(), "inputs changed during the run")


def schedule(args):
    if args.replay:
        record = json.loads(args.replay.read_text())
        return [spec.Battle.read(row) for row in (record if isinstance(record, list) else [record])]
    games = []
    for seed in args.seeds:
        for case in spec.cases(args.suite, seed, args.draws):
            pair = [case]
            if args.trial_militia:
                if case.response != "hunt":
                    continue
                pair.append(replace(case, response="trial"))
            elif args.trial_guard_siege:
                if case.response != "defend" or not case.gun_levels:
                    continue
                pair.append(replace(case, response="hold_trial"))
            elif args.trial_siege or args.trial_groups:
                if case.order != "classic":
                    continue
                pair.append(replace(case, order="pilot" if args.trial_siege else "groups"))
            for b in pair:
                games.append(b)
                if args.both_seats:
                    games.append(replace(b, seat=3-b.seat))
    return games


def play(args):
    games = schedule(args)
    if args.arrival_spacing is not None:
        if args.replay:
            raise ValueError("the replay already specifies each reinforcement tile")
        games = list(spec.spaced_reinforcements(games, args.arrival_spacing))
    if not games:
        raise ValueError("empty schedule, check that the suite supports the selected trial")
    if any(b.arrivals and b.arrivals[-1] + 3 >= args.seconds for b in games):
        raise ValueError("allow time for the last reinforcement")
    if args.seconds < 305 and any(b.guard_upgrades for b in games):
        raise ValueError("allow time for the guard upgrades and attacker deployment")
    if args.seconds < 205 and any(b.gun_levels for b in games):
        raise ValueError("allow time for the range upgrades and the encounter")
    if args.seconds < 135 and any(b.range_trial for b in games):
        raise ValueError("allow time for both catapult upgrades")
    if any(b.response == "trial" for b in games) != bool(args.trial_militia):
        raise ValueError("a trial case requires its private militia module")
    if any(b.order == "pilot" for b in games) != bool(args.trial_siege):
        raise ValueError("a pilot order requires its private siege module")
    if any(b.response == "hold_trial" for b in games) != bool(args.trial_guard_siege):
        raise ValueError("a defensive battery trial requires its private siege module")
    if any(b.order == "groups" for b in games) != bool(args.trial_groups):
        raise ValueError("a groups order requires its private groups module")
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    dump(args.out / "cases.json", [b.record() for b in games])
    jobs = min(args.jobs, len(games))
    # Freeze the controller for the entire suite, including later batches.
    args.controller = {name: (HERE / name).read_bytes() for name in ("engagement.lua", "wings.lua")}
    for name, path in (("trial_militia.lua", args.trial_militia), ("trial_siege.lua", args.trial_siege),
                       ("trial_guard_siege.lua", args.trial_guard_siege),
                       ("trial_groups.lua", args.trial_groups)):
        if path:
            args.controller[name] = path.read_bytes()
            (args.out / name).write_bytes(args.controller[name])
    files = [HERE / "economy.civ", HERE / "scenarios.py", HERE / "score.py",
             HERE.parent / "counter_orders.py", Path(__file__)]
    args.arena = arena_digest(ground_scripts(sim.data_tree(args.data)))
    record = dict(seconds=args.seconds, exe=duel.copper.digest(args.exe), jobs=jobs, arena=args.arena,
                  overlay=sim.overlay_hash(sim.data_tree(args.data)),
                  harness={p.name: duel.copper.digest(p) for p in files})
    record["harness"].update({k: hashlib.sha256(v).hexdigest() for k, v in args.controller.items()})
    dump(args.out / "setup.json", record)
    start = time.monotonic()
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        schedule_rows = list(enumerate(games))
        list(pool.map(lambda items: run_worker(args, items), [schedule_rows[i::jobs] for i in range(jobs)]))
    elapsed = time.monotonic() - start
    if record["overlay"] != sim.overlay_hash(sim.data_tree(args.data)) or record["exe"] != duel.copper.digest(args.exe):
        raise RuntimeError("simulation binary or game data changed during the run")
    if record["harness"]["economy.civ"] != duel.copper.digest(HERE / "economy.civ"):
        raise RuntimeError("civilization changed during the run")
    dump(args.out / "elapsed.json", dict(wall=round(elapsed, 3), games=len(games)))
    print(f"{len(games)} games in {elapsed:.2f}s", flush=True)
    score.score(args.out)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--suite", choices=("smoke", "siege", "breach", "battery", "field", "frontage",
                                       "escorts", "flank", "relief", "few", "columns", "patrol", "muster",
                                       "escort-size", "town", "town-ages", "town-varied", "town-budget",
                                       "feint", "mixed", "fuzz", "reinforcements", "mixed-relief", "town-relief",
                                       "stable", "battery-range", "tower-range", "escort-value", "counterbattery"),
                   default="smoke")
    p.add_argument("--arrival-spacing", choices=(1, 2, 3), type=int,
                   help="space reinforcement lanes this many tiles apart on both sides of every comparison")
    p.add_argument("--replay", type=Path, help="play case.json or cases.json verbatim")
    custom = p.add_mutually_exclusive_group()
    custom.add_argument("--trial-militia", type=Path, help="compare a trusted local militia.lua with Classic's hunt response")
    custom.add_argument("--trial-siege", type=Path, help="compare a trusted local siege.lua with Classic's attack orders")
    custom.add_argument("--trial-guard-siege", type=Path,
                        help="compare a trusted siege.lua on the defending side of counterbattery forts")
    custom.add_argument("--trial-groups", type=Path, help="use a trusted local groups.lua for the attacking group only")
    p.add_argument("--exe", type=Path, default=sim.DEFAULT_EXE)
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--seconds", type=int, help="per fight, default 120 or the original horizon for replays")
    p.add_argument("--seeds", type=int, nargs="+", default=[1843])
    p.add_argument("--draws", type=int, default=12, help="number of randomized formations per seed")
    p.add_argument("--both-seats", action="store_true", help="swap which side commands first at the same positions")
    args = p.parse_args()
    if args.seconds is None:
        root = args.replay and args.replay.resolve().parent
        if root and args.replay.name == "case.json":
            root = root.parent
        setup = root and root / "setup.json"
        default = 365 if args.suite in ("battery-range", "tower-range", "escort-value", "counterbattery") else 120
        args.seconds = json.loads(setup.read_text())["seconds"] if setup and setup.is_file() else default
    if args.jobs < 1 or args.draws < 1 or not 30 <= args.seconds <= 600:
        p.error("use positive job and draw counts and a horizon from 30 to 600 seconds")
    if len(set(args.seeds)) != len(args.seeds):
        p.error("repeated seeds")
    play(args)


if __name__ == "__main__":
    main()
