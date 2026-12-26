"""Play Classic in the local seat on a two-player map and compare EE-GAME samples.

The default civilization buys Expansionism and all six melee spear upgrades.
Only the selected seat sees the optional candidate scripts. Income is cumulative
credited income for the two players. A reference supplies two additional series.
"""
import argparse
import csv
from itertools import zip_longest
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import copper
import game_log
import pair
import sim

RESOURCES = ("food", "wood", "stone", "gold", "iron")
STARTING_STOCK = {"low": (500, 400, 630, 0, 0), "high": (800, 750, 800, 100, 100)}
ENGINES = ("classic_alt", "classic_lua")
DEFAULT_CIV = HERE / "pilots/expansion_spears.civ"
PLAIN_CIV = HERE / "pilots/spears.civ"
SPEAR_BONUSES = {
    f"infantry_spear_melee.{bonus}" for bonus in ("attack", "hit_points", "armor", "speed", "build_time", "cost")
}
SPEARS = {"special_powers.expansionism"} | SPEAR_BONUSES


def add_civilization(parser):
    parser.add_argument("--resources", choices=STARTING_STOCK, default="low",
                        help="Standard starting resources (default: low)")
    choice = parser.add_mutually_exclusive_group()
    choice.add_argument("--civ", type=Path, default=DEFAULT_CIV,
                        help="local civilization file (default: Expansionism and six spear bonuses)")
    choice.add_argument("--random-civ", dest="civ", action="store_const", const=None,
                        help="let Classic draw a premade local civilization as it would for a regular opponent")


def add_candidate_seat(parser):
    parser.add_argument("--candidate-seat", type=int, choices=(1, 2), default=1,
                        help="install the candidate in the local (1) or opposing (2) seat")


def add_incumbent(parser):
    parser.add_argument("--incumbent", type=Path,
                        help="baseline Classic modules for both seats before applying any seat-specific overlay")


def add_player_limits(parser):
    parser.add_argument("--local-player-limits", action="store_true",
                        help="give only the local AI normal fog and require real citizens for garrison upgrades")


def check_player_limits(path):
    for line in game_log.path_lines(path):
        if line.startswith("EE-AI ") and " p1 cp start " in line:
            if "sees_all=1" in line or "fills_garrison=1" in line:
                raise ValueError("local player limits were not applied")
            return
    raise ValueError("missing local AI settings")


def timeline(samples, *, first=0):
    """Income and deaths are increments. Everything else describes the sampled instant."""
    income, losses = [0] * 5, [0] * 3
    rows = {}
    working_ms = 0
    for ms, sample in samples:
        index = ms // 30000
        if index != first + len(rows):
            raise ValueError(f"missing or repeated 30-second sample at {ms} ms")
        income = list(map(sum, zip(income, game_log.five(sample["got"]), strict=True)))
        losses = list(map(sum, zip(losses, game_log.five(sample["lost"]), strict=True)))
        stock = game_log.five(sample["stock"])
        row = dict(ms=ms, gathered=sum(income), **dict(zip(RESOURCES, income)))
        row.update(stock=sum(stock), **dict(zip(("stock_" + r for r in RESOURCES), stock, strict=True)),
                   workers=int(sample["citizens"]) - int(sample["boats"]),
                   working=sum(game_log.five(sample["gather"])),
                   lost_citizens=losses[0], lost_army=losses[1], lost_buildings=losses[2])
        for key in ("epoch", "boats", "idle", "army", "strength", "towers", "buildings", "value", "result"):
            row[key] = int(sample[key])
        row["economy"] = row["value"] + row["stock"]
        row.update(zip(("gather_" + r for r in RESOURCES), game_log.five(sample["gather"]), strict=True))
        # Approximate time on gathering orders from the two ends of each
        # interval. Keep simulation timestamps, including a short first tick.
        if rows:
            prev = rows[index - 1]
            working_ms += (row["working"] + prev["working"]) * (ms - prev["ms"]) / 2
        minutes = working_ms / 60000
        row["gatherer_minutes"] = round(minutes, 3)
        row["income_per_gatherer_minute"] = round(row["gathered"] / minutes, 3) if minutes else None
        rows[index] = row
    if not rows:
        raise ValueError("no samples")
    return rows


def initial(row):
    return tuple(row["stock_" + r] for r in RESOURCES)


