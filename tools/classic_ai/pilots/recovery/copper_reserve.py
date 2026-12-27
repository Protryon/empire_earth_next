"""Audit the Copper reserve and a fixed half-hour of army coverage in a scored Classic panel."""
import argparse
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import copper_openings
import local_duel as duel

# Use a fixed window even if the request moves or the advance never gets paid.
START, STOP = 30 * 60_000, 60 * 60_000
DRAW = re.compile(r"classic_lua copper\.draw count=(\d+) scheduled=(\d+) target=(\d+)")


def audit(lines, samples, seat, end):
    if end < STOP:
        raise ValueError("missing the end of the first hour")
    decisions = []
    draw = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next " not in line:
            continue
        _, ms, who, body = line.split(" ", 3)
        ms = int(ms)
        if who != f"p{seat}" or ms > end:
            continue
        if "next.error" in body:
            raise ValueError("Lua error")
        if "classic_lua copper.draw " in body:
            m = DRAW.search(body)
            if draw or not m or ms != int(m[3]) or ms >= int(m[2]):
                raise ValueError("missing or repeated early draw marker")
            draw = (int(m[1]), ms)
        if "epoch.advance " in body or "next.cmd research " in body or "classic_lua purchases " in body:
            decisions.append(line)
    events = copper_openings.orders(decisions, seat, end)
    request, paid = events["request_ms"], events["pay_ms"]
    if paid is not None and (request is None or paid < request):
        raise ValueError("Copper payment before the request")
    if not draw:
        draw = (0, None)
    if draw[1] is not None and request is not None and draw[1] > request:
        raise ValueError("draw after Copper request")
    window = [r["army"] for r in samples.values() if START <= r["ms"] < STOP]
    if len(window) != 60:
        raise ValueError("incomplete half-minute series")
    saving = [r["army"] for r in samples.values()
              if request is not None and request <= r["ms"] < (paid or end + 1)]
    # A deferred line can be reported again. Count reports, never sum pending units.
    reports = [line for line in decisions if "classic_lua purchases " in line
               and request is not None and request <= int(line.split()[1]) < (paid or end + 1)]
    return dict(draws=draw[0], draw_ms=draw[1], request_ms=request, paid_ms=paid,
                saving_ms=paid - request if paid is not None else None,
                samples_saving=len(saving), minimum_soldiers=min(saving, default=None),
                samples_below_eight=sum(n < 8 for n in saving),
                samples_below_eight_30_60=sum(n < 8 for n in window),
                samples_zero_30_60=window.count(0), reports_saving=len(reports),
                reports_deferred=sum("reserve_" in line for line in reports),
                **{"reports_" + r: sum(f"reserve_{r}=" in line for line in reports)
                   for r in duel.RESOURCES})


def compare(a, b):
    if any(a[key] != b[key] for key in ("seed", "seat", "sample_ms", "draws", "draw_ms")):
        raise ValueError("mismatched paired clocks, seats or draws")
    if a["policy"] == b["policy"]:
        raise ValueError("duplicate policy")


def inspect(root, row):
    seed, seat, label, end = int(row["seed"]), int(row["seat"]), row["policy"], int(row["sample_ms"])
    path = root / str(seed) / f"{seat}-{label}" / "game.log"
    head, _, samples, _ = duel.read(path)
    if int(head["seed"]) != seed or seat not in (1, 2) or samples[seat].get(end // 30000, {}).get("ms") != end:
        raise ValueError(f"unexpected seed or sample for {path}")
    return dict(seed=seed, seat=seat, policy=label, sample_ms=end,
                **audit(duel.game_log.path_lines(path), samples[seat], seat, end))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path, help="run directory used by dispatch_panel.py")
    p.add_argument("panel", type=Path, help="paired dispatch_panel.py output")
    p.add_argument("output", type=Path)
    args = p.parse_args()
    with args.panel.open() as stream:
        rows = [inspect(args.root, row) for row in csv.DictReader(stream)]
    if not rows or len({(r["seed"], r["seat"], r["policy"]) for r in rows}) != len(rows):
        raise ValueError("empty or repeated results")
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        compare(a, b)
    with args.output.open("x", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
