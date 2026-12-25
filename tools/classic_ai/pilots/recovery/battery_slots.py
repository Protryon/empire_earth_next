"""Link requested engines to release decisions and to the soldiers who actually marched."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import center_exits
import copper_batteries as batteries
import metal_crews

log = metal_crews.game_log
STAGES = ("request", "release", "expire", "gather")
CANCELLATION = "free match taken paid waiting obsolete shops idle".split()


def observe(lines, seat):
    groups = {}
    prefix = f" p{seat} next next.print classic_lua battery."
    for line in lines:
        if prefix not in line:
            continue
        left, body = line.split(prefix, 1)
        ms = int(left.split()[1])
        stage = body.split()[0]
        data = log.kv(body)
        k = int(data["id"])
        held, outside, slots, asked, guns, opened = (int(data[x]) for x in
            ("filled", "outside", "slots", "asked", "guns", "open"))
        if not 0 <= outside <= guns <= held or not 0 <= asked <= opened <= slots:
            raise ValueError("inconsistent engine counts")
        if stage == "request":
            if k in groups or asked:
                raise ValueError("duplicate group or slots already requested")
            groups[k] = dict(group=k, order_ms=ms, epoch=int(data["epoch"]), size=held+slots,
                             held=guns, wanted=opened, release=None, cancel_ms=None, unfilled=None,
                             asked=None, **dict.fromkeys(CANCELLATION + ["wood", "gold", "iron"]),
                             gather_ms=None, gathered=None, available=None,
                             march_ms=None, marched=None, weapons=None)
            continue
        # The observer starts in Copper. A group assigned before that can
        # still be waiting for the rest of its roster.
        if k not in groups:
            continue
        row = groups[k]
        if ms < row["order_ms"] or opened > row["wanted"] or row["gather_ms"] is not None:
            raise ValueError("unexpected slot history")
        if stage in ("release", "expire"):
            counts = {x:int(data[x]) for x in CANCELLATION}
            if (row["release"] or not slots or counts["idle"] > counts["shops"]
                    or counts["match"] > min(counts["free"], opened) or counts["obsolete"] > opened):
                raise ValueError("inconsistent release")
            row.update(release=stage, cancel_ms=ms, unfilled=opened, asked=asked, **counts,
                       wood=int(data["w"]), gold=int(data["g"]), iron=int(data["i"]))
        elif stage == "gather":
            if slots or row["cancel_ms"] and row["cancel_ms"] > ms:
                raise ValueError("still waiting for recruits")
            row.update(gather_ms=ms, gathered=guns, available=outside)
        else:
            raise ValueError("unknown battery stage")
    for (t, k), team in batteries.teams(lines, seat).items():
        if k not in groups:
            continue
        row = groups[k]
        if row["march_ms"] is not None or row["gather_ms"] is None or t < row["gather_ms"]:
            raise ValueError("unexpected departure")
        row.update(march_ms=t, marched=len(team),
                   weapons=sum(name in batteries.march.GUNS for name in team.values()))
    return list(groups.values())


def verified(root, seed, seat, control, observer):
    before, after = (root / f"rng{k}00" / str(seed) for k in (control, observer))
    center_exits.verify(before, after, seat, STAGES, group="battery")
    lines = list(log.path_lines(after/"game.log"))
    for row in observe(lines, seat):
        yield dict(seed=seed, seat=seat, policy=control, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("seat", type=int, choices=(1, 2))
    parser.add_argument("control")
    parser.add_argument("observer")
    parser.add_argument("seeds", type=int, nargs="+")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("duplicate seed")
    rows = [row for seed in args.seeds for row in verified(args.root, seed, args.seat, args.control, args.observer)]
    if not rows:
        parser.error("no battery records")
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0])
    writer.writeheader()
    writer.writerows(rows)
