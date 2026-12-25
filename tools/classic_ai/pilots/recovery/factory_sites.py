"""Trace a land training building from its foundation to its first order or its loss."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import playtest_economy as economy

CLASSES = frozenset(("b_archery_range", "b_barracks", "b_siege_factory", "b_stable"))
panel = economy.cf.panel


def factories(source=Path(__file__).resolve().parents[4]/"data/db/dbobjects.csv"):
    with source.open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        result = {r["row"]: r["id"] for r in rows if r["id"] in CLASSES}
    if len(result) != len(CLASSES) or set(result.values()) != CLASSES:
        raise ValueError("missing training building")
    return result


def history(lines, seat, stop, classes):
    """An accepted train proves the building opened. Silence alone proves nothing."""
    sites = {}
    for line in lines:
        if " next.cmd " not in line and " building.lost " not in line:
            continue
        event = economy.orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > stop:
            continue
        ms, verb, body = int(event[1]), event[4], event[5]
        if verb == "building.lost":
            loss = economy.log.kv(body)
            site = sites.get(int(loss["id"]))
            if site:
                if (site["lost_ms"] is not None or ms < site["build_ms"] or site["building"] != loss["unit"]
                        or loss["built"] not in ("1", "0") or (site["orders"] and loss["built"] == "0")):
                    raise ValueError("contradictory factory loss")
                site.update(lost_ms=ms, built_at_loss=int(loss["built"]), x=int(loss["x"]), y=int(loss["y"]))
        if verb != "next.cmd" or not body.startswith(("build ", "train ")):
            continue
        command = economy.log.kv(body)
        if command["result"] != "ok":
            continue
        if body.startswith("build "):
            if command["a"] not in classes:
                continue
            uid = int(command["b"])
            if uid <= 0 or uid in sites:
                raise ValueError("missing or repeated factory ID")
            sites[uid] = dict(building=classes[command["a"]], id=uid, build_ms=ms, first_ms=None,
                              delay_ms=None, orders=0, lost_ms=None, built_at_loss=None, x=None, y=None)
        elif (site := sites.get(int(command["first"]))) is not None:
            if site["lost_ms"] is not None or ms < site["build_ms"] or int(command["n"]) < 1:
                raise ValueError("invalid factory order")
            if not site["orders"]:
                site.update(first_ms=ms, delay_ms=ms-site["build_ms"])
            site["orders"] += int(command["n"])
    return list(sites.values())


def study(roots, games):
    classes, seen = factories(), set()
    for a, b in zip(games[::2], games[1::2], strict=True):
        key = tuple(int(a[k]) for k in ("seed", "seat", "offset"))
        if (key in seen or key[1] not in (1, 2) or a["policy"] == b["policy"] or a["order_ms"] or
                any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("expected paired games")
        seen.add(key)
        for row in (a, b):
            path = panel.folder_for(roots[0], row, roots[1])/"game.log"
            tag = {k: row[k] for k in ("seed", "seat", "offset", "policy", "sample_ms")}
            for site in history(economy.log.path_lines(path), key[1], int(row["sample_ms"]), classes):
                yield dict(trial=b["policy"], order_ms=b["order_ms"]) | tag | site


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("roots", type=Path, nargs=2)
    p.add_argument("output", type=Path)
    p.add_argument("games", type=Path, nargs="+")
    args = p.parse_args()
    rows = []
    for path in args.games:
        with path.open() as f:
            rows.extend(study(args.roots, list(csv.DictReader(f))))
    if not rows:
        p.error("no sites")
    panel.write(args.output, rows)
    print(len(rows), "factory foundations")


if __name__ == "__main__":
    main()
