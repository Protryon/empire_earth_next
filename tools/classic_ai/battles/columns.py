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
SUPPORT = (*VARIANTS, "shooters", "combined", "gun_shooters")
REBALANCE = ("actual", "third", "half")


def departures(teams, row, epochs, gun_types):
    """Use the achieved epoch at departure, excluding launches after the shared observation."""
    if not epochs or sorted(set(epochs)) != epochs or epochs[0] < 0:
        raise ValueError("invalid epoch history")
    for (ms, group), members in teams.items():
        if ms >= int(row["sample_ms"]):
            continue
        era = sum(t <= ms for t in epochs) - 1
        guns = sum(u in gun_types for u in members.values())
        if not guns:
            continue
        yield dict(seed=row["seed"], seat=row["seat"], offset=row["offset"], ms=ms, group=group,
                   epoch=era, size=len(members), guns=guns, troops=" ".join(members.values()))


def records(teams, row, epochs):
    return (r for r in departures(teams, row, epochs, b.GUNS) if r["epoch"] in SITES)


def count_ranged(escorts):
    return sum(float(b.objects()[u]["mRange"]) >= 2 for u in escorts)


def tower_columns(rows, events, seat, gun_types, census):
    """Keep a census of first attack orders even when the arena cannot fit the column."""
    first = {}
    for ms, player, _, body, d in events:
        if (player == seat and body.startswith("fort.volley ") and d["task"] == "attack"
                and d["type"].startswith("b_guard_tower_")):
            first.setdefault(int(d["group"]), (ms, d))
    seen = set()
    for row in rows:
        group = row["group"]
        if group not in first:
            continue
        ms, d = first[group]
        if group in seen or ms < row["ms"]:
            raise ValueError("ambiguous departure for tower order")
        seen.add(group)
        escorts = [u for u in row["troops"].split() if u not in gun_types]
        eligible = False
        if row["epoch"] in SITES:
            gun, pike, _, shot = SITES[row["epoch"]][:4]
            prices = b.prices()
            largest = 2*prices[gun] // min(prices[pike], prices[shot], prices[gun])
            eligible = row["size"] + largest <= b.MAX_SIDE
        census.append(dict(**row, volley_ms=ms, target=d["type"], escorts=len(escorts),
                           ranged=count_ranged(escorts),
                           field_guns=int(d["guns"]), field_escorts=int(d["escorts"]),
                           eligible=int(eligible)))
        if eligible:
            yield row


def extract(panel, roots, policy, *, census=None):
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
        lines = [line for line in battery.cf.audit.LOG.path_lines(path / "game.log")
                 if "army." in line or "fort.volley " in line]
        teams = battery.teams(lines, key[1])
        if census is None:
            yield from records(teams, row, epochs)
        else:
            events = battery.march.escort.events((s for s in lines if "fort.volley " in s), int(row["sample_ms"]))
            guns = battery.march.GUNS
            yield from tower_columns(departures(teams, row, epochs, guns), events, key[1], guns, census)


