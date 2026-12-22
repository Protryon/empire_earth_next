"""Follow the first workers whose retreat orders differ in a paired replay."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
from territory_rows import control_folder, paired_positions
import worker_orders


def observe(folder, seat, end, *, exits=False):
    """Read the changed seat only through the common sample."""
    changes, loads = [], []

    def lines():
        for line in game_log.path_lines(folder / "game.log"):
            event = worker_orders.EVENT.match(line)
            if not event or (ms := int(event[1])) > end:
                continue
            if int(event[2]) == seat:
                if event[4] == "next.print" and event[5].startswith("classic_lua militia.exit "):
                    if exits:
                        changes.append((ms, game_log.kv(event[5])))
                    # The route probe sits between the optional focus and the run.
                    continue
                if not exits and event[4] == "next.print" and event[5].startswith("classic_lua militia.keep "):
                    change = game_log.kv(event[5])
                    if int(change["kept"]):
                        changes.append((ms, change))
                elif event[4] == "deposit":
                    load = game_log.kv(event[5])
                    loads.append((ms, int(load["unit"]), int(load["amount"])))
            yield line

    report = worker_orders.order_summary(lines(), seat, include_evacuations=True, per_death=True)
    return report, changes, loads


def earlier(report, start):
    # The casualty links on an earlier order can change later in the match.
    return [{k: v for k, v in r.items() if "before_" not in k}
            for r in report["evacuations"] if r["ms"] < start]


def cohort(control, trial, start, change, *, exits=False):
    if earlier(control, start) != earlier(trial, start):
        raise ValueError(f"retreats already differed before {start}")

    def group(report, destination):
        row, = (r for r in report["evacuations"] if r["ms"] == start)
        if not row["pulled"] and row["result"] is None:
            return set()
        if (row["result"] != "ok" or not row.get("workers")
                or (row["x"], row["y"]) != destination):
            raise ValueError(f"missing or mismatched retreat receipt at {start}")
        return set(row["workers"])

    if exits:
        start_goal, end_goal = (tuple(map(int, change[k].split(","))) for k in ("from", "to"))
        old, new = group(control, start_goal), group(trial, end_goal)
        if not old or old != new or len(old) != int(change["n"]) or start_goal == end_goal:
            raise ValueError(f"unexpected reroute at {start}")
        return old
    destination = int(change["x"]), int(change["y"])
    old, new = group(control, destination), group(trial, destination)
    if len(old) != int(change["n"]) or not new < old or len(old - new) != int(change["kept"]):
        raise ValueError(f"unexpected change of workers at {start}")
    return old - new


def follow(report, loads, workers, start, end):
    """Deaths are on-map combat deaths. Deliveries include subsequent jobs."""
    deaths = [d["ms"] for d in report.get("casualties", []) if d["worker"] in workers and start < d["ms"] <= end]
    cutoff = min(start + 300_000, end)
    income = Counter()
    for ms, worker, amount in loads:
        if worker in workers and start < ms <= cutoff and amount > 0:
            income[worker] += amount
    later = [r for r in report["evacuations"] if start < r["ms"] <= cutoff and r["result"] == "ok"]
    if any(not r.get("workers") for r in later):
        raise ValueError("missing worker list on a subsequent retreat")
    return dict(dead_30s=sum(ms <= start + 30_000 for ms in deaths) if end - start >= 30_000 else None,
                dead=len(deaths), carriers=len(income) if loads else None, delivered=sum(income.values()) if loads else None,
                later_selections=sum(len(workers.intersection(r["workers"])) for r in later))


def compare_positions(tag, seat, position, base, folder, *, exits=False):
    end = int(position["last_sample_ms"])
    trial, changes, trial_loads = observe(folder, seat, end, exits=exits)
    if not changes:
        return None
    control, _, base_loads = observe(base, seat, end)
    start, change = changes[0]
    workers = cohort(control, trial, start, change, exits=exits)
    row = dict(seed=position["seed"], seat=seat, policy=tag, first_sample_ms=position["first_sample_ms"], last_sample_ms=end)
    count = "n" if exits else "kept"
    row["redirected" if exits else "kept"] = sum(int(c[count]) for _, c in changes)
    row.update(first_ms=start, selected=int(change["n"]))
    if exits:
        row.update(old_goal=change["from"], new_goal=change["to"])
    else:
        row["first_kept"] = len(workers)
    row["followed_ms"] = min(300_000, end - start)
    for prefix, report, loads in (("control_", control, base_loads), ("", trial, trial_loads)):
        for key, value in follow(report, loads, workers, start, end).items():
            row[prefix + key] = value
    return row


def compare(tag, folder, *, exits=False):
    config = json.loads((folder / "config.json").read_text())
    with (folder / "positions.csv").open(newline="") as stream:
        a, b = csv.DictReader(stream)
    source = json.loads((Path(config["source"]) / "config.json").read_text())
    if ((a["policy"], b["policy"]) != ("control", "candidate")
            or source["seeds"] != [int(a["seed"])]
            or any(a[k] != b[k] for k in ("seed", "first_sample_ms", "last_sample_ms"))):
        raise ValueError(f"unpaired positions in {folder}")
    return compare_positions(tag, config["candidate_seat"], a, control_folder(config), folder, exits=exits)


def compare_games(banks, seeds, swaps, *, exits=False):
    for seat, pairs in paired_positions(banks, seeds, swaps):
        position, base = pairs["control"]
        for tag, (_, folder) in pairs.items():
            if tag != "control" and (row := compare_positions(tag, seat, position, base, folder, exits=exits)):
                yield row


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    source.add_argument("--bank", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    parser.add_argument("--swap", nargs=2, action="append", default=[], metavar=("LABEL", "FOLDER"))
    parser.add_argument("--seeds", type=int, nargs="+")
    parser.add_argument("--exits", action="store_true", help="follow workers redirected to a different destination")
    args = parser.parse_args()
    if bool(args.bank) != bool(args.seeds) or (args.swap and not args.bank):
        parser.error("use --bank and --seeds together, optionally with --swap")
    if args.trial:
        rows = [r for label, folder in args.trial if (r := compare(label, Path(folder), exits=args.exits))]
    else:
        rows = list(compare_games(args.bank, args.seeds, args.swap, exits=args.exits))
    if rows:
        writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
