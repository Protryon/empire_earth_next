"""Follow a queued siege factory through accepted construction and training on a matched clock."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_factories
import factory_sites
import march_panel
import priority
import stone_profile
import town_traffic
import training_receipt


def production(lines, seat, end, classes, names):
    """Keep first-factory receipts separate from purchases made at any other producer."""
    events = list(march_panel.before_sample(lines, seat, end))
    order = copper_factories.construction(events, seat, end)
    sites = [r for r in factory_sites.history(events, seat, end, classes) if r["building"] == "b_siege_factory"]
    first = sites[0] if sites else {}
    start, build = order["queue_ms"], order["build_ms"]
    if first.get("build_ms") != build or (build is not None and (start is None or build < start)):
        raise ValueError("first factory start differs from the accepted build command or precedes the queue")

    raids = big = guns = trained = 0
    first_gun = None
    for line in events:
        if f" p{seat} next " not in line:
            continue
        e = priority.worker_orders.EVENT.match(line)
        ms = int(e[1])
        body = e[5].partition(" |")[0].removeprefix("classic_lua ")
        if e[4] == "next.cmd" and body.startswith("train "):
            d = priority.game_log.kv(body)
            if d["result"] != "ok" or int(d["first"]) != first.get("id"):
                continue
            count = training_receipt.accepted(d["n"], d["b"])
            trained += count
            if names[d["a"]] in copper_factories.march.GUNS:
                guns += count
                if first_gun is None:
                    first_gun = ms
        elif e[4] == "next.print" and start is not None and start <= ms and (build is None or ms < build):
            if body.startswith("army.raid sent="):
                raids += 1
                big += int(priority.game_log.kv(body)["sent"]) >= 20
    if trained != first.get("orders", 0):
        raise ValueError("factory training count disagrees with site history")
    return dict(queue_ms=start, build_ms=build, wait_ms=None if build is None else build-start,
                factories=len(sites), first_factory=first.get("id"), first_train_ms=first.get("first_ms"),
                first_gun_ms=first_gun, trained=trained, guns=guns, raids_waiting=raids,
                large_waiting=big)


def compare(root, panels):
    classes, names = factory_sites.factories(), priority.units()
    seen = set()
    for panel in panels:
        with panel.open() as stream:
            data = list(town_traffic.paired(list(csv.DictReader(stream))))
        for a, b in zip(data[::2], data[1::2], strict=True):
            key = a["seed"], a["seat"], a["policy"], b["policy"]
            if key in seen:
                raise ValueError(f"duplicate comparison {key}")
            seen.add(key)
            for r in (a, b):
                log = root / r["seed"] / f"{r['seat']}-{r['policy']}" / "game.log"
                record = production(priority.game_log.path_lines(log), int(r["seat"]), int(r["sample_ms"]),
                                    classes, names)
                yield dict(control=a["policy"], trial=b["policy"],
                           **{k: r[k] for k in ("seed", "seat", "policy", "sample_ms")}, **record,
                           **{k: r[k] for k in stone_profile.SCORE_KEYS})


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("runs", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("scores", type=Path, nargs="+")
    args = p.parse_args()
    rows = list(compare(args.runs, args.scores))
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