def read(path, *, resumed=False, fields=None):
    head, players, samples, epochs, end, *_ = game_log.read(path, fields=fields)
    if set(players) != {1, 2} or head["local"] != "1":
        raise ValueError(f"expected two players with local seat 1 in {path}")
    for i in players:
        # Game over can add one partial interval immediately before the end marker.
        if (len(samples[i]) >= 2 and samples[i][-1][0] == end
                and samples[i][-1][0] // 30000 == samples[i][-2][0] // 30000):
            samples[i].pop()
    if [ms for ms, _ in samples[1]] != [ms for ms, _ in samples[2]]:
        raise ValueError(f"unequal seat sample times in {path}")
    first = samples[1][0][0] // 30000 if resumed and samples[1] else 0
    return head, players, {i: timeline(samples[i], first=first) for i in players}, epochs


def opening(path):
    """Look for the original capital and the first scan of the opponent's resource sites."""
    town = sites = None
    for line in game_log.path_lines(path):
        if line.startswith("EE-GAME "):
            if int(line.split()[1]) > 300000:
                break
            if not town and " p1 order " in line:
                m = re.search(r":b_capitol:p1@(\d+,\d+)", line)
                if m:
                    town = m[1]
        if not sites and " p2 next next.sites " in line:
            sites = line.partition(" next.sites ")[2].partition(" |")[0].strip()
        if town and sites:
            break
    return town, sites


def compare(out, reference=None):
    head, players, samples, epochs = read(out / "game.log")
    table = {"local": samples[1], "opponent": samples[2]}
    meta = {"map": head, "local_civ": players[1]["civ"], "local_epochs": epochs[1], "enemy_epochs": epochs[2],
            "upgrades": players[1].get("upgrades"), "enemy_civ": players[2]["civ"],
            "enemy_upgrades": players[2].get("upgrades")}
    towns = dict(re.findall(r"^TOWN (\d+) .*?hull=(\d+,\d+)", (out / "opening").read_text(), re.M))
    if set(towns) != {"1", "2"}:
        raise ValueError("expected both starting towns")
    meta["towns"] = towns
    if reference:
        expected, others, recorded, times = read(reference)
        keys = ("seed", "map", "difficulty", "size", "players", "local")
        if any(head[k] != expected[k] for k in keys):
            raise ValueError("reference and trial map settings differ")
        for i in (1, 2):
            if initial(recorded[i][0]) != initial(samples[i][0]):
                raise ValueError(f"p{i} starting stock differs")
            if recorded[i][0]["ms"] != samples[i][0]["ms"]:
                raise ValueError(f"p{i} opening tick differs")
        for key in ("engine", "cheats", "personality"):
            if others[2][key] != players[2][key]:
                raise ValueError(f"opponent {key} differs")
        for i in (1, 2):
            required = others[i].get("upgrades", "-")
            if required != "-" and set(required.split(",")) != set(players[i].get("upgrades", "-").split(",")):
                raise ValueError(f"p{i} upgrades differ from reference")
        town, sites = opening(reference)
        if town and towns["1"] != town:
            raise ValueError("local starting town differs")
        if sites and opening(out / "game.log")[1] != sites:
            raise ValueError("opponent starting resource sites differ")
        table["reference"], table["reference_opponent"] = recorded[1], recorded[2]
        meta.update(reference_epochs=times[1], reference_enemy_civ=others[2]["civ"],
                    same_enemy_civ=others[2]["civ"] == players[2]["civ"],
                    checked_capital=bool(town), checked_sites=bool(sites),
                    checked_upgrades=others[1].get("upgrades", "-") != "-",
                    checked_enemy_upgrades=others[2].get("upgrades", "-") != "-")
    last = min(max(rows) for rows in table.values())
    meta["last_seconds"] = last * 30
    with (out / "economy.csv").open("w", newline="") as f:
        writer = csv.DictWriter(f, ("seconds", "seat", *samples[1][0]), lineterminator="\n")
        writer.writeheader()
        for index in range(last + 1):
            for label, rows in table.items():
                writer.writerow(dict(seconds=index * 30, seat=label, **rows[index]))
    copper.write(out / "economy.json", meta)
    print(json.dumps(meta))
    for index in sorted({last, *range(20, last + 1, 20)}):
        row = samples[1][index]
        delta = row["gathered"] - table["reference"][index]["gathered"] if reference else None
        print(f"{index * 30:4d}s collected={row['gathered']} delta={delta} workers={row['workers']} "
              f"lost={row['lost_citizens']} army={row['army']} stock={row['stock']} strength={row['strength']}")
    return meta


def simulate(args, out, scripts, *, checkpoints=(), load=None, start_epoch=None, test_spawn=False):
    preset = getattr(args, "resources", "low")
    flags = ["--seed", str(args.seed), "--ai", "1", "--map-size", "Small", "--map-type", "Continental",
             "--difficulty", "Medium", "--lobby", f"181=Standard - {preset.title()}", "--pt-rate", "44",
             "--cheats", "none", "--personality", "balanced", "--engine", ENGINES[1],
             "--game-seconds", str(args.seconds), "--wall-timeout", "1800", "--sample-seconds", "30",
             "--ai-trace", "--trace", str(out / "trace"), "--game-log", str(out / "game.log"),
             "--report", str(out / "report.json"), "--checksum-trace", str(out / "ticks")]
    if load:
        flags += ["--load-save", str(load)]
    else:
        flags += ["--local-ai", ENGINES[0], "--dump-at", f"1000={out / 'opening'}"]
        if start_epoch is not None:
            flags += ["--lobby", f"183=#{start_epoch}"]
        if args.civ is not None:
            flags += ["--local-civ", str(args.civ.resolve())]
        if args.opponent_civ:
            flags += ["--opponent-civ", args.opponent_civ]
        for ms, save in checkpoints:
            flags += ["--save-at", f"{ms}={save}"]
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="local-") as tmp, (out / "log").open("w") as log:
        stage = sim.stage_tree(sim.data_tree(args.data), Path(tmp) / "stage")
        env = copper.game_env(scripts)
        if test_spawn:
            env["EE_AI_TEST_SPAWN"] = "1"
        subprocess.run(sim.command(args.exe.resolve(), stage, flags), env=env,
                       stdout=log, stderr=subprocess.STDOUT, check=True, timeout=1900)
    return copper.read_result(out)


