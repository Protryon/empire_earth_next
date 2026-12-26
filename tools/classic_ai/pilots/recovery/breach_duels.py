"""Verify a siege-only change on either player, keeping the original private overlay on its seat."""
import argparse
import csv
from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf
import siege_replay as replay

audit = cf.audit


def verify_config(base, trial, old, new, reverse):
    """The reversed duel overrides the common siege module on the original overlay seat."""
    if "common" in base or "siege.lua" in base["candidate"] or old == new:
        raise ValueError("expected a new siege policy over an unmodified siege module")
    expected = dict(base, candidate=base["candidate"] | {"siege.lua": old if reverse else new})
    if reverse:
        expected["common"] = {"siege.lua": new}
    if trial != expected:
        raise ValueError("changed simulation settings or unmatched overlay")


def verify_order(row):
    if row["order_ms"] is None and any(row[k] is not None for k in ("opponent_ms", "tick_ms")):
        raise ValueError("game changed without a siege-side command")


def match_source(reference, run, actor, old, code, reverse):
    def config(g):
        return json.loads((g.path/"config.json").read_text())

    verify_config(config(reference), config(run), sha256(old).hexdigest(), sha256(code).hexdigest(), reverse)
    replay.check_modules(reference.path, run.path, actor, code, decision="battery")


def draw_receipt(reference, run, actor, when, count):
    def events(g):
        return replay.events(replay.log.path_lines(g.path/"game.log"), 0)

    return replay.branch(events(run), events(reference), actor, when, count)


def score(reference, pair, actor, when, count):
    shared = {}
    for run in [reference, *pair]:
        if run.seat != reference.seat:
            raise ValueError("wrong overlay seat")
        audit.same(shared, "manifest", (run.path/"scripts/ais.json").read_bytes(), run.path)
        meta = json.loads((run.path/"economy.json").read_text())
        for k in ("map", "towns", "local_civ", "upgrades", "enemy_civ", "enemy_upgrades"):
            audit.same(shared, k, meta[k], run.path)
        if count and run is not reference:
            draws = draw_receipt(reference, run, actor, when, count)
            audit.same(shared, "draws", draws, run.path)
    # A marker on the private overlay is not a Copper receipt for its opponent.
    if reference.seat != actor:
        pair = [replace(g, seat=actor, roll_ms=None) for g in pair]
    rows = cf.opening_rows(pair)
    verify_order(rows[1])
    if count and rows[1]["order_ms"] is not None and rows[1]["order_ms"] < when:
        raise ValueError("orders differed before the shared perturbation")
    for row in rows:
        row.update(source_seat=reference.seat, source_policy=reference.arm,
                   draw_ms=when, count=count, draws="/".join(map(str, shared.get("draws", ()))))
    return rows


def duel(root, seed, seat, base, trial, modules, code, reverse, seen, *, when=None, counts=(), names=None):
    def load(name, changes):
        return audit.load(root, seed, name, changes, 0, seen.setdefault((name, seat), {}),
                          keep_openings=True, from_start=True)

    actor = 3-seat if reverse else seat
    reference = load(base, modules)
    if reference.seat != seat:
        raise ValueError("wrong overlay seat")
    old = replay.rolls.source(reference.path, actor, "siege.lua")
    changed = [*modules, "siege.lua"]
    if not counts:
        run = load(trial, changed)
        match_source(reference, run, actor, old, code, reverse)
        return score(reference, [reference, run], actor, None, 0)

    rows = []
    for n in counts:
        pair = []
        for name, source in zip(names, (old, code), strict=True):
            run = load(f"{name}At{when}R{n}", changed)
            staged = replay.rolls.alter(source, replay.rolls.HOOKS["battery"][1], when, n)
            match_source(reference, run, actor, old, staged, reverse)
            pair.append(run)
        rows.extend(score(reference, pair, actor, when, n))
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", nargs=2, type=Path)
    p.add_argument("pairs", type=Path, help="seed,seat,offset using the original overlay seat")
    p.add_argument("output", type=Path)
    p.add_argument("--baseline", required=True)
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--trial")
    mode.add_argument("--repeat", nargs=2, metavar=("OLD", "NEW"), help="arm prefixes before At<time>R<count>")
    p.add_argument("--draw-at", type=int)
    p.add_argument("--counts", type=int, nargs="+")
    p.add_argument("--modules", nargs="*", default=["econ.lua"])
    p.add_argument("--siege", type=Path, default=Path("data/ai/classic_lua/siege.lua"))
    p.add_argument("--reverse", action="store_true", help="only the opposing seat gets the change")
    a = p.parse_args()
    if a.repeat:
        if (not a.draw_at or a.draw_at < 1 or not a.counts or min(a.counts) < 1
                or max(a.counts) > 10 or len(set(a.counts)) != len(a.counts)):
            p.error("--repeat requires --draw-at and distinct --counts from 1 to 10")
    elif a.draw_at is not None or a.counts:
        p.error("--draw-at and --counts require --repeat")
    code = a.siege.read_bytes()
    seen, rows = {}, []
    with a.pairs.open(newline="") as source:
        for seed, seat, offset in cf.cases(csv.DictReader(source)):
            if offset:
                p.error("expected games from Pre without added draws at Copper")
            rows.extend(duel(a.root[seat-1], seed, seat, a.baseline, a.trial, a.modules, code, a.reverse, seen,
                             when=a.draw_at, counts=a.counts, names=a.repeat))
    cf.panel.write(a.output, rows)


if __name__ == "__main__":
    main()
