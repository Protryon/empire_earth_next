"""Summarize paired tower raids, checking repeated controls across placement trials."""
import argparse
import csv
import json
from collections import defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mines
from score import csv_file, require


# first_* and focus have no worker clock on a wholly intercepted attack.
# Crew measures instead cover one minute from the common raid spawn.
FIELDS = """steps tower_steps dodgers resumes first_dead first_life_ms focus_ms opener_ms dead_ms
    other_losses other_work_ms gold focus_before_help_ms other_work_before_help_ms gold_before_help
    crew_focus_ms crew_alive_ms crew_work_ms crew_damage crew_gold crew_lost killed
    alive jobs extracted guards_left raiders_left tower_damage tower_received tower_lost store_damage""".split()
CONTACT = set(FIELDS[FIELDS.index("first_dead"):FIELDS.index("crew_focus_ms")])


def fights(root, setup, controls, policies):
    arms = setup["policies"]
    require(len(arms) == len(set(arms)) >= 2, "need distinct policies")
    for i, arm in enumerate(arms):
        digest = setup["inputs"][f"mode{i}.lua"]
        require(policies.setdefault(arm, digest) == digest, "policy changed between trials")
    cases = json.loads((root / "cases.json").read_text())
    with (root / "mines.csv").open() as f:
        rows = list(csv.DictReader(f))
    require(len(cases) == len(rows) > 0, "missing fights")
    starts = defaultdict(dict)
    for record, row in zip(cases, rows):
        case = mines.Case(**record)
        require(case.tower and case.mode < len(arms) and arms[case.mode] == case.policy and
                all(row[k] == str(v) for k, v in record.items()) and
                row.get("tower_y", "5") == str(case.settings()["tower_y"]) and
                row.get("approach", "0") == str(case.approach), "case mismatch")
        # Older trials omitted the default y and approach. Compare them too.
        key = (case.seed, case.seat, case.facing, case.count, case.raider, case.delay, case.help,
               case.tower, case.settings()["tower_y"], case.approach)
        require(case.policy not in starts[key], "repeated arm")
        starts[key][case.policy] = row
    for key, by_arm in starts.items():
        require(set(by_arm) == set(arms), "missing arm")
        base = by_arm[arms[0]]
        check = (base["opening"], base["first_ms"], base["worker"], *(base[f] for f in FIELDS))
        require(controls.setdefault(key, check) == check, "control did not replay")
        for arm in arms[1:]:
            yield base, by_arm[arm]


def groups(a, b):
    require(a["opening"] and all(a[k] == b[k] for k in ("opening", "first_ms", "worker")),
            "unmatched first hit")
    yield "all"
    yield f"size_{a['count']}"
    yield "late" if int(a["help"]) else "alone"
    yield "site_{}_{}".format(a["tower"], a.get("tower_y", "5"))
    if a["first_ms"]:
        yield "contact"
        if a["first_dead"] == b["first_dead"] == "1":
            yield "both_fatal"
    else:
        yield "intercepted"


def summarize(label, pairs):
    buckets = defaultdict(list)
    for a, b in pairs:
        for group in groups(a, b):
            buckets[b["policy"], group].append((a, b))
    for (trial, group), cases in buckets.items():
        for side, rows in enumerate(zip(*cases)):
            count = sum(bool(r["first_ms"]) for r in rows)
            row = dict(study=label, trial=trial, group=group, policy=rows[0]["policy"],
                       starts=len(rows), contacts=count)
            for f in FIELDS:
                values = [int(r[f]) for r in rows if r[f] != ""]
                require(len(values) == (count if f in CONTACT else len(rows)), "wrong exposure for " + f)
                row[f] = sum(values) if values else None
            for f in ("alive", "extracted"):
                row[f + "_wins"] = sum(int(pair[side][f]) > int(pair[1-side][f]) for pair in cases)
            yield row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--study", action="append", nargs=2, metavar=("LABEL", "DIRECTORY"), required=True)
    p.add_argument("--rescore", action="store_true", help="verify all traces before grouping")
    args = p.parse_args()
    controls, policies, result, seen = {}, {}, [], set()
    reference = None
    for label, name in args.study:
        root = Path(name)
        require(label not in seen, "duplicate label")
        seen.add(label)
        setup = json.loads((root / "setup.json").read_text())
        identity = [setup[k] for k in ("exe", "overlay", "arena", "seconds")] + [setup["policies"][0]]
        if reference is None:
            reference = identity
        require(identity == reference, "different engine, opening data, duration or baseline")
        if args.rescore:
            mines.score_games(root)
        result.extend(summarize(label, fights(root, setup, controls, policies)))
    csv_file(args.output, result)
    print(len(controls), "distinct matched starts across", len(seen), "trials")


if __name__ == "__main__":
    main()