def checkpoint_record(src, control, save, at, ticks):
    return dict(at_ms=at, ticks=ticks, save=copper.digest(save), config=copper.digest(src / "config.json"),
                scripts=pair.fingerprint(src / "scripts"), manifest=copper.digest(src / "scripts/ais.json"),
                game_log=copper.digest(control / "game.log"))


def verify_load(src, out, at):
    """Check restored scripts and every recorded player event, even in a changed trial."""
    copper.check_load(src, out, at, seats=(1, 2), engines=ENGINES)
    with (out / "game.log").open("rb") as log, (out / "trace").open("rb") as trace:
        verify_player_events(log, trace, resumed=True)


def verify_checkpoints(args, src, report, checkpoints):
    log = (src / "log").read_text(errors="replace")
    for index, (requested, save) in enumerate(checkpoints):
        # The save occurs at a tick boundary, usually after the requested millisecond.
        stamp = re.search(rf"SAVE {index} requested at game ms (\d+) ", log)
        if not stamp or int(stamp[1]) < requested or not save.is_file():
            raise ValueError(f"missing checkpoint at {requested} ms")
        at = int(stamp[1])
        out = src / f"resume-{requested}"
        out.mkdir()
        resumed = simulate(args, out, src / "scripts", load=save)
        verify_load(src, out, at)
        ticks = copper.compare(src, out)
        for key in ("game_ms", "outcome", "winners"):
            if resumed[key] != report[key]:
                raise ValueError(f"replay {out} changed {key}")
        copper.write(out / "verified.json", checkpoint_record(src, out, save, at, ticks))
        print(f"checkpoint {at}ms matched {ticks} ticks through {report['game_ms']}ms")


def reuse_game(out, config, previous):
    """Copy a completed match with the same inputs and regenerate its measurements."""
    files = ("game.log", "log", "opening", "report.json", "ticks", "trace")
    for folder in previous:
        if not (folder / "economy.json").is_file() or not all((folder / f).is_file() for f in files):
            continue
        if json.loads((folder / "config.json").read_text()) != config:
            continue
        old, new = folder / "scripts", out / "scripts"
        if any((old / f).read_bytes() != (new / f).read_bytes() for f in ("ais.json", "sources.json")):
            continue
        if pair.fingerprint(old) != pair.fingerprint(new):
            continue
        report = copper.read_result(folder)
        if report["outcome"] == "time-cap":
            if not 0 <= report["game_ms"] - config["seconds"] * 1000 < 1000:
                raise ValueError(f"unexpected time cap in {folder}")
        elif report["outcome"] != "game-end":
            raise ValueError(f"unexpected outcome in {folder}")
        for f in files:
            shutil.copyfile(folder / f, out / f)
        print(f"Reused {folder} for {out}", flush=True)
        return report
    return None


def verify_player_events(log, trace, *, resumed=False):
    """Check both independent recordings before accepting a Classic match."""
    event = re.compile(rb"EE-AI [0-9]+ p([12]) ")
    loaded = re.compile(rb"EE-AI 0 p[12] next next\.load ")

    def events(stream, *, loading=False):
        for line in stream:
            line = line.removeprefix(b"debugstring ")
            match = event.match(line)
            if match:
                # Script restoration precedes the first physics tick. check_load
                # verifies these trace-only records against the saved AI memory.
                if loading and loaded.match(line):
                    continue
                loading = False
                yield match[1], line.rstrip(b"\r\n")

    # Writes can fail in the middle of a long game and then resume.
    # A final sample and a successful process exit do not prove completeness.
    seen = set()
    for i, (a, b) in enumerate(zip_longest(events(log), events(trace, loading=resumed)), 1):
        if a != b:
            raise ValueError(f"game log and trace disagree at player event {i}")
        seen.add(a[0])
    # A checkpoint near the end can stop before either controller's next turn.
    if not resumed and len(seen) != 2:
        raise ValueError("expected player events for both Classic controllers")


