"""Compare the first paid training difference and follow how both towns replace losses."""
from collections import Counter
from functools import cache
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import artillery_windows as guns
import copper_weapon_targets as weapons
from training_receipt import accepted

stops = guns.stops
FOOT = {"spear_thrower", "human_musket", "human_sword", "human", "human_archer",
        "human_machine_gun", "human_spear", "viking", "elite_guard"}
MOUNTED = {"mounted_archer", "lancer", "curiassier", "mounted_spear"}


@cache
def roster():
    return weapons.table(stops.town.exchange.TREE.with_name("dbobjects.csv"))


def role(name):
    if name in guns.march.GUNS:
        return "guns"
    entry = roster()[name]
    if entry["mFamily"] in MOUNTED and float(entry["mRange"]) < 3:
        return "riders"
    if entry["mFamily"] in FOOT and entry["mCategory"] == "5":
        return "foot"
    if name in ("citizen", "female_citizen"):
        return "workers"
    return "other"


def training(lines, seat, end):
    """Retain producer and order position so two identical calls cannot cancel."""
    catalog = guns.catalog()
    for ms, body in stops.trace(lines, seat, end):
        m = stops.town.troops.orders.TRAIN.match(body)
        if m and m[4] == "ok":
            paid = accepted(m[1], m[3])
            fields = stops.game_log.kv(body)
            yield ms, catalog[int(m[2])], paid, int(fields["first"]), fields["ids"]


def decision(before, after):
    """A marker can describe a payment the reference made too. Match actual orders first."""
    for a, b in zip_longest(before, after):
        if a != b:
            at = min(x[0] for x in (a, b) if x)
            return at, tuple(x[1] if x and x[0] == at else "" for x in (a, b))
    return None, ("", "")


def summarize(orders, start, stop):
    tally = Counter()
    for ms, name, paid, _, _ in orders:
        if start <= ms < stop:
            tally[role(name)] += paid
    return {"paid_" + role: tally[role] for role in ("foot", "riders", "guns", "workers", "other")}


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / r["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    spending = [list(training(lines, seat, end)) for lines in logs]
    at, names = decision(*spending)
    ticks = [(d / "ticks").read_bytes().splitlines() for d in paths]
    stops.town.joined_fights.verify_ticks(*ticks, at)
    for row, lines, orders, name in zip((a, b), logs, spending, names, strict=True):
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, at_ms=at, first_different=name)
        if at is not None:
            markers = [d for t, _, d in guns.march.decisions(lines, seat, prefixes=("army.balance ",)) if t == at]
            if markers:
                if len(markers) != 1 or (name and name != markers[0]["name"]):
                    raise ValueError("unclear role at the first changed training step")
                result.update({k: markers[0][k] for k in ("name", "foot", "riders", "guns", "field", "want")})
            for seconds in (120, 600, 1200, 2400):
                stop = at + seconds * 1000
                if stop <= end:
                    measures = summarize(orders, at, stop)
                    measures.update(stops.town.window(lines, seat, at, stop, prices))
                    result.update({f"{key}_{seconds}": value for key, value in measures.items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
