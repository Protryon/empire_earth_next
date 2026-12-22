"""Summarize pairwise scorecards without mixing cutoffs across experiments."""
import argparse
from collections import Counter
import csv
from pathlib import Path


def load(path):
    with path.open(newline="") as stream:
        rows = list(csv.DictReader(stream))
    if not rows or len(rows) % 2:
        raise ValueError(f"incomplete scorecard {path}")
    for row in rows:
        for key in row.keys() - {"result", "policy", "enemy_result"}:
            if row[key] or not key.endswith("bronze_ms"):
                row[key] = int(row[key])
    return rows


def summarize(rows):
    control, trial = rows[::2], rows[1::2]
    name = trial[0]["policy"]
    seen = set()
    fields = ("income", "economy", "lost_citizens", "tower_citizen", "lost_buildings",
              "land_deaths", "damage", "strength", "army", "citizens", "military_exchange", "net_advantage")
    fields += tuple(k for k in rows[0] if k.startswith(("lost_citizens_", "worker_deletions_")))
    changes = {key: Counter() for key in fields}
    times = []
    changed = 0
    for base, arm in zip(control, trial):
        pos = arm["seed"], arm["seat"]
        if (base["policy"] != "verified" or arm["policy"] != name or name == "verified"
                or pos in seen or (base["seed"], base["seat"]) != pos or base["cutoff_ms"] != arm["cutoff_ms"]):
            raise ValueError(f"invalid matched pair at {pos}")
        seen.add(pos)
        for key in fields:
            changes[key][arm["seed"]] += arm[key] - base[key]
        changed += any(arm[k] != base[k] for k in (*fields, "result", "bronze_ms"))
        if arm["bronze_ms"] and base["bronze_ms"]:
            times.append(arm["bronze_ms"] - base["bronze_ms"])
    if seen != {(seed, p) for seed, _ in seen for p in (2, 3)}:
        raise ValueError("both seats required for each seed")

    def total(key):
        return sum(r[key] for r in trial)

    result = dict(policy=name, positions=len(trial), changed=changed,
                  wins=sum(r["result"] == "win" for r in trial),
                  losses=sum(r["result"] == "loss" for r in trial),
                  caps=sum(r["result"] == "cap" for r in trial),
                  bronze=sum(bool(r["bronze_ms"]) for r in trial),
                  paired_bronze=len(times),
                  bronze_seconds_diff=round(sum(times) / (1000 * len(times)), 1) if times else "",
                  zero_workers=sum(r["end_citizens"] == 0 for r in trial),
                  zero_strength=sum(r["end_strength"] == 0 for r in trial),
                  idle_pct=round(100 * total("idle_samples") / max(1, total("citizen_samples")), 3))
    for key, delta in changes.items():
        result[key + "_diff"] = sum(delta.values())
        if key in ("net_advantage", "lost_citizens", "strength", "income"):
            result[key + "_up"] = sum(v > 0 for v in delta.values())
            result[key + "_down"] = sum(v < 0 for v in delta.values())
    net = changes["net_advantage"]
    result["net_excluding_best"] = sum(net.values()) - max(net.values())
    for key in ("sent", "healed", "hit_again", "dead", "dead_in_5s", "timeout", "pending", "intercepts"):
        result[key] = total(key)
    return result


def write(path, rows):
    with path.open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0].keys(), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path)
    parser.add_argument("files", type=Path, nargs="+")
    args = parser.parse_args()
    batches = [load(path) for path in args.files]
    summary = [summarize(batch) for batch in batches]
    if len({row["policy"] for row in summary}) != len(summary):
        parser.error("duplicate policies")
    if any({r["seed"] for r in batch} != {r["seed"] for r in batches[0]} for batch in batches):
        parser.error("use the same bank for all files")
    write(args.prefix.with_suffix(".csv"), summary)
    write(args.prefix.with_suffix(".positions.csv"), [r for batch in batches for r in batch])


if __name__ == "__main__":
    main()
