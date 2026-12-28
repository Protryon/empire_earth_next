"""Match a skipped standing order to the next age payment and the first sample in that age."""
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as cover
import replacement_windows as orders

stops = orders.stops


def decision(lines, seat, start):
    paid, waits = [], {}
    markers = ("classic_lua refill.wait ", "classic_lua army.refill ")
    for ms, verb, body in cover.events(lines, seat, start):
        if ms == start and verb == "next.print" and body.startswith(markers):
            r = cover.kv(body)
            if "eta" in r:
                waits[r["name"]] = r
            else:
                paid.append(r["name"])
    return paid, waits


def advance(lines, seat, start, end, age):
    for ms, verb, body in cover.events(lines, seat, end):
        if start <= ms < end and verb == "next.cmd" and body.startswith("research "):
            fields = cover.kv(body)
            if (fields["n"] == "1" and fields["result"] == "ok" and fields["b"] == "1"
                    and int(fields["a"]) == age + 1):
                return ms


def entered(samples, seat, start, end, age):
    for row in samples:
        if row["seat"] == ("local" if seat == 1 else "opponent"):
            ms = int(row["ms"])
            if start <= ms <= end and int(row["epoch"]) > age:
                return ms


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / r["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    bills = [[o for o in orders.training(lines, seat, end) if o[0] < end] for lines in logs]
    at, units = orders.decision(*bills)
    stops.town.joined_fights.verify_ticks(*[(p / "ticks").read_bytes().splitlines() for p in paths], at)
    if at is not None:
        purchases, _ = decision(logs[0], seat, at)
        _, held = decision(logs[1], seat, at)
        if not units[0] or units[0] not in purchases or units[0] not in held:
            raise ValueError("the changed payment does not match an explicit wait for this unit")
        skipped = held[units[0]]
        age = int(skipped["age"])
    for r, lines, path, name in zip((a, b), logs, paths, units, strict=True):
        out = dict(seed=r["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                   policy=r["policy"], end_ms=end, at_ms=at, paid_unit=name)
        if at is not None:
            paid = advance(lines, seat, at, end, age)
            with (path / "economy.csv").open() as stream:
                sample = entered(csv.DictReader(stream), seat, at, end, age)
            out.update(age=age, held=units[0], eta=skipped["eta"], army=skipped["army"], field=skipped["field"],
                       paid_ms=paid, wait_ms=paid-at if paid is not None else None, sample_ms=sample)
        yield out


if __name__ == "__main__":
    stops.report(__doc__, measure)
