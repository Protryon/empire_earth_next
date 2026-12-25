"""Compare the composition of real Classic marches in standardized town assaults."""
import argparse
import csv
from dataclasses import replace
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scenarios as b
import score


# Engine, escort, mounted guards, ranged guards, front line, tower, wall.
SITES = {
    3: (b.GUN, b.PIKE, b.LANCER, b.BOW, b.SWORD, b.TOWER, b.WALL),
    4: (b.GUN, b.PIKE, b.CATAPHRACT, b.COMPOSITE, b.BARBARIAN, b.TOWER, b.WALL),
    5: (b.TREBUCHET, b.PIKEMAN, b.KNIGHT, b.LONGBOW, "inf06_longsword", b.TOWERS[1], b.WALLS[1]),
    6: (b.BASILISK, b.PIKEMAN, b.ROYAL, b.ARQUEBUS, b.ARQUEBUS, b.TOWERS[1], b.WALLS[1]),
}
VARIANTS = ("actual", "infantry", "both", "engines")


def records(teams, row, epochs):
    """Use the achieved epoch at departure, excluding launches after the shared observation."""
    if not epochs or sorted(set(epochs)) != epochs or epochs[0] < 0:
        raise ValueError("invalid epoch history")
    for (ms, group), members in teams.items():
        if ms >= int(row["sample_ms"]):
            continue
        era = sum(t <= ms for t in epochs) - 1
        guns = sum(u in b.GUNS for u in members.values())
        if era not in SITES or not guns:
            continue
        yield dict(seed=row["seed"], seat=row["seat"], offset=row["offset"], ms=ms, group=group,
                   epoch=era, size=len(members), guns=guns, troops=" ".join(members.values()))


def extract(panel, roots, policy):
    sys.path.insert(0, str(HERE.parent / "pilots" / "recovery"))
    import copper_batteries as battery
    seen = set()
    for row in panel:
        if row["policy"] != policy:
            continue
        key = tuple(int(row[k]) for k in ("seed", "seat", "offset"))
        if key in seen:
            raise ValueError("repeated game")
        seen.add(key)
        path = battery.cf.panel.folder_for(roots[0], row, roots[1])
        epochs = json.loads((path / "report.json").read_text())["epoch_ms"][row["seat"]]
        lines = list(battery.cf.audit.LOG.path_lines(path / "game.log"))
        yield from records(battery.teams(lines, key[1]), row, epochs)


def play(row, seeds):
    """Keep the types in departure order within each rank and use one footprint per comparison."""
    era = int(row["epoch"])
    troops = tuple(row["troops"].split())
    guns = sum(u in b.GUNS for u in troops)
    if not guns or len(troops) != int(row["size"]) or guns != int(row["guns"]):
        raise ValueError("invalid attacking force")
    engine, pike, rider, shot, line, fort, wall = SITES[era]
    for k, seed in enumerate(seeds):
        defense = (fort,)*2 + (wall,)*(9*k) + (b.BARRACKS,) + (rider,)*4 + (line,)*5 + (shot,)*4
        group = []
        for label, more, foot in zip(VARIANTS, (0, 0, 1, 2), (0, 2, 1, 0), strict=True):
            count = b.prices()[engine]*foot // b.prices()[pike]
            units = troops + (engine,)*more + (pike,)*count
            group.append(b.Battle(label, seed, units, defense, gap=16+k*2, width=9+k, facing=1-k*2,
                                  start_epoch=era, response="hunt"))
        tiles = tuple(sorted({(x, y) for t in group for _, _, x, y in t.slots()}))
        for t in group:
            for seat in (1, 2):
                yield replace(t, seat=seat, footprint=tiles)


def schedule(columns, seeds=(2001, 2003)):
    if not columns or len(seeds) != 2 or len(set(seeds)) != 2:
        raise ValueError("need attacking groups and two different seeds")
    return [case for row in columns for case in play(row, seeds)]


