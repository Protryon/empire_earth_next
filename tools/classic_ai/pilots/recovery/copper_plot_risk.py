"""Locate repeated losses en route to known unfinished fields in ordinary Classic games."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as victims
import copper_scores as scores

WINDOW = 120000


def losses(casualties, start):
    """An unknown site or a field later destroyed while complete is insufficient evidence."""
    history = []
    for v in casualties:
        if v["before_recall"]:
            order, site = v["before_recall"], v["site_before_recall"]
        else:
            order, site = v["before_contact"], v["site"]
        if (not order or order["action"] != "repair" or not site or site.get("unit") != "b_farm"
                or site["built_at_loss"] or not v.get("killer") or v["ms"] >= site["lost_ms"]):
            continue
        sent = order["ms"]
        if not (start <= sent < v["contact_ms"] <= v["ms"] <= sent + WINDOW):
            continue
        if site["id"] != order["a"]:
            raise ValueError("repair target changed")
        prior = [s for death, s in history if 0 < sent - death <= WINDOW and
                 (site["x"] - s["x"])**2 + (site["y"] - s["y"])**2 <= 32]
        history.append((v["ms"], site))
        yield dict(sent=sent, contact=v["contact_ms"], death=v["ms"], worker=v["worker"],
                   target=site["id"], x=site["x"], y=site["y"], lost=site["lost_ms"],
                   repeat=int(bool(prior)), same=int(any(s["id"] == site["id"] for s in prior)))


def game(folder, seed, seat, offset, arm):
    path = folder / f"rng{arm}{offset:02d}" / str(seed)
    config = json.loads((path/"config.json").read_text())
    report = json.loads((path/"report.json").read_text())
    if config.get("candidate_seat", 1) != seat or report["setup"]["seed"] != seed:
        raise ValueError(f"wrong seat or map for {path}")
    log = path/"game.log"
    if len(report["epoch_ms"][str(seat)]) < 3:
        scores.check_missed(report, victims.LOG.path_lines(log), seat)
        start = None
    else:
        start, _ = scores.parse_probe(victims.LOG.path_lines(log), seat, offset)
    events = victims.worker_orders.order_summary(victims.LOG.path_lines(log), seat, per_death=True)
    killed = events.get("casualties", ())
    if [v["ms"] for v in killed] != sorted(v["ms"] for v in killed):
        raise ValueError("out of order deaths")
    identity = dict(seed=seed, seat=seat, offset=offset, policy=arm)
    linked = [identity | r for r in losses(killed, start)] if start is not None else []
    return (identity | dict(copper=start, victims=len(killed), linked=len(linked),
                            repeats=sum(r["repeat"] for r in linked), same=sum(r["same"] for r in linked)),
            linked)


def rank(rows):
    totals = defaultdict(lambda: [0, 0])
    for row in rows:
        score = totals[row["seed"]]
        score[0] += row["repeats"]
        score[1] += row["linked"]
    return sorted(totals, key=lambda n: (-totals[n][0], -totals[n][1], n))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--panel", nargs=3, action="append", required=True, metavar=("ROOT", "FIRST", "LAST"))
    parser.add_argument("--arms", nargs="+", default=["home"])
    args = parser.parse_args()
    rows, details, seen = [], [], set()
    for folder, a, b in args.panel:
        for seed in range(int(a), int(b)+1):
            if seed in seen:
                raise ValueError(f"duplicate map {seed}")
            seen.add(seed)
            for offset in (0, 1, 5, 10):
                for arm in args.arms:
                    row, linked = game(Path(folder), seed, 1 + seed % 4 // 2, offset, arm)
                    rows.append(row)
                    details.extend(linked)
    args.output.mkdir(exist_ok=True, parents=True)
    victims.panel.write(args.output/"risk.csv", rows)
    victims.panel.write(args.output/"trips.csv", details)
    if args.arms == ["home"]:
        print(*rank(rows)[:4])


if __name__ == "__main__":
    main()
