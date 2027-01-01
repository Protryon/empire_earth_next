"""Exercise the real loading and landing orders across two islands."""
import argparse
import csv
from dataclasses import dataclass
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run

sim = run.sim
# A full pair of transports in each epoch.
ROSTERS = {
    "bronze": (3, "s04_bronze_transport", "gun_siege04_catapult", 12),
    "modern": (11, "s10_atomic_age_transport", "tank12_m1a1", 14),
}
FIELDS = "ms peak first last reported delivered left other aboard lost".split()


@dataclass(frozen=True)
class Crossing:
    seed: int
    roster: str
    method: str
    seconds: int
    range_trial = guard_upgrades = gun_levels = False

    @property
    def epoch(self):
        return ROSTERS[self.roster][0]

    def settings(self):
        _, ship, unit, n = ROSTERS[self.roster]
        return dict(method=self.method, transport=ship, passenger=unit, n=n, hulls=2,
                    deadline=(self.seconds - 3) * 1000)


def score(case, trace):
    if "next.error" in trace:
        raise ValueError("script failure")
    prefix = dict(seed=case.seed, roster=case.roster, method=case.method, n=case.settings()["n"])
    lines = [s.partition("next.print landing.")[2].partition(" |")[0]
             for s in trace.splitlines() if "next.print landing." in s]
    if lines == ["skip no_pair"]:
        return dict(prefix, result="no_pair")
    if len(lines) != 1 or not lines[0].startswith("finish "):
        raise ValueError("missing or ambiguous outcome")
    values = dict(pair.split("=") for pair in lines[0].split()[1:])
    row = dict(prefix, result=values["result"], **{k: int(values[k]) for k in FIELDS})
    if sum(row[x] for x in ("delivered", "left", "other", "aboard", "lost")) != row["n"]:
        raise ValueError("passenger total changed")
    return row


def island_games(out, data, exe, cases, controller):
    # Keep the unmodified island map, rules, fog and movement simulation.
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    controller = {**controller, "island_site.lua": (HERE / "island_site.lua").read_bytes()}
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="landing-") as temp:
        work = Path(temp).resolve()
        stage = sim.stage_tree(sim.data_tree(data), work / "stage")
        for start in range(0, len(cases), 48):
            games = cases[start:start+48]
            scripts = work / f"scripts-{start}"
            run.manifest(scripts, games, controller)
            env = {k: v for k, v in run.duel.copper.game_env(scripts).items() if not k.startswith("EE_AI_")}
            env.update(EE_AI_SCRIPTS=str(scripts), EE_AI_TEST_SPAWN="1")
            with sim.Batch(stage, exe=exe.resolve(), log=out / f"startup-{start}") as batch:
                for i, case in enumerate(games):
                    dest = out / f"{case.seed}-{case.roster}-{case.method}"
                    dest.mkdir()
                    flags = run.flags(case, f"match{i}", case.seconds, dest, terrain="Large Islands")
                    result = batch.play(flags, err=dest / "log", env=env, timeout=120)
                    if result["rc"] or not result["report"] or "next.error" in (dest / "log").read_text(errors="replace"):
                        raise RuntimeError(f"failed crossing, see {dest}")
                    yield case, (dest / "trace").read_text(errors="replace")


def trials(out, data, exe, cases):
    controller = {"engagement.lua": (HERE / "landings.lua").read_bytes()}
    for case, trace in island_games(out, data, exe, cases, controller):
        yield score(case, trace)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--exe", type=Path, default=sim.DEFAULT_EXE)
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--seeds", type=int, nargs="+", default=[3501, 3506, 3516])
    p.add_argument("--rosters", nargs="+", choices=ROSTERS, default=list(ROSTERS))
    p.add_argument("--heads", action="store_true", help="also run the previous head-count allocation")
    p.add_argument("--seconds", type=int, default=480)
    args = p.parse_args()
    if args.seconds < 10 or len(set(args.seeds)) != len(args.seeds) or len(set(args.rosters)) != len(args.rosters):
        p.error("use distinct seeds and rosters, and allow at least ten seconds")
    methods = ["heads", "manifest"] if args.heads else ["manifest"]
    cases = [Crossing(seed, roster, method, args.seconds)
             for seed in args.seeds for roster in args.rosters for method in methods]
    out = args.out.resolve()
    out.mkdir(parents=True)
    with (out / "crossings.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, ["seed", "roster", "method", "n", "result", *FIELDS])
        writer.writeheader()
        for row in trials(out, args.data, args.exe, cases):
            writer.writerow(row)
            stream.flush()
            print(row["seed"], row["roster"], row["method"], row["result"], row.get("delivered", "-"), flush=True)


if __name__ == "__main__":
    main()
