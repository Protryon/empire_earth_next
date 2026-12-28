"""Play the registered Classic coverage fixtures on two releases with optional callback profiling."""
import argparse
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
import tempfile
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_duel as duel


class Start(NamedTuple):
    size: str
    kind: str
    players: int
    difficulty: str
    epoch: int
    resources: str
    minutes: int
    teams: tuple = ()


COVERAGE = {
    48101: Start("Medium", "Continental", 3, "Medium", 0, "Standard - High", 90),
    48102: Start("Large", "Continental", 4, "Hard", 3, "Standard - High", 75, (1, 1, 2, 2)),
    48103: Start("Medium", "Small Islands", 2, "Hard", 0, "Standard - Low", 90),
    48104: Start("Small", "Large Islands", 2, "Medium", 8, "Standard - High", 60),
    48105: Start("Medium", "Continental", 2, "Hard", 6, "Standard - High", 60),
    48106: Start("Small", "Small Islands", 2, "Hard", 10, "Deathmatch", 30),
    48107: Start("Medium", "Continental", 3, "Hard", 12, "Deathmatch", 30),
    48108: Start("Small", "Planets Earth", 2, "Hard", 14, "Deathmatch", 30),
}

SCOUTS = {
    48301: Start("Small", "Continental", 2, "Medium", 0, "Standard - Low", 150),
    48302: Start("Small", "Continental", 2, "Medium", 0, "Standard - High", 150),
    48303: Start("Small", "Small Islands", 2, "Hard", 3, "Standard - High", 90),
    48304: Start("Medium", "Large Islands", 2, "Medium", 3, "Standard - High", 90),
    48305: Start("Small", "Large Islands", 2, "Medium", 7, "Standard - High", 75),
    48306: Start("Small", "Continental", 2, "Hard", 7, "Standard - High", 75),
    48307: COVERAGE[48106]._replace(minutes=45),
    48308: COVERAGE[48108],
}

FLEETS = {
    48401: SCOUTS[48301]._replace(minutes=210),
    48402: SCOUTS[48302]._replace(minutes=210),
    48403: SCOUTS[48303]._replace(minutes=150),
    48404: SCOUTS[48304]._replace(minutes=150),
    48405: SCOUTS[48305]._replace(minutes=120),
    48406: SCOUTS[48307]._replace(minutes=90),
    48407: COVERAGE[48108]._replace(minutes=75),
    48408: COVERAGE[48108]._replace(difficulty="Medium", minutes=75),
}

STARTS = COVERAGE | SCOUTS | FLEETS | {n: COVERAGE[48108]._replace(minutes=20) for n in range(48203, 48207)}


# Take the reading after the original callback and before logging the charge. Only use in a repeat.
METER = b"""
local function instrument(name, callback)
    return function(view, memory)
        local result = callback(view, memory)
        local used, budget = ai.used()
        print(string.format("coverage.call %s used=%d budget=%d", name, used, budget))
        return result
    end
end
M.init = instrument("init", M.init)
M.step = instrument("step", M.step)
M.micro = instrument("micro", M.micro)
"""


def prepare(out, overlay, profile):
    if profile:
        main = (overlay / "main.lua").read_bytes().rstrip()
        if not main.endswith(b"\nreturn M"):
            raise ValueError("unexpected Classic entry point")
        wrapper = out / "meter"
        wrapper.mkdir()
        (wrapper / "main.lua").write_bytes(main.removesuffix(b"return M") + METER + b"\nreturn M\n")
        duel.pair.prepare(out / "scripts", wrapper, common=overlay, control=wrapper, control_engine="classic_lua")
    else:
        duel.pair.prepare(out / "scripts", None, common=overlay)


def flags(out, seed, start):
    args = ["--seed", str(seed), "--ai", str(start.players - 1), "--map-size", start.size,
            "--map-type", start.kind, "--difficulty", start.difficulty, "--lobby", f"181={start.resources}",
            "--lobby", f"183=#{start.epoch}", "--pt-rate", "44", "--cheats", "none", "--personality", "balanced",
            "--local-ai", "classic_alt", "--engine", "classic_lua", "--game-seconds", str(60 * start.minutes),
            "--wall-timeout", "1800", "--sample-seconds", "30", "--ai-trace", "--trace", str(out / "trace"),
            "--game-log", str(out / "game.log"), "--report", str(out / "report.json"),
            "--checksum-trace", str(out / "ticks")]
    for control, team in enumerate(start.teams, 62):
        args += ["--lobby", f"{control}={team}"]
    return args


