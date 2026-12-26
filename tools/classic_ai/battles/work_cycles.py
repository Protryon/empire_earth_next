"""Measure the effect of stopping a gatherer before reissuing its current job."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run
from local_duel import game_log, sim

KINDS = ("wood", "iron", "gold", "stone")
MODES = ("keep", "both", "gather")
SECONDS = 930
EVENT = re.compile(r"debugstring EE-AI (\d+) p([12]) \S+ (\S+) (.*)")


def manifest(folder):
    folder.mkdir()
    data = json.loads((run.duel.pair.AI/"ais.json").read_text())
    base, = [item for item in data["ais"] if item["id"] == "classic_lua"]
    (folder/"cycle.lua").write_bytes((HERE/"work_cycles.lua").read_bytes())
    names = []
    for kind in KINDS:
        for mode in MODES:
            name = kind+mode
            (folder/(name+".lua")).write_text(f'return require("cycle")("{kind}","{mode}")\n')
            data["ais"].append(dict(base, id=name, name=name, script=name, classic=False,
                                    hidden=True, sees_all=False, fills_garrison=False))
            names.append(name)
    (folder/"ais.json").write_text(json.dumps(data, indent=2)+"\n")
    return names


def play(root, exe, data, seeds):
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    root.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="gather-") as temp:
        work = Path(temp).resolve()
        stage = sim.stage_tree(sim.data_tree(data), work/"stage")
        names = manifest(work/"scripts")
        env = {k: v for k, v in run.duel.copper.game_env(work/"scripts").items() if not k.startswith("EE_AI_")}
        env.update(EE_AI_SCRIPTS=str(work/"scripts"), EE_AI_EXP="deposits")
        with sim.Batch(stage, exe=exe.resolve(), log=root/f"startup-{seeds[0]}") as batch:
            for seed in seeds:
                for name in names:
                    path = root/str(seed)/name
                    path.mkdir(parents=True)
                    flags = ["--seed", seed, "--ai", 1, "--local-ai", name, "--engine", name,
                             "--local-civ", HERE/"economy.civ", "--opponent-civ", "Germany",
                             "--map-size", "Small", "--map-type", "Plains", "--lobby", "181=Standard - Low",
                             "--lobby", "183=#3", "--difficulty", "Medium", "--pt-rate", 44, "--cheats", "none",
                             "--personality", "balanced", "--game-seconds", SECONDS, "--sample-seconds", 30,
                             "--wall-timeout", 90, "--ai-trace", "--trace", path/"trace", "--report", path/"report.json"]
                    result = batch.play(flags, err=path/"log", env=env, timeout=120)
                    if result["rc"] or not result["report"]:
                        raise RuntimeError((seed, name, result["rc"]))


def read(lines, seat, kind, mode):
    """Match the worker's actual commands and credited loads to a ten-minute test."""
    start = end = None
    active, orders, deposits, deaths = [], [], [], []
    for line in lines:
        m = EVENT.match(line)
        if not m or int(m[2]) != seat:
            continue
        ms, event, body = int(m[1]), m[3], m[4].split(" | ")[0]
        d = game_log.kv(body)
        if event == "next.print" and body.startswith("cycle."):
            phase = body.split()[0]
            if int(d["at"]) != ms or end:
                raise ValueError("misplaced work cycle marker")
            if phase in ("cycle.start", "cycle.missing"):
                if start or d["kind"] != kind:
                    raise ValueError("unexpected starting job")
                if phase == "cycle.missing":
                    return None
                if (d["ok"], d["n"]) != ("ok", "1"):
                    raise ValueError("worker not assigned")
                start = d
            elif not start or d["id"] != start["id"]:
                raise ValueError("different worker")
            elif phase == "cycle.active":
                active.append(ms)
            elif phase == "cycle.end":
                end = d
        elif event == "next.cmd" and body.startswith(("stop ", "gather ")):
            orders.append((ms, body.split()[0], d))
        elif event == "deposit":
            deposits.append((ms, d))
        elif event == "next.death":
            deaths.append((ms, d["id"]))
    if not start or not end or not 600000 <= int(end["at"])-int(start["at"]) < 602000:
        raise ValueError("incomplete gather window")
    worker, target = start["id"], start["target"]
    before, after = int(start["at"]), int(end["at"])
    if len(active) != int(end["orders"]) or any(b-a < 10000 for a, b in zip([before]+active, active)):
        raise ValueError("incorrect work timer")
    expected = [(before, "gather")]
    repeat = {"keep": (), "both": ("stop", "gather"), "gather": ("gather",)}[mode]
    expected.extend((ms, verb) for ms in active for verb in repeat)
    actual = []
    for ms, verb, d in orders:
        if d["first"] == worker and before <= ms <= after:
            if d["n"] != "1" or d["result"] != "ok" or (verb == "gather" and d["a"] != target):
                raise ValueError("unexpected worker order")
            actual.append((ms, verb))
    if actual != expected:
        raise ValueError("unexpected order sequence")
    loads = [(ms, d) for ms, d in deposits if before <= ms <= after]
    if any(d["unit"] != worker or int(d["res"]) != game_log_resource(kind) for ms, d in loads):
        raise ValueError("other production during the test")
    total = sum(int(d["amount"]) for ms, d in loads)
    if total != int(end["total"]):
        raise ValueError("unreconciled income")
    dead = any(before <= ms <= after and unit == worker for ms, unit in deaths)
    return dict(worker=worker, source=start["from"], target=target, site=start["to"], start=before, end=after,
                checks=len(active), deposits=len(loads), total=total, dead=int(dead),
                first_ms=loads[0][0]-before if loads else "")


