"""Rebuild and audit Classic cavalry pursuit tests against the pre-change controller."""
import argparse
import csv
import hashlib
import io
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cavalry_contacts as contacts

# Each patch applies to a known earlier controller. Keep the exact scripts,
# including the diagnostic lines used during the original experiments.
BASE = "e681c34f4a297df5ee340203725163b77b9c8925c694aea4f63449f86bb3d7c7"
PREVIOUS = {
    "freeRiders": "base", "ahead": "base", "aheadOpen": "ahead", "wing": "ahead",
    "outrun": "wing", "outrunDeep": "outrun", "outrunRiders": "outrun", "outrunSeen": "outrun",
    "cutOff": "base", "cutRange": "cutOff", "cutLine": "cutOff", "inside": "cutOff",
    "turnBack": "inside", "four": "cutOff", "six": "four", "cutSeen": "cutOff",
    "bare": "cutSeen", "peek": "cutSeen", "moveIn": "cutOff", "rideIn": "cutOff",
}
TRIALS = {
    "close": "freeRiders ahead wing outrun cutOff inside turnBack",
    "trailing": ("ahead aheadOpen wing outrun outrunDeep outrunRiders outrunSeen cutOff cutRange "
                 "cutLine inside turnBack four six cutSeen bare peek moveIn rideIn"),
    "paired": "outrun outrunRiders cutOff cutRange cutLine inside turnBack four six cutSeen bare peek moveIn rideIn",
    "light": "cutOff cutSeen bare peek",
}


def build(source):
    if hashlib.sha256(source).hexdigest() != BASE:
        raise ValueError("expected lib/groups.lua from e252cb0753")
    variants = {"base": source}
    with TemporaryDirectory() as path:
        for name, parent in PREVIOUS.items():
            file = Path(path)/"groups.lua"
            file.write_bytes(variants[parent])
            patch = HERE/"cavalry_trials"/(name+".patch")
            subprocess.run(["patch", "--fuzz=0", "--batch", "--quiet", file.name],
                           input=patch.read_bytes(), cwd=path, check=True)
            variants[name] = file.read_bytes()
    del variants["base"]
    return variants


def export(variants, dest):
    dest.mkdir(parents=True, exist_ok=True)
    for name, contents in variants.items():
        with (dest/(name+".lua")).open("xb") as f:
            f.write(contents)


def review(name, root, scripts):
    board = list(contacts.PANELS[name]())
    schedule = contacts.orders.schedule
    game = contacts.orders.scout.score
    base = contacts.orders.source(root/"home", schedule(board, False))
    old = game.score(root/"home", quiet=True)
    rows = []
    for policy in TRIALS[name].split():
        candidate = root/policy
        controller = scripts/(policy+".lua")
        config = contacts.orders.source(candidate, schedule(board, True), controller)
        if config != base:
            raise ValueError("different simulator, common scripts or map")
        new = game.score(candidate, quiet=True)
        result = list(contacts.orders.compare(board, old, new))
        if name in ("paired", "light"):
            contacts.check_sites(result)
        rows.extend(dict(policy=policy, **row) for row in result)
    return rows


# Four initial seats with attacks under the current pursuit rule. Then
# four other seats with siege traffic, followed by eight unselected starts.
FIRST = ((2834, 1), (2829, 2), (2830, 1), (2825, 2))
ADDITIONAL = ((2835, 2), (2831, 2), (2827, 2), (2812, 2))
FRESH = tuple((n, 1+n%2) for n in range(2840, 2848))
FIELD = dict(freeRiders=FIRST, ahead=FIRST, wing=FIRST, outrun=FIRST, cutOff=FIRST+ADDITIONAL+FRESH,
             peek=FIRST[:1])


def field(prefix, scripts):
    """Keep repeated controls paired with their specific counterfactual."""
    recovery = HERE.parent / "pilots" / "recovery"
    games, groups = [], []
    with TemporaryDirectory() as tmp:
        for name, seats in FIELD.items():
            plan, scores = (Path(tmp) / (name+s) for s in ("-inputs.csv", "-scores.csv"))
            for seed, side in seats:
                module = "classic_alt" if side == 1 else "classic_lua"
                source = Path(f"{prefix}{side}") / f"rng{name}00" / str(seed) / "scripts" / module
                if (source / "trial_groups.lua").read_bytes() != (scripts / (name+".lua")).read_bytes():
                    raise ValueError("unexpected field controller")
            plan.write_text("seed,seat,offset\n"+"".join(f"{n},{s},0\n" for n, s in seats))
            subprocess.run([sys.executable, "-IB", recovery / "copper_counterfire.py",
                            f"{prefix}1", f"{prefix}2", plan, scores, "--seconds", "12000",
                            "--baseline", "home", "--trial", name, "--modules", "lib/groups.lua"], check=True)
            with scores.open(newline="") as f:
                pairs = list(csv.DictReader(f))
            games.extend(dict(trial=name, **r) for r in pairs)
            if any(int(r["order_ms"] or 0) for r in pairs):
                out = subprocess.check_output([sys.executable, "-IB", recovery / "pursuit_orders.py",
                                               prefix, scores, "--policy", name], text=True)
                groups.extend(dict(trial=name, **r) for r in csv.DictReader(io.StringIO(out)))
    return games, groups


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--build", metavar="GROUPS", type=Path)
    action.add_argument("--list", choices=TRIALS)
    action.add_argument("--review", choices=TRIALS)
    action.add_argument("--field", type=Path, metavar="GAMES_PREFIX")
    parser.add_argument("--scripts", type=Path)
    parser.add_argument("--games", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.list:
        print(TRIALS[args.list])
    elif args.scripts is None:
        parser.error("missing --scripts")
    elif args.build:
        export(build(args.build.read_bytes()), args.scripts)
    elif args.field:
        if not args.output:
            parser.error("--field needs an output directory")
        games, groups = field(args.field, args.scripts)
        for label, rows in (("games", games), ("groups", groups)):
            contacts.orders.scout.score.csv_file(args.output / f"classic_cavalry_{label}.csv", rows)
    else:
        if not args.games or not args.output:
            parser.error("--review needs --games and --output")
        rows = review(args.review, args.games, args.scripts)
        contacts.orders.scout.score.csv_file(args.output, rows)


if __name__ == "__main__":
    main()