def select(rows, weapons):
    for row in rows:
        splash = any(float(b.objects()[name]["mFriendlyDamageFactor"]) > 0 for name in row["troops"].split())
        if weapons == "all" or splash == (weapons == "splash"):
            yield row


def comparisons(columns, games, outcomes):
    """Group all four purchases and weight each distinct deployment once per site and seat."""
    group_size = len(VARIANTS)*2
    if len(outcomes) != len(games) or len(games) != len(columns)*2*group_size:
        raise ValueError("incomplete schedule")
    seen = set()
    for i in range(0, len(games), group_size):
        n = i // (2*group_size)
        source = columns[n]
        escort = int(source["size"]) - int(source["guns"])
        for j in (i, i+1):
            key = tuple(t.encounter() for t in games[j:j+group_size:2])
            if key in seen:
                continue
            seen.add(key)
            rows = outcomes[j:j+group_size:2]
            if tuple(x["label"] for x in rows) != VARIANTS or len({x["site"] for x in rows}) != 1:
                raise ValueError("unmatched cases")
            for r in rows:
                yield dict(column=n, screen=escort, band="0-9" if escort < 10 else "10-14" if escort < 15 else "15+",
                           cleared=int(r["outcome"] == "clear"),
                           extra=r["start"]-rows[0]["start"], **r)


def summarize(rows):
    """Use actual cases as paired controls even when grouping by original escort size."""
    for band in ["all", "0-9", "10-14", "15+"]:
        data = [r for r in rows if band in ("all", r["band"])]
        if not data:
            continue
        for i, label in enumerate(VARIANTS):
            subset = data[i::len(VARIANTS)]
            diffs = [a["total_net"] - b0["total_net"] for a, b0 in zip(subset, data[::len(VARIANTS)], strict=True)]
            totals = {k: sum(r[k] for r in subset) for k in (
                "extra", "rear_kill", "cleared", "towers_down", "guards_lost", "guns", "guns_lost",
                "lost", "military_net", "total_net", "own_damage", "own_lethal")}
            yield dict(band=band, label=label, cases=len(subset), **totals, median_delta=median(diffs),
                       better=sum(x > 0 for x in diffs), worse=sum(x < 0 for x in diffs))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    modes = p.add_subparsers(dest="mode", required=True)
    pull = modes.add_parser("extract", help="read one policy from a checked game panel")
    pull.add_argument("panel", type=Path)
    pull.add_argument("roots", nargs=2, type=Path)
    pull.add_argument("policy")
    pull.add_argument("out", type=Path)
    for mode in ("prepare", "report"):
        parser = modes.add_parser(mode)
        parser.add_argument("columns", type=Path)
        parser.add_argument("out" if mode == "prepare" else "run", type=Path)
        parser.add_argument("--seeds", type=int, nargs=2, default=[2001, 2003])
        parser.add_argument("--weapons", choices=("all", "ordinary", "splash"), default="all",
                            help="split by whether the recorded force can deal friendly damage")
    args = p.parse_args()
    if args.mode == "extract":
        with args.panel.open(newline="") as f:
            rows = list(extract(csv.DictReader(f), args.roots, args.policy))
        score.require(rows, "no matching deployments")
        score.csv_file(args.out, rows)
        return
    with args.columns.open(newline="") as f:
        columns = list(select(csv.DictReader(f), args.weapons))
    games = schedule(columns, args.seeds)
    inputs = [t.record() for t in games]
    if args.mode == "prepare":
        args.out.write_text(json.dumps(inputs))
        return
    score.require(json.loads(json.dumps(inputs)) == json.loads((args.run / "cases.json").read_text()),
                  "unexpected engagements")
    rows = list(comparisons(columns, games, score.score(args.run)))
    score.csv_file(args.run / "by_column.csv", rows)
    score.csv_file(args.run / "by_screen.csv", list(summarize(rows)))


if __name__ == "__main__":
    main()
