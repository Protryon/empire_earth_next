"""Match Classic citizen combat deaths to accepted orders before contact and death."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import town_traffic
import local_duel as duel
import worker_orders


def summarize(casualties, expected):
    if len(casualties) != expected:
        raise ValueError(f"expected {expected} attributed citizen deaths, found {len(casualties)}")
    out = dict(deaths=expected)
    for stage in ("before_contact", "before_death"):
        orders = [r for r in casualties if r[stage] is not None]
        scouting = [r for r in orders if r[stage]["action"] == "explore"]
        out.update({
            stage + "_known": len(orders),
            stage + "_explore": len(scouting),
            stage + "_tower": sum(":b_guard_tower_" in r["killer"] for r in scouting),
            stage + "_far": sum(r["d"] >= 25 for r in scouting),
        })
    return out


def inspect(root, row):
    n, seat, label, end = int(row["seed"]), int(row["seat"]), row["policy"], int(row["sample_ms"])
    path = root / str(n) / f"{seat}-{label}" / "game.log"
    header, _, samples, _ = duel.read(path)
    if (seat not in (1, 2) or int(header["seed"]) != n
            or samples[seat].get(end // 30000, {}).get("ms") != end):
        raise ValueError(f"unexpected seed or cutoff for {path}")

    def lines():
        for line in duel.game_log.path_lines(path):
            event = worker_orders.EVENT.match(line)
            if event and int(event[1]) <= end:
                if event[4] == "next.error":
                    raise ValueError(f"script error in {path}")
                yield line

    data = worker_orders.order_summary(lines(), seat, per_death=True)
    casualties = data.get("casualties", [])
    return dict(seed=n, seat=seat, policy=label, sample_ms=end,
                **summarize(casualties, int(row["land_combat_deaths"])))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path, help="run directory used by dispatch_panel.py")
    p.add_argument("panel", type=Path, help="paired dispatch_panel.py scores")
    p.add_argument("output", type=Path)
    args = p.parse_args()
    with args.panel.open() as stream:
        rows = [inspect(args.root, row) for row in town_traffic.paired(list(csv.DictReader(stream)))]
    with args.output.open("x", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
