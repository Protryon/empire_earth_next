"""Follow replacement crews after blocking a wood job in naval range."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import inland_cutters as inland

cover, stops = inland.cover, inland.stops


def records(lines, seat, end):
    """The first log at a tree can stand for many searches in the same update."""
    offers, orders = [], []
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua cutters.relief "):
            r = cover.kv(body)
            offers.append((ms, int(r["worker"]), int(r["shore"]), int(r["dest"])))
        elif verb == "next.cmd" and body.startswith("gather "):
            r = cover.kv(body)
            if r["n"] == "1" and r["result"] == "ok":
                worker = int(r["first"])
                if cover.retreat_audit.fingerprint([worker]) != r["ids"]:
                    raise ValueError("gather receipt does not match worker")
                orders.append((ms, worker, int(r["a"])))
    return offers, orders


def first_wave(original, trial):
    """Use accepted orders for this tree in the control at the first warning."""
    warnings, orders = original
    notes, sent = trial
    if warnings:
        raise ValueError("control already blocks the job")
    if not notes:
        return None, None, set()
    ms, worker, tree, _ = notes[0]
    crew = {uid for t, uid, job in orders if t == ms and job == tree}
    if worker not in crew:
        raise ValueError("no accepted job for the first replacement")
    if any(t == ms and job == tree and uid in crew for t, uid, job in sent):
        raise ValueError("a replacement received the old job")
    return ms, tree, crew


def time_on_map(lines, seat, start, stop, ids):
    """Count time available to the economy, including idle time."""
    present = {uid: stop - start for uid in ids}
    naval = 0
    for ms, verb, body in cover.events(lines, seat, stop - 1):
        if ms < start or verb != "next.death" or not body.startswith(inland.CITIZENS):
            continue
        r = cover.kv(body)
        uid = int(r["id"])
        if uid in ids:
            present[uid] = ms - start
            if not stops.game_log.off_map_citizen(" " + body + " ") and inland.ship_kill(r, seat):
                naval += 1
    return dict(person_ms=sum(present.values()), naval=naval)


def window(lines, seat, first, stop, home_tree, crew, orders):
    data = cover.outcomes(lines, seat, first, stop - 1, crew)
    data.update(inland.deliveries(lines, seat, first, stop - 1, crew))
    data.update(time_on_map(lines, seat, first, stop, crew))
    appointments = Counter(uid for t, uid, job in orders if first <= t < stop and job == home_tree)
    data.update(shore_orders=sum(appointments.values()), shore_people=len(appointments),
                shore_returns=len(crew.intersection(appointments)))
    data.update(inland.casualties(lines, seat, first, stop))
    return data


def measure(root, a, b, prices):
    seed, seat, end = a["seed"], int(a["seat"]), int(a["sample_ms"])
    folders = [root / seed / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(stops.game_log.path_lines(folder / "game.log")) for folder in folders]
    scans = [records(lines, seat, end) for lines in logs]
    first, tree, crew = first_wave(*scans)
    ticks = [(folder / "ticks").read_bytes().splitlines() for folder in folders]
    cover.joined_fights.verify_ticks(*ticks, first)
    for row, lines, (notes, orders) in zip((a, b), logs, scans, strict=True):
        out = dict(seed=seed, seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                   end_ms=end, at_ms=first, tree=tree, crew=",".join(map(str, sorted(crew))), people=len(crew),
                   warnings=len(notes), alternatives=sum(dest != 0 for _, _, _, dest in notes))
        if first is not None:
            for seconds in (180, 300, 600):
                stop = first + seconds * 1000
                if stop <= end:
                    data = window(lines, seat, first, stop, tree, crew, orders)
                    out.update({f"{k}_{seconds}": v for k, v in data.items()})
        yield out


if __name__ == "__main__":
    stops.report(__doc__, measure)
