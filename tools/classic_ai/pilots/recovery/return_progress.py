"""Check what happened after the first town attack recalled in a saved game."""
import argparse
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import territory_rows
import window_pairs
import worker_orders


def xy(value):
    x, y = map(int, value.split(","))
    return x, y


def first_return(lines, seat, start, end):
    """The attack may have started before the save. Only compare from the recall."""
    row = None
    group = home = kind = previous = None
    for line in lines:
        if " army.push " not in line and " return." not in line:
            continue
        match = worker_orders.EVENT.match(line)
        if not match or int(match[2]) != seat or match[4] != "next.print":
            continue
        ms = int(match[1])
        if not start <= ms <= end:
            continue
        msg = match[5].partition(" | ")[0]
        fields = game_log.kv(msg)
        if msg.startswith("classic_lua army.push back "):
            if row:
                raise ValueError("second recall during a return")
            row = dict(recall_ms=ms, sent=int(fields["sent"]), alive=int(fields["alive"]),
                       done_ms="", travel_ms="", back="", stop="cutoff", samples=0,
                       first_direct_ms="", direct_samples=0, way_changes=0,
                       missed=0, first_miss_ms="", count="", sx="", sy="", radius="",
                       rounded="", precise="")
            if not 0 < row["alive"] <= row["sent"]:
                raise ValueError("invalid survivors")
        elif row and msg.startswith("classic_lua army.push done "):
            back = int(fields["back"])
            if int(fields["sent"]) != row["sent"] or not 0 <= back <= row["alive"] or ms <= row["recall_ms"]:
                raise ValueError("unmatched completion")
            row.update(done_ms=ms, travel_ms=ms - row["recall_ms"], back=back, stop=fields["why"])
            break
        elif row and msg.startswith(("classic_lua return.track ", "classic_lua return.mean ")):
            name = msg.split()[1]
            if group is None:
                group, home, kind = fields["id"], xy(fields["home"]), name
            if (fields["id"], xy(fields["home"]), name) != (group, home, kind):
                raise ValueError("mixed return traces")
            way = xy(fields["way"])
            row["samples"] += 1
            row["way_changes"] += previous is not None and way != previous
            previous = way
            if way == home:
                row["direct_samples"] += 1
                if row["first_direct_ms"] == "":
                    row["first_direct_ms"] = ms
            n = int(fields["n"])
            if not 0 < n <= row["alive"]:
                raise ValueError("invalid sample size")
            if name == "return.track":
                if len(fields["units"].split("/")) != n:
                    raise ValueError("incomplete location sample")
                continue
            sx, sy = xy(fields["sum"])
            r = int(fields["r"])
            x, y = home
            rough = (sx // n - x) ** 2 + (sy // n - y) ** 2
            exact = (sx - n*x) ** 2 + (sy - n*y) ** 2
            if rough > r*r and exact <= (n*r) ** 2:
                row["missed"] += 1
                if row["first_miss_ms"] == "":
                    row.update(first_miss_ms=ms, count=n, sx=sx, sy=sy, radius=r,
                               rounded=round(math.sqrt(rough), 4),
                               precise=round(math.sqrt(exact) / n, 4))
    if not row:
        raise ValueError("no recall in the observed window")
    return dict(group=group or "", home_x=home[0] if home else "", home_y=home[1] if home else "",
                trace=kind or "", **row)


def read(folder, reference=None):
    cfg, seed, _, end = arrivals.source(folder)
    seat = cfg["candidate_seat"]
    start = cfg["checkpoint"]["at_ms"]
    summary = first_return(game_log.path_lines(folder / "game.log"), seat, start, end)
    if bool(reference) != bool(summary["samples"]):
        raise ValueError("observations require a reference and a non-empty trace")
    if reference:
        ticks = (folder / "ticks").read_bytes()
        if reference == "control":
            control = territory_rows.control_folder(cfg)
            same = (control / "ticks").read_bytes().startswith(ticks)
        else:
            trial = Path(reference)
            module = "army.lua" if summary["trace"] == "return.track" else "trial_groups.lua"
            window_pairs.check(trial, folder, [module])
            same = ticks == (trial / "ticks").read_bytes() and end == arrivals.source(trial)[3]
        if not ticks or not same:
            raise ValueError(f"observer changed simulation in {folder}")
    return dict(seed=seed, seat=seat, policy=folder.parent.name, start_ms=start, through_ms=end, **summary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--observe", nargs=2, action="append", default=[],
                        metavar=("FOLDER", "REFERENCE"), help="use control to compare to the verified replay")
    parser.add_argument("--trial", action="append", type=Path, default=[])
    args = parser.parse_args()
    rows = [read(Path(f), ref) for f, ref in args.observe] + [read(f) for f in args.trial]
    if not rows:
        parser.error("provide a trace or trial")
    expected = {}
    for row in rows:
        key = row["seed"], row["seat"]
        case = tuple(row[k] for k in ("start_ms", "through_ms", "recall_ms", "sent", "alive"))
        if case != expected.setdefault(key, case):
            raise ValueError(f"different starting withdrawals on {key}")
    window_pairs.write(sys.stdout, rows)