def play(args, *, common=None, verify_at=(), reuse=()):
    out = args.out.resolve()
    out.mkdir(parents=True)
    scripts = out / "scripts"
    seat = getattr(args, "candidate_seat", 1)
    pair.prepare(scripts, args.candidate, candidate_engine=ENGINES[seat - 1], common=common,
                 restrict_alt=args.local_player_limits)
    config = copper.configuration(args.exe, args.data, args.seconds, [args.seed])
    if seat != 1:
        config["candidate_seat"] = seat
    preset = getattr(args, "resources", "low")
    if preset != "low":
        config["resources"] = preset
    config.update(candidate=pair.fingerprint(args.candidate), civ=copper.digest(args.civ) if args.civ else None,
                  opponent_civ=args.opponent_civ, local_player_limits=args.local_player_limits)
    if common is not None:
        config["common"] = pair.fingerprint(common)
    checkpoints = [(ms, out / f"checkpoint-{ms}.sav") for ms in verify_at]
    if checkpoints:
        config["verify_at_ms"] = verify_at
    copper.write(out / "config.json", config)
    report = None if checkpoints else reuse_game(out, config, reuse)
    if report is None:
        report = simulate(args, out, scripts, checkpoints=checkpoints)
    with (out / "game.log").open("rb") as log, (out / "trace").open("rb") as trace:
        verify_player_events(log, trace)
    if args.local_player_limits:
        check_player_limits(out / "game.log")
    head, players, samples, _ = read(out / "game.log")
    if int(head["seed"]) != args.seed or int(head["difficulty"]) != 1 or int(head["size"]) != 1:
        raise ValueError("unexpected game setup")
    for seat, expected in enumerate(ENGINES, 1):
        p = players[seat]
        if (p["kind"], p["engine"], p["cheats"], p["personality"]) != ("computer", expected, "none", "balanced"):
            raise ValueError(f"unexpected p{seat} controller {p}")
        if initial(samples[seat][0]) != STARTING_STOCK[preset]:
            raise ValueError("unexpected resource preset")
    if not players[1].get("upgrades", "").strip("-"):
        raise ValueError("no civilization upgrades recorded")
    expected = {DEFAULT_CIV: SPEARS, PLAIN_CIV: SPEAR_BONUSES}.get(args.civ.resolve()) if args.civ else None
    if expected and set(players[1]["upgrades"].split(",")) != expected:
        raise ValueError(f"unexpected upgrades {players[1]['upgrades']}")
    if report["game_ms"] < 30000 or not (out / "opening").is_file():
        raise ValueError(f"game stopped during setup at {report['game_ms']}ms")
    print(f"duration {report['game_ms']}ms")
    meta = compare(out, args.reference)
    if args.reference and not meta["same_enemy_civ"]:
        raise ValueError(f"opponent drew {meta['enemy_civ']} instead of {meta['reference_enemy_civ']}, "
                         "use --opponent-civ with the premade file name")
    if checkpoints:
        verify_checkpoints(args, out, report, checkpoints)
    return meta


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--seconds", type=int, default=1800)
    add_civilization(parser)
    parser.add_argument("--opponent-civ", help="premade opponent by file stem, e.g. 'Byzantine Rome'")
    parser.add_argument("--candidate", type=Path)
    add_incumbent(parser)
    add_candidate_seat(parser)
    add_player_limits(parser)
    parser.add_argument("--reference", type=Path, help="compare to a two-player playtest log on the same map")
    parser.add_argument("--verify-save-at-ms", type=int, nargs="+", default=[], metavar="MS",
                        help="save at these game times, reload each and verify the remaining simulation ticks")
    args = parser.parse_args()
    if args.candidate_seat != 1 and args.candidate is None:
        parser.error("--candidate-seat 2 requires --candidate")
    if args.seconds < 30:
        parser.error("choose at least 30 seconds")
    times = args.verify_save_at_ms
    if times != sorted(set(times)) or any(ms <= 0 or ms >= args.seconds * 1000 for ms in times):
        parser.error("use increasing checkpoint times between the start and the game cap")
    play(args, common=args.incumbent, verify_at=times)


if __name__ == "__main__":
    main()
