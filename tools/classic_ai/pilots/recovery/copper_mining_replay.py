"""Check the change from numbered technologies to named mining upgrades on full Classic replays."""
import argparse
from hashlib import sha256
from itertools import zip_longest
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fields as fields
import copper_mining as mining

panel = mining.panel
engine = fields.engine


def canonical(lines, seat, named):
    """Only normalize the label on the active player's request. Preserve its time, cost and crew."""
    expected, wrong = (mining.REQUEST, mining.TRIAL) if named else (mining.TRIAL, mining.REQUEST)
    for line in lines:
        if wrong in line or (expected in line and f" p{seat} " not in line):
            raise ValueError("unexpected mining report")
        yield line.replace(expected, mining.REQUEST, 1)


def replay(folder, seed, seat, exe, named, *, offset=0):
    inputs, _, ticks = engine.inputs(folder, exe)
    config, _, manifest, _, start = inputs
    overlay = config.pop("candidate")
    if (config["seeds"] != [seed] or config.get("candidate_seat", 1) != seat or config["seconds"] != 9000
            or set(overlay) != {"main.lua", "research.lua"}):
        raise ValueError(f"wrong configuration for {folder}")
    player, enemy = (panel.audit.verified_modules(folder/"scripts", i) for i in (seat, 3-seat))
    if any(player.get(k) != enemy.get(k) for k in (player.keys() | enemy.keys()) - overlay.keys()):
        raise ValueError("more than one script change")
    # Both seats get private group modules at staging. Recreate the main
    # module from the opponent's staged source, including that rewrite.
    original = (folder/"scripts"/engine.bank.duel.ENGINES[2-seat]/"main.lua").read_bytes()
    source = original.replace(engine.bank.duel.ENGINES[2-seat].encode()+b".", b"classic_lua.")
    expected = panel.audit.copper_roll.inject(source, offset)
    if (player["research.lua"] != overlay["research.lua"]
            or sha256(expected).hexdigest() != player["main.lua"]):
        raise ValueError("wrong staged scripts")
    verified = []
    for requested in json.loads((folder/"config.json").read_text()).get("verify_at_ms", []):
        verified.append(json.loads((folder/f"resume-{requested}"/"verified.json").read_text()))
    events = fields.gameplay(engine.checks.events(folder), [r["at_ms"] for r in verified])
    return ((config, manifest, start, enemy, player["main.lua"], ticks), canonical(events, seat, named), verified)


def check(root, seed, exe, resumes):
    seat = 1+seed%4//2
    paths = [root/f"rng{arm}00"/str(seed) for arm in ("ore", "mining")]
    if resumes and (resumes/"rngmining00"/str(seed)).exists():
        paths.append(resumes/"rngmining00"/str(seed))
    records = [replay(path, seed, seat, exe, i > 0) for i, path in enumerate(paths)]
    setup = records[0][0]
    if any(setup != info or (paths[0]/"ticks").read_bytes() != (folder/"ticks").read_bytes()
           for folder, (info, _, _) in zip(paths, records, strict=True)):
        raise ValueError(f"changed settings, opening or tick on {seed}")
    if len(paths) > 2 and (paths[1]/"scripts/sources.json").read_bytes() != (paths[2]/"scripts/sources.json").read_bytes():
        raise ValueError("different player scripts for the resume check")
    selected = {}
    paid = []
    count = 0
    for events in zip_longest(*(r[1] for r in records)):
        count += 1
        if len(set(events)) != 1:
            raise ValueError(f"changed gameplay on {seed}, event {count}: {events}")
        line = events[0]
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        ms = int(line.split(" ", 2)[1])
        if mining.REQUEST in line:
            selected[int(mining.LOG.kv(line)["id"])] = ms
        elif " next next.cmd research " in line and " result=ok " in line:
            tech = int(mining.LOG.kv(line)["a"])
            if tech in selected:
                paid.append((tech, selected[tech], ms))
    if not paid:
        raise ValueError(f"no purchase tested on {seed}")
    checkpoints = [note for _, _, resumed in records for note in resumed]
    if len(paths) > 2 and not checkpoints:
        raise ValueError("missing checkpoints")
    return dict(seed=seed, seat=seat, ticks=setup[-1], events=count, selected=len(selected), paid=len(paid),
                longest_wait_ms=max(end-start for _, start, end in paid), saves=len(checkpoints),
                waiting=sum(any(a <= note["at_ms"] < b for _, a, b in paid) for note in checkpoints),
                resumed_ticks=sum(note["ticks"] for note in checkpoints))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("exe", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("seeds", nargs="+", type=int)
    p.add_argument("--resumes", type=Path)
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        p.error("repeated map")
    digest = engine.bank.duel.copper.digest(args.exe)
    rows = [check(args.root, n, digest, args.resumes) for n in args.seeds]
    if args.resumes and not sum(r["waiting"] for r in rows):
        p.error("no replay with a pending mining order")
    panel.write(args.output, rows)