def run(args, seed, role, profile):
    out = args.output / str(seed) / (role + ("-profile" if profile else ""))
    out.mkdir(parents=True)
    prepare(out, args.sources / role, profile)
    env = duel.copper.game_env(out / "scripts")
    env["EE_AI_EXP"] = "deposits,spending"
    sim = duel.sim
    with tempfile.TemporaryDirectory() as tmp, (out / "log").open("x") as log:
        tree = sim.stage_tree(sim.data_tree(args.data), Path(tmp) / "stage")
        command = sim.command(args.exe.resolve(), tree, flags(out, seed, STARTS[seed]))
        try:
            return subprocess.run(command, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=1900).returncode
        except subprocess.TimeoutExpired:
            print("coverage timeout", file=log)
            return 124


def activity(lines, players, profiled):
    """Track gaps while a seat still has workers and a building. A dead seat cannot stall."""
    stats = {p: dict(order_gap=0, deposit_gap=0, orders=0, deposits=0, ship_ms=None, docks=0,
                     reported_fleet_retirements=0, fleet_paid_at_cap=0,
                     init_calls=0, step_calls=0, micro_calls=0, init_peak=0, step_peak=0, micro_peak=0)
             for p in players}
    last = {p: dict(orders=0, deposits=0) for p in players}
    commands = []
    for line in lines:
        if not line.startswith(("EE-AI ", "EE-GAME ")):
            continue
        _, stamp, seat, event = line.split(maxsplit=3)
        p, ms = int(seat[1:]), int(stamp)
        if p not in stats:
            continue
        item = stats[p]
        if " next.cmd " in event:
            commands.append(line)
            if " result=ok " in event + " ":
                last[p]["orders"] = ms
                item["orders"] += 1
        elif event.startswith("- deposit "):
            last[p]["deposits"] = ms
            item["deposits"] += 1
        elif event.startswith("sample "):
            fields = duel.game_log.kv(event)
            if (int(fields["result"]) or not int(fields["buildings"])
                    or int(fields["citizens"]) <= int(fields["boats"])):
                last[p] = dict(orders=ms, deposits=ms)
                continue
            for key in ("order", "deposit"):
                name = key + "_gap"
                item[name] = max(item[name], ms - last[p][key + "s"])
        elif " next.print coverage.call " in event:
            name = event.split()[3]
            fields = duel.game_log.kv(event)
            if not profiled or int(fields["budget"]) != (300000 if name == "micro" else 2000000):
                raise ValueError(f"unexpected profile at {ms} for p{p}")
            item[name + "_calls"] += 1
            item[name + "_peak"] = max(item[name + "_peak"], int(fields["used"]))
        elif " next.print classic_lua army.kill " in event and event.split()[3:5] in (
                ["army.kill", "naval"], ["army.kill", "space"]):
            item["reported_fleet_retirements"] += int(duel.game_log.kv(event)["citizens"])
        elif " next.print classic_lua fleet.paid " in event:
            item["fleet_paid_at_cap"] += int(duel.game_log.kv(event)["n"])
        elif " next.print classic_lua fleet " in event:
            fleet = duel.game_log.kv(event)
            item["docks"] = max(item["docks"], int(fleet["docks"]))
            if item["ship_ms"] is None and any(int(fleet[k]) for k in ("corvettes", "fighters", "capitals")):
                item["ship_ms"] = ms
    if profiled and any(x["init_calls"] != 1 or not x["step_calls"] or not x["micro_calls"] for x in stats.values()):
        raise ValueError("incomplete profile")
    return stats, commands


