"""Exercise Space Age deathmatch production. Count ships in play, never just orders."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import sim

MAPS = ("Earth", "Mars", "Small", "Large", "Satellite")
FLEET = re.compile(r"EE-AI (\d+) p([23]) next next.print classic_lua fleet "
                   r"docks=(\d+) carriers=(\d+) corvettes=(\d+) fighters=(\d+) capitals=(\d+)")


def inspect(folder, planet, seed):
    report = json.loads((folder / "report.json").read_text())
    setup = report["setup"]
    lobby = {item["control"]: item["line"] for item in setup["lobby"]}
    if (setup["seed"], lobby[179], lobby[181], lobby[183]) != (seed, "Planets " + planet, "Deathmatch", "Space Age"):
        raise ValueError(f"wrong lobby in {folder}")
    if report["exit_code"] or "SIM next.error" in (folder / "log").read_text(errors="replace"):
        raise ValueError(f"simulation or Lua error in {folder}")
    seats = {p: dict(docks=0, carriers=0, corvettes=0, fighters=0, capitals=0, first_ship_ms=None) for p in (2, 3)}
    with (folder / "trace").open(errors="replace") as trace:
        for line in trace:
            sample = FLEET.search(line)
            if not sample:
                continue
            time, player, docks, carriers, corvettes, fighters, capitals = map(int, sample.groups())
            row = seats[player]
            for k, n in zip(("docks", "carriers", "corvettes", "fighters", "capitals"),
                            (docks, carriers, corvettes, fighters, capitals)):
                row[k] = max(row[k], n)
            if capitals + corvettes + fighters and row["first_ship_ms"] is None:
                row["first_ship_ms"] = time
    return seats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--seeds", type=int, nargs="+", default=[2, 5])
    parser.add_argument("--read", action="store_true", help="evaluate an existing run")
    args = parser.parse_args()

    def run(case):
        planet, seed = case
        name = f"{planet}{seed}"
        out = args.root.resolve() / name
        if not args.read:
            out.mkdir(parents=True)
            stage = sim.prepare(args.data, "classic-space-" + name)
            flags = ["--seed", str(seed), "--ai", "2", "--map-size", "Small", "--map-type", "Planets " + planet,
                     "--lobby", "183=#14", "--lobby", "181=#4", "--engine", "classic_lua,classic_lua",
                     "--difficulty", "Hard", "--cheats", "none", "--game-seconds", "1200", "--wall-timeout", "1200",
                     "--sample-seconds", "60", "--ai-trace", "--trace", str(out / "trace"),
                     "--report", str(out / "report.json")]
            with (out / "log").open("w") as log:
                subprocess.run(sim.command(args.exe.resolve(), stage, flags), stdout=log, stderr=subprocess.STDOUT,
                               timeout=1260, check=True)
        return name, inspect(out, planet, seed)

    with ThreadPoolExecutor(args.jobs) as pool:
        games = dict(pool.map(run, [(planet, seed) for seed in args.seeds for planet in MAPS]))
    (args.root / "fleet.json").write_text(json.dumps(games, indent=2) + "\n")
    missing = [(game, p) for game, seats in games.items() for p, row in seats.items() if not row["first_ship_ms"]]
    total = 2 * len(games)
    print(f"{total - len(missing)}/{total} players fielded combat ships")
    if missing:
        sys.exit(f"No combat ships observed for {missing}")


if __name__ == "__main__":
    main()
