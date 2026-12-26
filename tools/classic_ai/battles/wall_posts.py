"""Replay matched Classic wall defenses with different release rules for the second rank."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scenarios as s
import score

MODES = ("hold", "delay", "range", "front")
FOLLOW = ("front", "release", "next")
CALL = "function M.counter_siege(view, memory)\n"
TEST = "if u and not u.inside and (u.attack or 0) > 0 and (u.speed or 0) > 0"
TROOPS = (
    ("bow", s.PIKE, s.BOW, s.WALL, s.TOWER, s.GUN),
    ("long", s.PIKEMAN, s.LONGBOW, s.WALLS[1], s.TOWERS[1], s.TREBUCHET),
    ("cross", s.PIKE, "arch05_cross_bow", s.WALL, s.TOWER, s.GUN),
)


def scenarios():
    for tag, foot, shot, wall, tower, gun in TROOPS:
        for n in (0, 4):
            for q in (0, 2):
                attack = (gun,)*n + (foot,)*26
                defense = (tower,)*q + (s.BARRACKS,) + (wall,)*11 + (foot,)*9 + (shot,)*9
                for seed, gap, facing in ((2311, 16, 1), (2341, 14, -1)):
                    for seat in (1, 2):
                        for mode in ("hunt", "trial"):
                            yield s.Battle(f"{tag}{n}t{q}", seed, attack, defense, response=mode,
                                           seat=seat, gap=gap, width=9, facing=facing)


def follow_up():
    line = (s.PIKEMAN,)*26
    siege = (s.TREBUCHET,)*4 + line
    for label, attack, towers in (
        ("line", line, 0), ("siege", siege, 0), ("mounted", (s.KNIGHT,)*13, 0),
        ("mixed", (s.PIKEMAN,)*16+(s.LONGBOW,)*6, 0), ("outside", siege, 2),
    ):
        defense = (s.TOWERS[1],)*towers + (s.BARRACKS,) + (s.WALLS[1],)*11 + (s.PIKEMAN,)*9 + (s.LONGBOW,)*9
        for seed, gap, facing in ((2593, 12, -1), (2681, 18, 1), (2741, 20, -1)):
            for seat in (1, 2):
                for mode in ("hunt", "trial"):
                    yield s.Battle(label, seed, attack, defense, response=mode,
                                   seat=seat, gap=gap, width=9, facing=facing)


def controller(mode):
    source = (HERE.parents[2] / "data/ai/classic_lua/militia.lua").read_text()
    score.require(mode in MODES + FOLLOW and source.count(CALL) == 1, "unknown release or militia entry point")
    head, tail = source.split(CALL)
    score.require(tail.count(TEST) == 1, "unexpected militia selection")
    # Select a single release rule in the fixture before the run. Keep held shooters
    # out of both the town pursuit order and the regular group movement pass.
    lines, include = [], True
    for line in (HERE / "wall_posts.lua.in").read_text().splitlines(keepends=True):
        if line.startswith("-- @"):
            section = line[4:].split()
            score.require(section and set(section) <= {*MODES[1:], *FOLLOW, "end"}, "unknown release rule")
            include = mode in section or "end" in section
        elif include:
            lines.append(line)
    tail = tail.replace(TEST, "if not memory.rear[id] and " + TEST[3:])
    return (head + "".join(lines) + "\n" + CALL + "    post_archers(view, memory)\n" + tail).encode()


def observations(trace, battle, row):
    """A hit gives the victim's tile. Avoid inferring a launch tile from it."""
    side = f"p{3-battle.seat}"
    x, y, dx, dy = map(int, row["site"].split(","))
    archers, shooters = set(), set()
    damage, outside, early = 0, 0, 0
    held, released, first = 0, 0, None
    for line in trace:
        event = line.partition("EE-AI ")[2].partition(" |")[0]
        tokens = event.split()
        if len(tokens) < 3 or not tokens[0].isdecimal() or tokens[1] != side:
            continue
        t = int(tokens[0])
        if "battle.unit " in event:
            unit = score.fields(event)
            if unit["type"].startswith("arch"):
                archers.add(unit["id"])
        elif "wall.posts held=" in event:
            f = score.fields(event)
            score.require(not held and int(f["walls"]) == 11 and int(f["held"]) == 9,
                          "unexpected archer deployment")
            held = 9
        elif "wall.posts released=" in event:
            n = int(score.fields(event)["released"])
            score.require(0 < n <= held - released, "unexpected archer release")
            released += n
            if first is None:
                first = t
        elif "combat hit " in event and t <= row["engagement_ms"]:
            hit = score.fields(event)
            if hit["source"] not in archers:
                continue
            shooters.add(hit["source"])
            damage += int(hit["hp"])
            tx, ty = int(hit["x"])-x, int(hit["y"])-y
            front = (tx*dx + ty*dy) * battle.facing
            if ((row["breach_ms"] is None or t < row["breach_ms"])
                    and front < battle.gap//2 + 2 and abs(tx*dy - ty*dx) <= 5):
                outside += int(hit["hp"])
                if first is None:
                    early += int(hit["hp"])
    score.require(len(archers) == 9 and held == (9 if battle.response == "trial" else 0),
                  "missing or unexpected wall assignment")
    return dict(shooters=len(shooters), damage=damage, outside=outside, before_release=early,
                released=released, first_release_ms=first)


def identity(setup, mode):
    hashes = dict(setup["harness"])
    score.require(hashes.pop("trial_militia.lua", None) == hashlib.sha256(controller(mode)).hexdigest(),
                  "unexpected militia script")
    score.require(setup["seconds"] == 195, "wrong battle clock")
    return setup["exe"], setup["arena"], setup["overlay"], hashes


def report(banks, follow=False):
    games = list(follow_up() if follow else scenarios())
    modes = FOLLOW if follow else MODES
    expected = [b.record() for b in games]
    rows, originals, config = [], {}, None
    for mode, root in zip(modes, banks, strict=True):
        signature = identity(json.loads((root / "setup.json").read_text()), mode)
        score.require(config is None or config == signature, "different engine, harness, data or map")
        config = signature
        planned = [s.Battle.read(b).record() for b in json.loads((root / "cases.json").read_text())]
        score.require(expected == planned, "wrong wall schedule")
        for i, (battle, row) in enumerate(zip(games, score.score(root, quiet=True), strict=True)):
            with (root / f"{i:05d}" / "trace").open() as lines:
                seen = observations(lines, battle, row)
            if i % 2 == 0:
                score.require(originals.setdefault(i, (row, seen)) == (row, seen), "different control fight")
                if mode != modes[0]:
                    continue
            else:
                original = originals[i-1][0]
                score.require(all(original[k] == row[k] for k in ("site", "initial")), "different deployment")
            keys = ("label", "seed", "seat", "epoch", "gap", "facing", "guns", "towers", "towers_down",
                    "walls_down", "breach_ms", "guards_lost", "guns_lost", "engagement_ms")
            rows.append(dict(case=i//2, policy="classic" if i%2 == 0 else mode, net=-row["total_net"],
                             **{k: row[k] for k in keys}, **seen))
    return sorted(rows, key=lambda r: r["case"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    prepare = commands.add_parser("prepare")
    prepare.add_argument("destination", type=Path)
    analyze = commands.add_parser("report")
    for cmd in (prepare, analyze):
        cmd.add_argument("--follow", action="store_true", help="run fresh longbow positions")
    analyze.add_argument("folder", type=Path, nargs="+", help=" ".join(MODES) + " or " + " ".join(FOLLOW))
    analyze.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.action == "prepare":
        args.destination.mkdir(parents=True, exist_ok=True)
        cases = [b.record() for b in (follow_up() if args.follow else scenarios())]
        (args.destination / "cases.json").write_text(json.dumps(cases, indent=2) + "\n")
        for mode in (FOLLOW if args.follow else MODES):
            (args.destination / (mode + ".lua")).write_bytes(controller(mode))
    else:
        score.csv_file(args.output, report(args.folder, args.follow))


if __name__ == "__main__":
    main()