def inspect(folder, seed, start, profiled):
    """Read the actual lobby, sampled armies and game events, including every player in a team."""
    report = json.loads((folder / "report.json").read_text())
    setup = report["setup"]
    seats = list(range(1, start.players+1))
    lobby = {v["control"]: v["line"] for v in setup["lobby"]}
    choices = {177: start.size, 179: start.kind, 181: start.resources, 207: start.difficulty}
    teams = tuple(lobby[61+p] for p in seats)
    end = report["game_ms"]
    if (setup["seed"] != seed or setup["pt_rate"] != 44 or setup["cheats"] != "none"
            or setup["personality"] != "balanced" or setup["game_seconds"] != 60*start.minutes
            or any(lobby[k] != value for k, value in choices.items())
            or teams != (tuple(map(str, start.teams)) or ("-",)*start.players)
            or report["exit_code"] or report["outcome"] not in ("game-end", "time-cap")
            or (report["outcome"] == "time-cap" and not 0 <= end - start.minutes*60000 < 1000)):
        raise ValueError(f"incorrect setup or outcome in {folder}")
    head, players, samples, _, at, *_ = duel.game_log.read(folder / "game.log")
    # Time caps close the harness before the game can emit its natural end event.
    if ((at is not None and at != end) or int(head["seed"]) != seed or sorted(players) != seats or
            not 0 <= end - max(series[-1][0] for series in samples.values()) <= 30000 or
            any(players[p]["engine"] != ("classic_alt" if p == 1 else "classic_lua") or
                players[p]["civ"] == "-" or int(samples[p][0][1]["epoch"]) != start.epoch for p in seats)):
        raise ValueError(f"invalid start or game log in {folder}")
    opening = [(players[p]["civ"], players[p]["upgrades"], samples[p][0]) for p in seats]
    ticks = (folder / "ticks").read_bytes().splitlines()
    if not ticks or f" ms={end} ".encode() not in ticks[-1]:
        raise ValueError(f"incomplete recording in {folder}")
    stats, commands = activity(duel.game_log.path_lines(folder / "game.log"), seats, profiled)
    for p in seats:
        frames = [r for sample in report["samples"] for r in sample["players"] if r["index"] == p]
        row = stats[p]
        row.update(civ=players[p]["civ"], naval=max(x["naval"] for x in frames), air=max(x["air"] for x in frames),
                   army=max(x["army"] for x in frames), epoch=frames[-1]["epoch"], ticks=len(ticks),
                   outcome=report["outcome"], winners=",".join(map(str, report["winners"])), end_ms=end)
    return opening, stats, ticks, commands


def compare(folder, seed, profile=True):
    rows = []
    reference = None
    for role in ("prior", "current"):
        games = []
        for metered in ([False, True] if profile else [False]):
            path = folder / (role + ("-profile" if metered else ""))
            try:
                log = (path / "log").read_text(errors="replace")
                failure = next((s for s in log.splitlines() if "SIM next.error" in s or
                                "budget_exceeded" in s or "coverage timeout" in s), "")
                if failure:
                    raise ValueError(failure)
                game = inspect(path, seed, STARTS[seed], metered)
                if reference is None:
                    reference = game[0]
                elif game[0] != reference:
                    raise ValueError("civilizations or opening samples changed")
                games.append(game)
            except (OSError, KeyError, ValueError, IndexError) as error:
                rows.append(dict(seed=seed, role=path.name, error=str(error)))
                games.append(None)
        if not games[0]:
            continue
        matched = None
        if profile and games[1]:
            matched = games[0][2:] == games[1][2:]
        for seat, stats in games[0][1].items():
            row = dict(seed=seed, role=role, seat=seat, profile_match=matched)
            for name, value in stats.items():
                if name.endswith(("_calls", "_peak")):
                    if matched:
                        row[name] = games[1][1][seat][name]
                else:
                    row[name] = value
            rows.append(row)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", type=Path, help="prior/ and current/ from the release test")
    parser.add_argument("output", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--seeds", type=int, nargs="+", choices=STARTS, default=list(COVERAGE))
    parser.add_argument("--profile", action="store_true")
    parser.add_argument("--read", action="store_true", help="score existing games")
    args = parser.parse_args()
    args.output = args.output.resolve()
    args.sources = args.sources.resolve()
    if not args.read:
        with ThreadPoolExecutor(args.jobs) as pool:
            cases = [pool.submit(run, args, n, role, profile) for n in args.seeds
                     for role in ("prior", "current") for profile in ([False, True] if args.profile else [False])]
            for task in cases:
                if code := task.result():
                    print(f"simulator exited with code {code}", file=sys.stderr)
    rows = [r for seed in args.seeds for r in compare(args.output / str(seed), seed, args.profile)]
    print(json.dumps(rows, indent=2))
    if any("error" in r or r.get("profile_match") is False for r in rows):
        sys.exit(1)


if __name__ == "__main__":
    main()
