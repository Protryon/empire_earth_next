"""Identify missing guns in observed attacks and the first obstacle to paying for one."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import push_inventory as inv

game_log = inv.stops.game_log


def prefix(control, observer):
    ticks = (observer / "ticks").read_bytes()
    if not ticks.endswith(b"\n") or not (control / "ticks").read_bytes().startswith(ticks):
        raise ValueError(f"observer {observer} must match every control tick through its own finish")
    return int(game_log.kv(ticks.splitlines()[-1].decode())["ms"])


def departures(control, observer, seat, end):
    with (observer / "economy.csv").open() as stream:
        stop = max(int(r["ms"]) for r in csv.DictReader(stream) if int(r["ms"]) <= end)

    def lines(path):
        trace = game_log.path_lines(path / "game.log")
        return inv.attacks.march_panel.before_sample(trace, seat, stop)

    columns = inv.attacks.departures(list(lines(control)), seat, stop)
    supply = inv.inventory(inv.stops.trace(lines(observer), seat, stop))
    for row in inv.align(columns, supply):
        yield dict(policy=control.name[2:], observer=observer.name[2:], stop_ms=stop, **row)


def constraint(row):
    if int(row["built"]) < 1:
        return "site", 0
    if int(row["idle"]) < 1:
        return "busy", 0
    if row["tech"] != "true" or row["obsolete"] == "true":
        return "technology", 0
    if int(row["room"]) < 3:
        return "room", 0
    # Prices and income use the order in gunquote.patch. A metal gap can be
    # covered if a minute at the current rate would close it on its own.
    price = map(int, row["price"].split(","))
    income = map(int, row["income"].split(","))
    for kind, cost, rate in zip(("wood", "iron", "gold", "stone"), price, income, strict=True):
        stock = int(row[kind[0]])
        if stock < cost:
            return kind, int(kind in ("iron", "gold") and stock + rate >= cost)
    return ("ready" if row["afford"] == "true" else "policy"), 0


def quotes(lines, seat, end):
    tag = f"p{seat} next next.print classic_lua gun.quote "
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, ms, body = line.split(" ", 2)
        if not body.startswith(tag) or int(ms) > end:
            continue
        row = game_log.kv(body)
        if (int(row["army"]) >= 32 and row["fort"] == "true" and row["danger"] == "0" and
                row["have"] == "0" and row["paid"] == "0"):
            reason, cover = constraint(row)
            yield dict(ms=ms, reason=reason, cover=cover, **row)


def rows(root, controls, observer, mode):
    for name in controls:
        control = root / name
        seed, seat = int(control.parent.name), int(control.name[0])
        other = control.with_name(f"{seat}-{observer}")
        end = prefix(control, other)
        if mode == "departures":
            data = departures(control, other, seat, end)
        else:
            data = quotes(game_log.path_lines(other / "game.log"), seat, end)
        for row in data:
            yield dict(seed=seed, seat=seat, **row)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode", choices=("departures", "quotes"))
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("observer")
    p.add_argument("controls", nargs="+", help="control directories relative to root, such as 3872/1-nearhull")
    args = p.parse_args()
    if len(set(args.controls)) != len(args.controls):
        p.error("duplicate control")
    data = list(rows(args.root, args.controls, args.observer, args.mode))
    if not data:
        p.error("no matching observations")
    with args.output.open("x", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=list(dict.fromkeys(k for r in data for k in r)), lineterminator="\n")
        writer.writeheader()
        writer.writerows(data)
