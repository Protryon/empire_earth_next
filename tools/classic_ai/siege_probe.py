"""Attack Classic's town with escorted Catapults and verify real attack orders and kills."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import exchange
import local_duel as duel

# Defending Spearmen and Horsemen, attacking Catapults, offset and escort.
WAVES = {"mixed": (5, 2, 3, 9, 4), "foot": (7, 0, 3, 9, 4),
         "mounted": (4, 4, 3, 9, 5), "outnumbered": (2, 2, 4, 10, 4)}
SECONDS = 180


def measure(path, guns):
    _, _, series, _ = duel.read(path)
    end = series[2].get(SECONDS // 30)
    if not end or end["epoch"] != 3:
        raise ValueError(f"expected a complete Bronze Age defense in {path}")
    targets, first, cleared = set(), None, None
    prices = exchange.prices()
    costs = {"p1": Counter(), "p2": Counter()}
    lost = riders = responses = relief = 0
    attacking = False
    for line in duel.game_log.path_lines(path):
        if not line.startswith("EE-AI "):
            continue
        _, ms, seat, event = line.split(" ", 3)
        if "next.error" in event or "budget exceeded" in event:
            raise ValueError(f"script failed in {path} at {ms}ms")
        if seat in costs and (death := exchange.DEATH.match(event)):
            exchange.charge(costs[seat], death[1], prices)
        if seat == "p1":
            if wave := re.search(r"siege.wave ids=([\d,]+)", event):
                if targets or len(wave[1].split(",")) != guns:
                    raise ValueError(f"unexpected wave in {path}")
                targets = set(wave[1].split(","))
            if assault := re.search(r"next.cmd attack n=[1-9]\d* .*first=(\d+) result=ok", event):
                attacking |= assault[1] in targets
            if done := re.search(r"siege.cleared ms=(\d+)", event):
                cleared = int(done[1])
            if "cp unit.death unit=gun_siege04_catapult " in event:
                lost += 1
        if seat == "p2":
            if trained := re.search(r"siege.relief type=\S+ sent=(\d+)", event):
                relief += int(trained[1])
            if response := re.search(r"siege.respond target=(\d+) .*cavalry=(\d+)", event):
                if response[1] not in targets:
                    raise ValueError(f"unexpected siege target {response[1]}")
                responses += 1
                riders = max(riders, int(response[2]))
            if order := re.search(r"next.cmd attack n=[1-9]\d* a=(\d+) .*result=ok", event):
                if first is None and order[1] in targets:
                    first = int(ms)
    if not attacking or len(targets) != guns or lost > guns or (cleared is not None and lost != guns):
        raise ValueError(f"inconsistent wave or death log in {path}")
    return dict(first_attack_ms=first, responses=responses, peak_cavalry=riders, reinforcements=relief,
                destroyed=lost, cleared_ms=cleared, lost_citizens=end["lost_citizens"],
                lost_army=end["lost_army"], lost_buildings=end["lost_buildings"],
                attacker_military_cost=costs["p1"]["military"], defender_military_cost=costs["p2"]["military"])


def verify(results):
    for case, row in results.items():
        if not row["responses"] or row["first_attack_ms"] is None or row["cleared_ms"] is None:
            raise ValueError(f"{case} failed to engage and clear the wave")
        if bool(row["peak_cavalry"]) != bool(WAVES[case][1]):
            raise ValueError(f"{case} used the wrong responders")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--seed", type=int, default=1627443, help="map seed, requires room east of seat two's town")
    p.add_argument("--jobs", type=int, default=1, choices=range(1, len(WAVES) + 1))
    p.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--defender", type=Path, help="overlay Classic modules for an experimental defender")
    p.add_argument("--baseline", action="store_true", help="score a control even if it fails to counter the attack")
    args = p.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    wave = (HERE / "siege_wave.lua").read_text()

    def run(case):
        out = args.out / case
        source, scripts = out / "attacker", out / "scripts"
        source.mkdir(parents=True)
        (source / "main.lua").write_text(wave.replace("WAVE", ", ".join(map(str, WAVES[case]))))
        duel.pair.prepare(scripts, source, common=args.defender, restrict_alt=True)
        trial = argparse.Namespace(seed=args.seed, seconds=SECONDS, resources="high", civ=duel.DEFAULT_CIV,
                                   opponent_civ="Byzantine Rome", exe=args.exe, data=args.data)
        duel.simulate(trial, out, scripts, start_epoch=3, test_spawn=True)
        return measure(out / "game.log", WAVES[case][2])

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        results = dict(zip(WAVES, pool.map(run, WAVES), strict=True))
    report = json.dumps(results, indent=2)
    (args.out / "siege.json").write_text(report + "\n")
    print(report)
    if not args.baseline:
        verify(results)


if __name__ == "__main__":
    main()
