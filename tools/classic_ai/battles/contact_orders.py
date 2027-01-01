"""Compare pursuit orders on the same recorded marches with all purchases held fixed."""
import argparse
import csv
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import columns
import sighted_escorts as scout

PILOT = {2808, 2812, 2813, 2821}
MEASURES = ("start", "defense", "men", "guns", "guards", "walls", "lost", "guards_lost", "guns_lost",
            "tower_to_escort", "tower_to_gun", "guards_to_gun", "towers_down", "walls_down", "rear_kill",
            "gun_to_tower", "gun_to_wall", "gun_to_rear", "gun_to_guard", "rear_damage",
            "own_cost", "guards_cost", "structures_cost", "military_net", "total_net")


def contacts(rows, pilot):
    """Recreate the contact sites, taking out the hypothetical additional escort."""
    for m, b in scout.schedule(rows):
        if m["arm"] != "spear" or (m["seed"] in PILOT) != pilot:
            continue
        label = f"contact{m['seed']}_{m['owner']}_{m['group']}"
        meta = {k: m[k] for k in ("seed", "owner", "group", "era")}
        yield meta, replace(b, label=label, attack=b.attack[:m["units"]], footprint=())


def wall_pair(index, epoch, troops):
    """Hold terrain, approach and every unit slot fixed when adding a wall."""
    _, _, rider, shot, line, tower, wall = columns.SITES[epoch]
    s = scout.s
    # A second rank would stand further back at the walled site.
    guards = (s.BARRACKS,) + (rider,)*4 + (line,)*4 + (shot,)*4
    for side in (1, 2):
        pair = [s.Battle(f"paired{index}w{n}", 2459, troops, (tower, tower)+(wall,)*n+guards,
                         response="hunt", gap=18, width=12, facing=1, seat=side, start_epoch=epoch)
                for n in (0, 9)]
        if list(pair[0].slots()) != [slot for slot in pair[1].slots() if slot[1] != wall]:
            raise ValueError("wall displaced a soldier")
        tiles = tuple(sorted({(x, y) for _, _, x, y in pair[1].slots()}))
        for b in pair:
            yield replace(b, footprint=tiles)


def strongholds(rows, paired=False):
    """Use the roster as it was at departure, with two approaches or a matched wall pair."""
    seen = set()
    for i, row in enumerate(rows):
        key = tuple(int(row[k]) for k in ("seed", "seat", "offset", "group"))
        if key in seen:
            raise ValueError("duplicate column")
        seen.add(key)
        meta = dict(seed=key[0], owner=key[1], group=key[3], era=int(row["epoch"]))
        cases = [b for b in columns.play(row, (2001, 2003)) if b.label == "actual"]
        if paired:
            for b in wall_pair(i, meta["era"], cases[0].attack):
                yield meta, b
        else:
            for b in cases:
                yield meta, replace(b, label=f"walltest{i}")


def panel(name, directory):
    wall = name in ("wall", "paired")
    path = directory / ("classic_tower_rosters.csv" if wall else "classic_guard_sightings.csv")
    with path.open(newline="") as f:
        rows = csv.DictReader(f)
        entries = list(strongholds(rows, paired=name == "paired") if wall else contacts(rows, name == "pilot"))
    if not entries or any(b.order != "classic" or b.response != "hunt" for _, b in entries):
        raise ValueError("expected Classic attack and anti-siege response")
    return entries


def schedule(entries, trial, *, order="groups"):
    if order not in ("groups", "pilot"):
        raise ValueError("expected a group or siege controller")
    return [replace(b, order=order) if trial else b for _, b in entries]


def source(root, cases, controller=None, *, seconds=420):
    config = json.loads((root/"setup.json").read_text())
    actual = [scout.s.Battle.read(row) for row in json.loads((root/"cases.json").read_text())]
    if not cases or config["seconds"] != seconds or actual != cases:
        raise ValueError("different deployment or combat window")
    expected = {"classic": None, "groups": "trial_groups.lua", "pilot": "trial_siege.lua"}
    order = cases[0].order
    if order not in expected or any(case.order != order for case in cases):
        raise ValueError("different controllers in one deployment")
    name = expected[order]
    if (name is None) != (controller is None):
        raise ValueError("missing or unexpected controller")
    for file in ("trial_groups.lua", "trial_siege.lua", "trial_militia.lua", "trial_guard_siege.lua"):
        if file != name and (file in config["harness"] or (root/file).exists()):
            raise ValueError("unexpected pilot in comparison")
    if name:
        code = controller.read_bytes()
        if (config["harness"].pop(name, None) != hashlib.sha256(code).hexdigest()
                or (root/name).read_bytes() != code):
            raise ValueError("unexpected group orders" if order == "groups" else "unexpected siege orders")
    config.pop("jobs", None)
    return config


def compare(entries, base, trial):
    open_site = None
    for (meta, battle), a, b in zip(entries, base, trial, strict=True):
        if any(a[k] != b[k] for k in ("site", "attacking", "defending", "start", "defense", "epoch", "seat")):
            raise ValueError("unmatched position or army")
        if battle.label.startswith("paired"):
            if battle.label.endswith("w0"):
                open_site = a["site"]
            elif a["site"] != open_site:
                raise ValueError("wall displaced the battle site")
            else:
                open_site = None
        yield dict(meta, layout=battle.seed, side=battle.seat, site=a["site"],
                   **{k: a[k] for k in MEASURES}, **{"new_"+k: b[k] for k in MEASURES})


def report(entries, control, trial, controller, seconds=420, *, order="groups"):
    old = source(control, schedule(entries, False), seconds=seconds)
    new = source(trial, schedule(entries, True, order=order), controller, seconds=seconds)
    if old != new:
        raise ValueError("different simulators, scripts or maps")
    scores = [scout.score.score(d, quiet=True) for d in (control, trial)]
    return list(compare(entries, *scores))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("panel", choices=("pilot", "later", "wall", "paired"))
    p.add_argument("output", type=Path)
    p.add_argument("--data", type=Path, default=Path("docs/Ai/results"))
    p.add_argument("--seconds", type=int, choices=(420, 600), default=420)
    options = p.add_mutually_exclusive_group()
    options.add_argument("--trial", action="store_true")
    options.add_argument("--report", nargs=3, type=Path, metavar=("CONTROL", "TRIAL", "GROUPS"))
    args = p.parse_args()
    entries = panel(args.panel, args.data)
    if args.report:
        scout.score.csv_file(args.output, report(entries, *args.report, seconds=args.seconds))
    else:
        cases = schedule(entries, args.trial)
        args.output.write_text(json.dumps([b.record() for b in cases], indent=2)+"\n")


if __name__ == "__main__":
    main()