def game_log_resource(kind):
    return 2+run.duel.RESOURCES.index(kind)


def score(root, seeds):
    for seed in seeds:
        for kind in KINDS:
            panels = defaultdict(list)
            setup = None
            for mode in MODES:
                name = kind+mode
                path = root/str(seed)/name
                report = json.loads((path/"report.json").read_text())
                cfg = report["setup"]
                if (report["outcome"] != "time-cap" or cfg["seed"] != seed or cfg["game_seconds"] != SECONDS
                        or cfg["engine"] != name or cfg["local_ai"] != name or cfg["cheats"] != "none"):
                    raise ValueError(f"wrong test configuration at {path}")
                # The manifest gives each private controller a different lobby slot.
                chosen = [v for v in cfg["lobby"] if v["control"] == 276]
                if len(chosen) != 1 or chosen[0]["line"] != name:
                    raise ValueError("wrong controller selection")
                common = {k: v for k, v in cfg.items() if k not in ("engine", "local_ai", "lobby")}
                common["lobby"] = [v for v in cfg["lobby"] if v["control"] != 276]
                if setup is not None and setup != common:
                    raise ValueError("different lobbies")
                setup = common
                lines = (path/"trace").read_text().splitlines()
                for seat in (1, 2):
                    panels[seat].append(read(lines, seat, kind, mode))
            for seat, rows in panels.items():
                if not any(rows):
                    continue
                if not all(rows) or len({tuple(r[k] for k in ("worker", "source", "target", "site", "start", "end"))
                                        for r in rows}) != 1:
                    raise ValueError(f"different initial work at {seed} p{seat} {kind}")
                for mode, row in zip(MODES, rows, strict=True):
                    yield dict(seed=seed, seat=seat, kind=kind, mode=mode, **row)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--seeds", type=int, nargs="+", default=list(range(2848, 2856)))
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--exe", type=Path, default=sim.DEFAULT_EXE)
    p.add_argument("--score", action="store_true", help="read existing traces only")
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        p.error("repeat seed")
    if not args.score:
        play(args.folder.resolve(), args.exe, args.data, args.seeds)
    rows = list(score(args.folder, args.seeds))
    if not rows:
        p.error("no comparable jobs")
    run.score.csv_file(args.output, rows)


if __name__ == "__main__":
    main()
