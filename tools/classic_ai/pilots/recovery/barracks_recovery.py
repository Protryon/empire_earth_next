"""Follow a destroyed barracks from the loss to the next paid spearman and final sample."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_rolls
import metal_crews

log = decision_rolls.rolls.economy.log


def sequence(events, start):
    """A budget check is not a purchase. Time the actual accepted training orders."""
    loss = queued = built = paid = claim = probe = defender = None
    spears = 0
    for t, verb, body in events:
        if t < start and verb == "building.lost" and body.startswith("unit=b_barracks "):
            if log.kv(body)["built"] == "1":
                loss, queued, built, paid = t, None, None, None
        if loss is None:
            continue
        if verb == "next.print":
            if body.startswith("classic_lua build.queue b_barracks "):
                queued = queued or t
            elif body == "classic_lua build.start b_barracks":
                built = built or t
            elif body.startswith("classic_lua epoch.advance from=2 to=3 "):
                claim = claim or t
            elif body.startswith("classic_lua defense.copper "):
                probe = probe or t
        elif verb == "next.cmd" and body.startswith("train "):
            cmd = log.kv(body)
            if cmd["result"] == "ok" and cmd["a"] == "2024":
                paid = paid or t
                if claim is not None:
                    defender = defender or t
                if start <= t < start + 900_000:
                    spears += int(cmd["n"])
    if loss is None or not loss < start or (paid is not None and (built is None or paid < built)):
        raise ValueError("expected the destruction of the only operational barracks")
    return dict(loss_ms=loss, queue_ms=queued, build_ms=built, first_spear_ms=paid,
                spears_15m=spears, saving_ms=claim, probe_ms=probe, first_spear_after_saving_ms=defender)


def evaluate(path, row):
    seat, start, sample, end = (int(row[k]) for k in ("seat", "order_ms", "sample_ms", "end_ms"))
    dead = []
    _, _, samples, epochs, *_ = log.read(path, citizen_losses=dead)
    final, last = samples[seat][-1]
    # The last citizen can fall between samples. Defeat resolves a few
    # ticks later, after the losing player has stopped sampling.
    if not start + 900_000 <= sample <= final <= end or end - final > 31_000:
        raise ValueError("incomplete observation or unexpected final sample")
    here = [d for d in dead if d["player"] == seat and d["ms"] <= sample]
    if len(here) != int(row["land_combat_deaths"]):
        raise ValueError("different battle history")
    events = metal_crews.events(log.path_lines(path), seat, end)
    outcome = sequence(events, start)
    minute = [d for d in here if start <= d["ms"] < start + 60_000]
    return outcome | dict(dead_60s=len(minute), moving_60s=sum(d["now"] == "move" for d in minute),
                          cutting_60s=sum(d["now"] == "wood" for d in minute),
                          dead_15m=sum(start <= d["ms"] < start+900_000 for d in here),
                          reached_bronze_ms=epochs[seat].get(3), last_sample_ms=final,
                          last_workers=int(last["citizens"])-int(last["boats"]), last_army=int(last["army"]))


def panel(rows, roots):
    seen = set()
    for row in rows:
        seed, seat, n, t = (int(row[k]) for k in ("seed", "seat", "count", "order_ms"))
        label = row["policy"]
        key = seed, seat, label, n
        if (not label.isascii() or not label.isalnum() or seat not in (1, 2)
                or not 0 <= n <= 10 or t < 1 or key in seen):
            raise ValueError("unexpected or repeated decision")
        seen.add(key)
        arm = label if not n else f"{label}At{t}R{n}"
        path = roots[seat-1]/f"rng{arm}00"/str(seed)/"game.log"
        prefix = {k:row[k] for k in ("seed", "seat", "count", "order_ms", "policy", "sample_ms", "end_ms", "result")}
        yield prefix | evaluate(path, row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("decisions", type=Path, help="verified decision_rolls.py scores")
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.decisions.open() as f:
        rows = list(panel(csv.DictReader(f), args.roots))
    if not rows:
        parser.error("no decisions")
    decision_rolls.cf.panel.write(args.output, rows)
    print(len(rows), "barracks histories")


if __name__ == "__main__":
    main()
