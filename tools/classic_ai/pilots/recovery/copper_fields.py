"""Verify full Classic engine replays and count field production on both seats."""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import engine_games as engine
import copper_panel as panel

FIELD = re.compile(r"EE-GAME (\d+) p(\d+) fields granaries=(\d+) built=(\d+) unfinished=(\d+) staffed=(\d+)")
SAVE = re.compile(r"EE-AI (\d+) p(\d+) next next.save bytes=(\d+) memory=(\d+) hash=([a-f0-9]+) \| ")


def gameplay(lines, saves):
    expected = {(time, player) for time in saves for player in (1, 2)}
    for line in lines:
        logged = SAVE.match(line)
        if logged:
            key = int(logged[1]), int(logged[2])
            if key not in expected or int(logged[3]) <= 0 or int(logged[4]) <= 0:
                raise ValueError("unexpected save receipt")
            expected.remove(key)
        else:
            yield line
    if expected:
        raise ValueError("missing save receipt")


def activity(lines, seat):
    rows = []
    for line in lines:
        if not line.startswith("EE-GAME ") or f" p{seat} fields " not in line:
            continue
        record = FIELD.fullmatch(line.strip())
        if not record:
            raise ValueError("bad fields trace")
        ms, _, granaries, built, unfinished, staffed = map(int, record.groups())
        if (rows and ms <= rows[-1][0]) or staffed > built:
            raise ValueError("bad field counts or sample order")
        rows.append((ms, granaries, built, unfinished, staffed))
    out = dict(samples_with_fields=len(rows))
    for i, name in enumerate(["granaries", "built", "unfinished", "staffed"], start=1):
        out["first_"+name+"_ms"] = next((r[0] for r in rows if r[i]), None)
        out["peak_"+name] = max((r[i] for r in rows), default=0)
    out["empty_granary_samples"] = sum(g > 0 and not built+unfinished for _, g, built, unfinished, _ in rows)
    return out


def verify(seed, paths, hashes):
    inputs = [engine.inputs(f, exe) for f, exe in zip(paths, hashes, strict=True)]
    if inputs[0] != inputs[1] or inputs[0][0][0]["seeds"] != [seed]:
        raise ValueError(f"{seed} has different scripts, settings, opening or duration")
    if (paths[0]/"ticks").read_bytes() != (paths[1]/"ticks").read_bytes():
        raise ValueError(f"{seed} has a different simulation trace")
    logs = []
    resumed = []
    for folder in paths:
        checkpoints = json.loads((folder/"config.json").read_text()).get("verify_at_ms", [])
        saves = []
        for requested in checkpoints:
            note = json.loads((folder/f"resume-{requested}"/"verified.json").read_text())
            saves.append(note["at_ms"])
            resumed.append(note["ticks"])
        logs.append(list(gameplay(engine.checks.events(folder), saves)))
    if logs[0] != logs[1]:
        raise ValueError(f"{seed} has different gameplay events")
    return dict(seed=seed, ticks=inputs[0][2], events=len(logs[0]), saves=len(resumed), resumed=sum(resumed)), [
        dict(seed=seed, seat=k) | activity(logs[0], k) for k in (1, 2)]


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("seeds", nargs="+", type=int)
    p.add_argument("--roots", nargs=2, type=Path, required=True)
    p.add_argument("--exes", nargs=2, type=Path, required=True)
    args = p.parse_args()
    engines = [engine.bank.duel.copper.digest(exe) for exe in args.exes]
    if len(set(args.seeds)) != len(args.seeds) or len(set(engines)) != 2:
        p.error("use distinct seeds and different binaries")
    checks, fields = [], []
    for seed in args.seeds:
        row, seats = verify(seed, [root/str(seed) for root in args.roots], engines)
        checks.append(row)
        fields.extend(seats)
    args.out.mkdir(parents=True, exist_ok=True)
    panel.write(args.out/"comparisons.csv", checks)
    panel.write(args.out/"fields.csv", fields)