def rebalance(troops, shot, divisor, *, budget=False):
    """Replace melee infantry from the end. Reserve the original price when requested."""
    result = list(troops)
    escorts = [u for u in troops if u not in b.GUNS]
    need = len(escorts) // divisor - count_ranged(escorts)
    if len(escorts) < 10 or need <= 0:
        return troops
    slots = []
    for i in reversed(range(len(result))):
        data = b.objects()[result[i]]
        if data["mFamily"] in ("human_sword", "human_spear") and float(data["mRange"]) < 2:
            slots.append(i)
            if len(slots) == need:
                break
    limit = len(slots)
    if budget:
        limit = min(limit, sum(b.prices()[result[i]] for i in slots) // b.prices()[shot])
        if not limit:
            return troops
    for j, i in enumerate(slots):
        if j < limit:
            result[i] = shot
        else:
            del result[i]
    return tuple(result)


def candidates(columns):
    """Use the same low-ranged rosters for the fixed-size and fixed-budget comparisons."""
    for row in columns:
        troops = tuple(row["troops"].split())
        if rebalance(troops, SITES[int(row["epoch"])][3], 3) != troops:
            yield row


def play(row, seeds, *, support=False, balance=False, budget=False):
    """Keep the types in departure order within each rank and use one footprint per comparison."""
    era = int(row["epoch"])
    troops = tuple(row["troops"].split())
    guns = sum(u in b.GUNS for u in troops)
    if not guns or len(troops) != int(row["size"]) or guns != int(row["guns"]):
        raise ValueError("invalid attacking force")
    engine, pike, rider, shot, line, fort, wall = SITES[era]
    if balance or budget:
        attacks = [troops] + [rebalance(troops, shot, n, budget=budget) for n in (3, 2)]
        labels = REBALANCE
    else:
        price = b.prices()
        cost = price[engine]
        # Divide the budget before rounding. Unspent change cannot buy a
        # fraction of a unit, and no option costs more than two engines.
        options = ((), (pike,)*(2*cost // price[pike]), (engine,)+(pike,)*(cost // price[pike]), (engine, engine))
        if support:
            options += ((shot,)*(2*cost // price[shot]),
                        (pike,)*(cost // price[pike]) + (shot,)*(cost // price[shot]),
                        (engine,)+(shot,)*(cost // price[shot]))
        attacks = [troops + extra for extra in options]
        labels = SUPPORT if support else VARIANTS
    for k, seed in enumerate(seeds):
        defense = (fort,)*2 + (wall,)*(9*k) + (b.BARRACKS,) + (rider,)*4 + (line,)*5 + (shot,)*4
        group = []
        for label, units in zip(labels, attacks, strict=True):
            group.append(b.Battle(label, seed, units, defense, gap=16+k*2, width=9+k, facing=1-k*2,
                                  start_epoch=era, response="hunt"))
        tiles = tuple(sorted({(x, y) for t in group for _, _, x, y in t.slots()}))
        for t in group:
            for seat in (1, 2):
                yield replace(t, seat=seat, footprint=tiles)


def schedule(columns, seeds=(2001, 2003), *, support=False, balance=False, budget=False):
    if not columns or len(seeds) != 2 or len(set(seeds)) != 2:
        raise ValueError("need attacking groups and two different seeds")
    if sum((support, balance, budget)) > 1:
        raise ValueError("choose one composition comparison")
    return [case for row in columns for case in play(row, seeds, support=support, balance=balance, budget=budget)]


def select(rows, weapons):
    for row in rows:
        splash = any(float(b.objects()[name]["mFriendlyDamageFactor"]) > 0 for name in row["troops"].split())
        if weapons == "all" or splash == (weapons == "splash"):
            yield row


def comparisons(columns, games, outcomes, *, variants=VARIANTS):
    """Group all purchases and weight each distinct deployment once per site and seat."""
    group_size = len(variants)*2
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
            if tuple(x["label"] for x in rows) != variants or len({x["site"] for x in rows}) != 1:
                raise ValueError("unmatched cases")
            for r in rows:
                yield dict(column=n, screen=escort, band="0-9" if escort < 10 else "10-14" if escort < 15 else "15+",
                           cleared=int(r["outcome"] == "clear"),
                           extra=r["start"]-rows[0]["start"], **r)


def summarize(rows, *, variants=VARIANTS, bands=("all", "0-9", "10-14", "15+")):
    """Use actual cases as paired controls even when grouping by original escort size."""
    for band in bands:
        data = [r for r in rows if band in ("all", r["band"])]
        if not data:
            continue
        for i, label in enumerate(variants):
            subset = data[i::len(variants)]
            diffs = [a["total_net"] - b0["total_net"] for a, b0 in zip(subset, data[::len(variants)], strict=True)]
            totals = {k: sum(r[k] for r in subset) for k in (
                "extra", "rear_kill", "cleared", "towers_down", "guards_lost", "guns", "guns_lost",
                "lost", "military_net", "total_net", "own_damage", "own_lethal")}
            yield dict(band=band, label=label, cases=len(subset), **totals, median_delta=median(diffs),
                       better=sum(x > 0 for x in diffs), worse=sum(x < 0 for x in diffs))


def support_report(columns, rows, variants=SUPPORT):
    """Show overlapping cuts separately so small-age or all-archer effects stay visible."""
    styles = []
    for column in columns:
        escorts = [u for u in column["troops"].split() if u not in b.GUNS]
        n = count_ranged(escorts)
        styles.append("none" if not escorts else "melee" if not n else "ranged" if n == len(escorts) else "mixed")
    for field, labels in (("screen", [r["band"] for r in rows]), ("epoch", [r["epoch"] for r in rows]),
                          ("escort", [styles[r["column"]] for r in rows]), ("walls", [r["walls"] for r in rows])):
        tagged = [dict(r, band=k) for r, k in zip(rows, labels, strict=True)]
        bands = sorted(set(labels))
        if field == "screen":
            bands.insert(0, "all")
        for r in summarize(tagged, variants=variants, bands=bands):
            if r["label"] == "actual":
                control = r["total_net"]
            yield dict(split=field, **r, mean_delta=round((r["total_net"]-control)/r["cases"], 1))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    modes = p.add_subparsers(dest="mode", required=True)
    pull = modes.add_parser("extract", help="read one policy from a checked game panel")
    pull.add_argument("panel", type=Path)
    pull.add_argument("roots", nargs=2, type=Path)
    pull.add_argument("policy")
    pull.add_argument("out", type=Path)
    pull.add_argument("--tower-contact", type=Path, metavar="CENSUS",
                      help="require a tower attack order and save the full roster census before arena cuts")
    for mode in ("prepare", "report"):
        parser = modes.add_parser(mode)
        parser.add_argument("columns", type=Path)
        parser.add_argument("out" if mode == "prepare" else "run", type=Path)
        parser.add_argument("--seeds", type=int, nargs=2, default=[2001, 2003])
        option = parser.add_mutually_exclusive_group()
        option.add_argument("--support", action="store_true", help="include ranged and combined escorts")
        option.add_argument("--balance", action="store_true", help="replace melee infantry with shooters at fixed size")
        option.add_argument("--budget", action="store_true", help="buy shooters only with the cost of replaced infantry")
        parser.add_argument("--weapons", choices=("all", "ordinary", "splash"), default="all",
                            help="split by whether the recorded force can deal friendly damage")
    args = p.parse_args()
    if args.mode == "extract":
        census = [] if args.tower_contact else None
        with args.panel.open(newline="") as f:
            rows = list(extract(csv.DictReader(f), args.roots, args.policy, census=census))
        score.require(rows, "no matching deployments")
        if census is not None:
            score.csv_file(args.tower_contact, census)
        score.csv_file(args.out, rows)
        return
    with args.columns.open(newline="") as f:
        columns = list(select(csv.DictReader(f), args.weapons))
    if args.balance or args.budget:
        columns = list(candidates(columns))
    games = schedule(columns, args.seeds, support=args.support, balance=args.balance, budget=args.budget)
    inputs = [t.record() for t in games]
    if args.mode == "prepare":
        args.out.write_text(json.dumps(inputs))
        return
    score.require(json.loads(json.dumps(inputs)) == json.loads((args.run / "cases.json").read_text()),
                  "unexpected engagements")
    variants = REBALANCE if args.balance or args.budget else SUPPORT if args.support else VARIANTS
    rows = list(comparisons(columns, games, score.score(args.run), variants=variants))
    score.csv_file(args.run / "by_column.csv", rows)
    score.csv_file(args.run / "by_screen.csv", list(summarize(rows, variants=variants)))
    if args.support or args.balance or args.budget:
        score.csv_file(args.run / "by_support.csv", list(support_report(columns, rows, variants)))


if __name__ == "__main__":
    main()
