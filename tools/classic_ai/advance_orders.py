"""Separate missing prerequisites, an unpaid advance and actual epoch completion in a paired campaign."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dispatch_panel import duel


def stages(lines, seat, end):
    """Report observed stages, without filling in a duration for an unfinished advance."""
    samples, views, orders, paid, projects = {}, defaultdict(list), defaultdict(list), defaultdict(list), defaultdict(list)
    sample, event = f"p{seat} sample ", f"p{seat} next next."
    for line in lines:
        if not line.startswith(("EE-GAME ", "EE-AI ")):
            continue
        tag, ms, body = line.split(" ", 2)
        if tag == "EE-GAME" and body.startswith(sample):
            t = int(ms)
            if t > end:
                raise ValueError("skipped cutoff sample")
            epoch = int(duel.game_log.kv(body)["epoch"])
            samples.setdefault(epoch, t)
            if t == end:
                break
        elif tag == "EE-AI" and body.startswith(event):
            body = body[len(event):]
            if not body.startswith(("view epoch=", "print classic_lua requirements.land ",
                                    "print classic_lua epoch.advance ", "cmd research ")):
                continue
            t = int(ms)
            if t > end:
                continue
            d = duel.game_log.kv(body)
            if body.startswith("view "):
                views[int(d["epoch"])].append((t, int(d["sol"])))
            elif body.startswith("cmd "):
                if d["result"] == "ok":
                    paid[int(d["a"]) - 1].append(t)
            elif body.startswith("print classic_lua requirements.land "):
                projects[int(d["epoch"])].append((t, d["type"]))
            else:
                orders[int(d["from"])].append(t)
    else:
        raise ValueError("missing cutoff sample")
    for epoch, first in samples.items():
        if not 3 <= epoch <= 8:
            continue
        order = min(orders[epoch], default=None)
        payment = min(paid[epoch], default=None)
        reached = samples.get(epoch + 1)
        observed = views[epoch]
        work = projects[epoch]
        # The manager can decline a request for reasons other than
        # prerequisites. Count observations, not inferred blocked minutes.
        late = [(time, gap) for time, gap in observed if time >= first + 300000 and (order is None or time < order)]
        yield dict(epoch=epoch, first_sample_ms=first, views=len(observed), late_views=len(late),
                   late_missing=sum(gap > 0 for time, gap in late),
                   last_missing_ms=max((time for time, gap in late if gap), default=None),
                   last_shortfall=observed[-1][1] if observed else None, requested_ms=order, requests=len(orders[epoch]),
                   paid_ms=payment, payments=len(paid[epoch]), reached_sample_ms=reached,
                   projects=len(work), project_ms=work[0][0] if work else None,
                   buildings="/".join(name for _, name in work))


def paid_advances(lines, seat, end):
    """Track the producing building for each accepted age order through the cutoff."""
    who = f"p{seat} "
    payment = "next next.cmd research "
    notice = "next next.print classic_lua epoch.interrupted "
    active = None
    for line in lines:
        if not line.startswith(("EE-GAME ", "EE-AI ")):
            continue
        _, ms, text = line.split(" ", 2)
        if not text.startswith(who):
            continue
        body = text[len(who):]
        if not body.startswith((payment, notice, "cp building.lost ", "epoch to=")):
            continue
        t = int(ms)
        if t > end:
            continue
        fields = duel.game_log.kv(body.partition(" |")[0])
        if body.startswith(payment):
            # The standard game uses technology IDs 1 (Stone) through 14 (Space).
            age = int(fields["a"])
            if fields["result"] != "ok" or not 1 <= age <= 14:
                continue
            if active is not None:
                if age == active["target"]:
                    active["repaid_ms"] = t
                yield active
            active = dict(target=age, paid_ms=t, producer=int(fields["first"]),
                          lost_ms=None, interrupted_ms=None, repaid_ms=None, reached_ms=None)
        elif active is not None:
            if body.startswith("cp building.lost ") and int(fields["id"]) == active["producer"]:
                active["lost_ms"] = t
            elif body.startswith(notice) and int(fields["to"]) == active["target"]:
                active["interrupted_ms"] = t
            elif body.startswith("epoch to=") and int(fields["to"]) == active["target"]:
                active["reached_ms"] = t
                yield active
                active = None
    if active is not None:
        yield active


def report(root, panel, reader=stages):
    for row in panel:
        seed, seat = row["seed"], int(row["seat"])
        policy, end = row["policy"], int(row["sample_ms"])
        path = root / seed / f"{seat}-{policy}" / "game.log"
        for stage in reader(duel.game_log.path_lines(path), seat, end):
            yield dict(policy=policy, seed=seed, seat=seat, sample_ms=end, **stage)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--payments", action="store_true", help="track each paid age, producer loss and retry")
    args = parser.parse_args()
    with args.panel.open(newline="") as src:
        rows = list(report(args.runs, csv.DictReader(src), paid_advances if args.payments else stages))
    if not rows:
        parser.error("no paid advances" if args.payments else "no observations from Bronze through Industrial")
    with args.output.open("x", newline="") as dest:
        writer = csv.DictWriter(dest, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
