"""Show the state of known mines when a town has no gatherers on a scarce metal."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import supply


def sites(events):
    """Keep the last mine inspection in each sample interval, including an empty list."""
    result = {}
    for event in events:
        ms, verb, d = event
        if verb != "supply.mines":
            continue
        reports = list(supply.mines([event]))
        origin = tuple(map(int, d["from"].split(",")))
        flags = Counter(item["status"] for item in reports)
        near = sum(item["status"] == "open" and
                   (item["x"] - origin[0]) ** 2 + (item["y"] - origin[1]) ** 2 <= 24**2 for item in reports)
        values = dict(inspect_ms=ms, wanted=int(d["want"]), assigned=int(d["assigned"]),
                      omitted=int(d.get("omitted", 0)), shown=len(reports), open=flags["open"],
                      home_open=near, recent=flags["recent"], enemy=flags["enemy"],
                      tower=flags["tower"] + flags["crossing"] + flags["warning"],
                      full=flags["full"], inactive=flags["inactive"], empty=flags["empty"],
                      disconnected=flags["disconnected"])
        result[ms // supply.SAMPLE_MS, d["kind"]] = values
    return result


def missing(events):
    """Use the same Copper to Nano sample and stock tests as the standard supply report."""
    checks = sites(events)
    timeline = list(supply.timeline(events))
    gaps = Counter()
    for row in timeline:
        if not 2 <= row["epoch"] <= 13 or row["citizens"] <= row["boats"]:
            continue
        ms = row["sample_ms"]
        for kind in ("gold", "iron"):
            stock = row["stock_" + kind]
            if stock >= 200 or row["gather_" + kind]:
                continue
            check = checks.get((ms // supply.SAMPLE_MS, kind), {})
            gaps[kind] += 1
            yield dict(kind=kind, ms=ms, epoch=row["epoch"], stock=stock,
                       land=row["citizens"] - row["boats"], army=row["army"],
                       wood=row["stock_wood"], wood_jobs=row["gather_wood"], **check)
    summary = supply.pressure(timeline)
    for kind in ("gold", "iron"):
        if gaps[kind] != summary[kind + "_gap"]:
            raise ValueError(f"{kind} count disagrees with the supply report")


def observations(folders):
    seen = set()
    for folder in folders:
        log = folder / "game.log"
        first = next(iter(game_log.path_lines(log)), "")
        if not first.startswith("EE-GAME 0 p0 start ") or game_log.kv(first).get("seed") != folder.name:
            raise ValueError(f"expected an opening for seed {folder.name} in {log}")
        for seat in (1, 2):
            key = int(folder.name), seat
            if key in seen:
                raise ValueError(f"repeated game {folder}")
            seen.add(key)
            events = list(supply.records(game_log.path_lines(log), seat))
            if not any(verb == "sample" for _, verb, _ in events):
                raise ValueError(f"missing player {seat} in {log}")
            for row in missing(events):
                yield dict(seed=key[0], seat=seat, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", nargs="+", type=Path, help="full-game directories named by seed")
    fields = ("seed seat kind ms epoch stock land army wood wood_jobs inspect_ms wanted assigned omitted "
              "shown open home_open recent enemy tower full inactive empty disconnected").split()
    writer = csv.DictWriter(sys.stdout, fieldnames=fields, lineterminator="\n")
    writer.writeheader()
    writer.writerows(observations(parser.parse_args().games))
