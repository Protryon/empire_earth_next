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


def measure(path, guns, warmup_seconds=0):
    _, _, series, _ = duel.read(path)
    start = series[2].get(warmup_seconds // 30) if warmup_seconds else {}
    end = series[2].get((warmup_seconds + SECONDS) // 30)
    if not end or end["epoch"] != 3 or start is None or start.get("epoch", 3) != 3:
        raise ValueError(f"expected a complete Bronze Age defense in {path}")
    targets, first, cleared, formation = set(), None, None, None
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
        if seat == "p1" and (plan := re.search(r"siege\.formation dx=(-?\d+) dy=(-?\d+) side=(-?\d+)", event)):
            dx, dy, side = map(int, plan.groups())
            if formation or abs(dx) + abs(dy) != 1 or abs(side) != 1:
                raise ValueError(f"invalid siege formation in {path}")
            formation = dict(dx=dx, dy=dy, side=side)
        if start and int(ms) <= start["ms"]:
            continue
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
    if not formation:
        raise ValueError(f"missing terrain-checked siege formation in {path}")
    if not attacking or len(targets) != guns or lost > guns or (cleared is not None and lost != guns):
        raise ValueError(f"inconsistent wave or death log in {path}")
    result = dict(first_attack_ms=first, responses=responses, peak_cavalry=riders, reinforcements=relief,
                  destroyed=lost, cleared_ms=cleared)
    for key in ("lost_citizens", "lost_army", "lost_buildings"):
        result[key] = end[key] - start.get(key, 0)
    result.update(attacker_military_cost=costs["p1"]["military"], defender_military_cost=costs["p2"]["military"])
    result.update(formation)
    if start:
        result.update(warmup_seconds=warmup_seconds, starting_workers=start["workers"],
                      starting_army=start["army"], starting_towers=start["towers"])
    return result


def verify(results, *, warmup=False):
    for case, row in results.items():
        if not row["responses"] or row["first_attack_ms"] is None or row["cleared_ms"] is None:
            raise ValueError(f"{case} failed to engage and clear the wave")
        # A developed town can already have trained mounted troops in the foot case.
        if not warmup and bool(row["peak_cavalry"]) != bool(WAVES[case][1]):
            raise ValueError(f"{case} used the wrong responders")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--seed", type=int, default=1627443, help="map seed, requires room for a land attack")
    p.add_argument("--jobs", type=int, default=1, choices=range(1, len(WAVES) + 1))
    p.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--defender", type=Path, help="overlay Classic modules for an experimental defender")
    p.add_argument("--warmup-seconds", type=int, default=0,
                   help="let the town develop before the three-minute test, in 30-second increments")
    p.add_argument("--baseline", action="store_true", help="score a control even if it fails to counter the attack")
    args = p.parse_args()
    if args.warmup_seconds < 0 or args.warmup_seconds % 30:
        p.error("--warmup-seconds must be a nonnegative multiple of 30")
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    wave = (HERE / "siege_wave.lua").read_text().replace("DEPLOY_MS", str((args.warmup_seconds + 20) * 1000))

    def run(case):
        out = args.out / case
        source, scripts = out / "attacker", out / "scripts"
        source.mkdir(parents=True)
        (source / "main.lua").write_text(wave.replace("WAVE", ", ".join(map(str, WAVES[case]))))
        duel.pair.prepare(scripts, source, common=args.defender, restrict_alt=True)
        trial = argparse.Namespace(seed=args.seed, seconds=SECONDS + args.warmup_seconds,
                                   resources="high", civ=duel.DEFAULT_CIV,
                                   opponent_civ="Byzantine Rome", exe=args.exe, data=args.data)
        duel.simulate(trial, out, scripts, start_epoch=3, test_spawn=True)
        return measure(out / "game.log", WAVES[case][2], args.warmup_seconds)

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        results = dict(zip(WAVES, pool.map(run, WAVES), strict=True))
    report = json.dumps(results, indent=2)
    (args.out / "siege.json").write_text(report + "\n")
    print(report)
    if not args.baseline:
        verify(results, warmup=bool(args.warmup_seconds))


if __name__ == "__main__":
    main()
