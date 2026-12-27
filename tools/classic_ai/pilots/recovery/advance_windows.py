"""Compare actual training and the field army after the first advance project in either seat-matched run."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import exchange
import fisheries
import purchasing_report
import recovery


def training():
    """Look up soldiers (including artillery) and land citizens by the technology on each receipt."""
    _, _, units = fisheries.ship_classes()
    with exchange.TREE.with_name("dbobjects.csv").open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        categories = {r["id"]: r["mCategory"] for r in rows}
    kinds = {"5": "soldiers", "6": "citizens"}
    return {tech: kinds.get(categories.get(name), "other") for tech, name in units.items()}


def receipts(lines, seat, start, end, classes):
    """Use n, the actual queue increase, even on a partial batch. Do not infer training from queue snapshots."""
    queued, holds = Counter(), Counter()
    for line in lines:
        if order := recovery.accepted_train(line, seat):
            ms, tech, n = order
            if start <= ms <= end:
                if n <= 0 or tech not in classes:
                    raise ValueError(f"invalid training receipt at {ms} for technology {tech}")
                queued[classes[tech]] += n
        elif "classic_lua purchases " in line:
            for _, _, _, deferred in purchasing_report.samples([line], seat, start, end):
                holds["samples"] += 1
                for key in ("gold", "iron", "reserve_gold", "reserve_iron"):
                    holds[key] += int(deferred[key] > 0)
    return dict(queued_soldiers=queued["soldiers"], queued_citizens=queued["citizens"], queued_other=queued["other"],
                reports=holds["samples"], gold_short=holds["gold"], iron_short=holds["iron"],
                gold_held=holds["reserve_gold"], iron_held=holds["reserve_iron"])


def samples(folder, seat):
    side = {1: "local", 2: "opponent"}[seat]
    out = {}
    with (folder / "economy.csv").open(newline="") as stream:
        for row in csv.DictReader(stream):
            if row["seat"] == side:
                ms = int(row["ms"])
                if ms in out:
                    raise ValueError(f"duplicate sample at {ms} in {folder}")
                out[ms] = row
    return out


def report(root, stages, classes):
    """Use the last common sample strictly before either player's first project as the initial state."""
    pairs = defaultdict(lambda: defaultdict(list))
    for stage in stages:
        pairs[stage["seed"]][stage["policy"]].append(stage)
    for seed, pair in pairs.items():
        rows = [r for group in pair.values() for r in group]
        cutoffs = {(int(r["seat"]), int(r["sample_ms"])) for r in rows}
        if len(pair) != 2 or len(cutoffs) != 1:
            raise ValueError(f"expected two policies and a common cutoff and seat for {seed}")
        seat, end = cutoffs.pop()
        projects = [int(row["project_ms"]) for row in rows if row["project_ms"]]
        if not projects:
            continue
        start = min(projects)
        folders = {name: root / seed / f"{seat}-{name}" for name in pair}
        observations = {k: samples(folder, seat) for k, folder in folders.items()}
        common = set.intersection(*(set(rows) for rows in observations.values()))
        before = max((ms for ms in common if ms < start), default=None)
        if start > end or end not in common or before is None:
            raise ValueError(f"missing sample before the project or at cutoff for {seed}")
        for name, data in observations.items():
            a, b = data[before], data[end]
            lines = recovery.game_log.path_lines(folders[name] / "game.log")
            yield dict(seed=seed, seat=seat, policy=name, initial_ms=before, project_ms=start, sample_ms=end,
                       start_epoch=a["epoch"], end_epoch=b["epoch"], start_army=a["army"], end_army=b["army"],
                       army_losses=int(b["lost_army"]) - int(a["lost_army"]),
                       gold=b["stock_gold"], iron=b["stock_iron"], **receipts(lines, seat, start, end, classes))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("stages", type=Path, help="CSV produced by advance_orders.py from a matched panel")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.stages.open(newline="") as src:
        rows = list(report(args.runs, csv.DictReader(src), training()))
    if not rows:
        parser.error("neither policy started an advance project")
    with args.output.open("x", newline="") as dest:
        writer = csv.DictWriter(dest, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
