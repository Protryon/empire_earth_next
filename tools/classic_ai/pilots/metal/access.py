"""Count safe vacancies at the instant Classic assigns miners."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import extension_rows
import territory_rows
import game_log


def samples(folder, seat):
    group = None
    for line in extension_rows.events(folder):
        if "classic_lua mine." not in line or f" p{seat} " not in line:
            continue
        ms = int(line.split()[1])
        if "classic_lua mine.split " in line:
            if group:
                yield group
            group = ms, game_log.kv(line), []
        elif "classic_lua mine.site " in line:
            if not group or group[0] != ms:
                raise ValueError(f"orphan site at {ms} in {folder}")
            group[2].append(game_log.kv(line))
    if group:
        yield group


def counts(sites, kind, limit, town):
    tx, ty = map(int, town.split(","))
    totals = Counter()
    for site in sites:
        if site["kind"] != kind:
            continue
        x, y = map(int, site["loc"].split(","))
        home = (x - tx)**2 + (y - ty)**2 <= 24**2
        used = int(site["used"])
        totals.update(sites=1, busy=used, over=max(0, used - limit))
        if used >= limit:
            totals["full"] += 1
        elif not int(site["reachable"]):
            totals["across"] += 1
        elif not int(site["active"]):
            totals["inactive"] += 1
        elif any(int(site[key]) for key in ("enemy", "fire", "tower")):
            totals.update(unsafe=1, unsafe_home=int(home))
        else:
            totals.update(clear=1, vacant=limit - used, home=int(home), served=int(0 <= int(site["drop2"]) <= 36))
    keys = "sites busy over full across inactive unsafe unsafe_home clear vacant home served"
    return {key: totals[key] for key in keys.split()}


def rows(label, folder):
    cfg = json.loads((folder / "config.json").read_text())
    seat = cfg["candidate_seat"]
    base = territory_rows.control_folder(cfg)
    if not (folder / "positions.csv").exists() or (base / "ticks").read_bytes() != (folder / "ticks").read_bytes():
        raise ValueError(f"missing result or changed ticks for {label}")
    original = extension_rows.events(base)
    observed = (line for line in extension_rows.events(folder)
                if "classic_lua mine.split " not in line and "classic_lua mine.site " not in line)
    if any(a != b for a, b in zip_longest(original, observed)):
        raise ValueError(f"instrumentation changed the game in {label}")
    for ms, sample, sites in samples(folder, seat):
        limit = int(sample["limit"])
        wood, target, rate = map(int, sample["wood"].split(","))
        for kind in ("gold", "iron"):
            assigned, wanted, income = map(int, sample[kind].split(","))
            yield dict(window=label, seat=seat, ms=ms, epoch=sample["epoch"], resource=kind, capacity=limit,
                       assigned=assigned, wanted=wanted, recent=income, wood=wood, wood_target=target, wood_income=rate,
                       idle=sample["idle"], **counts(sites, kind, limit, sample["town"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trial", nargs=2, metavar=("LABEL", "FOLDER"), action="append", required=True)
    args = parser.parse_args()
    data = []
    for label, path in args.trial:
        block = list(rows(label, Path(path)))
        if not block:
            parser.error(f"no mine diagnostics in {path}")
        data.extend(block)
    writer = csv.DictWriter(sys.stdout, fieldnames=list(data[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
