"""Branch a verified Classic checkpoint with private siege, group, raid or militia orders."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def impacts(lines, seat, start, end, gun, tower, wall):
    """One named gun against two named structures, and losses across its whole side."""
    counts = Counter()
    times = {}
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, stamp, player, kind, code, *words = line.partition(" | ")[0].split()
        ms = int(stamp)
        if not start <= ms <= end:
            continue
        own = player == f"p{seat}"
        other = player == f"p{3-seat}"
        if not own and not other:
            continue
        if code == "next.error" or "budget exceeded" in line:
            raise ValueError("script failure in branch")
        if code not in ("unit.death", "building.lost", "hit", "next.print"):
            continue
        data = dict(s.split("=", 1) for s in words if "=" in s)
        if own and code == "next.print" and words[:1] == ["classic_lua"]:
            if words[1:2] == ["fort.extend"]:
                counts["extended"] += 1
            if words[1:3] == ["army.raid", "done"] and "sent" in data:
                times.setdefault("returned", int(data["back"]))
                times.setdefault("sent", int(data["sent"]))
        if own and code == "unit.death":
            if data["id"] == gun:
                counts["lost_gun"] += 1
            if ":b_guard_tower_" in data.get("killer", ""):
                counts["tower_kills"] += 1
                if data["last"] == tower:
                    counts["first_kills"] += 1
        if other and code == "building.lost" and data.get("last_owner") == str(seat):
            u = data["unit"]
            if u.startswith("b_gate_"):
                counts["gates"] += 1
            if u.startswith("b_guard_tower_"):
                counts["towers" if data["built"] == "1" else "foundations"] += 1
            if data["id"] == tower:
                times["tower_ms"] = ms
            if data["id"] == wall:
                times["wall_ms"] = ms
        if code == "hit":
            if own and data["source"] == gun and data["owner"] == str(3-seat):
                k = {tower: "tower_hp", wall: "wall_hp"}.get(data["victim"], "other_hp")
                counts[k] += int(data["hp"])
            elif other and data["source"] == tower and data["owner"] == str(seat):
                counts["return_hits"] += 1
    keys = "tower_hp wall_hp other_hp return_hits first_kills tower_kills lost_gun towers foundations gates extended"
    return {k: counts[k] for k in keys.split()} | {k: times.get(k) for k in ("tower_ms", "wall_ms", "sent", "returned")}


def compare_branches(folders, output, gun, tower, wall):
    records = []
    if len(set(folders)) != len(folders) or len({gun, tower, wall}) != 3:
        raise ValueError("use distinct branch directories and entity IDs")
    for path in folders:
        rec = json.loads((path/"branch.json").read_text())
        with (path/"game.log").open() as f:
            counts = impacts(f, rec["seat"], rec["at_ms"], rec["end_ms"], gun, tower, wall)
        rec.pop("comparison")
        rec.setdefault("raid_code", "")
        records.append(dict(run=path.name, **rec, gun=gun, tower=tower, wall=wall, **counts))
    keys = ("seed", "seat", "save", "at_ms", "end_ms")
    if any(r[k] != records[0][k] for r in records for k in keys):
        raise ValueError("different checkpoint, side or final game time")
    with output.open("w", newline="") as f:
        w = csv.DictWriter(f, records[0], lineterminator="\n")
        w.writeheader()
        w.writerows(records)


def copy_scripts(src, out, groups, engine, digest, raid_patch=None, siege_patch=None, militia_patch=None):
    """Change only the candidate's staged orders and corresponding provenance."""
    shutil.copytree(src, out)
    target = out / engine / "trial_groups.lua"
    record = json.loads((out / "sources.json").read_text())
    name = target.relative_to(out).as_posix()
    # A siege-only trial can use the engine's unchanged shared groups
    # module. Only a paired private module can be replaced.
    private = name in record["hashes"]
    if private != target.exists() or (private and (not target.is_file() or digest(target) != record["hashes"][name])):
        raise ValueError("missing or stale private group module")
    if groups:
        if not private:
            raise ValueError("cannot replace shared groups")
        target.write_bytes(groups.read_bytes().replace(b"\r\n", b"\n"))
        record["hashes"][name] = digest(target)

    def apply_patches(module, changes):
        path = target.with_name(module + ".lua")
        rel = path.relative_to(out).as_posix()

        def original_hash():
            # pair.prepare records sources before rewriting module names
            # for the local candidate's private namespace.
            data = path.read_bytes()
            if engine == "classic_alt":
                data = data.replace(b"classic_alt.", b"classic_lua.")
            return hashlib.sha256(data).hexdigest()

        if not path.is_file() or original_hash() != record["hashes"].get(rel):
            raise ValueError(f"missing or stale private {module} module")
        for diff in changes:
            # The patches name modules as in the source tree. Match the
            # staged seat for both context lines and new imports.
            patch = diff.read_bytes()
            if engine == "classic_alt":
                patch = patch.replace(b"classic_lua.", b"classic_alt.")
            subprocess.run(["patch", "--batch", "--no-backup-if-mismatch", "--forward", "-F0", str(path)],
                           input=patch, check=True)
        record["hashes"][rel] = original_hash()

    if raid_patch:
        apply_patches("army", raid_patch)
    if siege_patch:
        apply_patches("siege", siege_patch)
    if militia_patch:
        apply_patches("militia", militia_patch)
    if groups or raid_patch or siege_patch or militia_patch:
        (out / "sources.json").write_text(json.dumps(record, indent=2)+"\n")
    return digest(target) if private else None


def comparison_cutoff(seconds, saved_ms, original_ms):
    if seconds is None:
        return None
    if not saved_ms < seconds*1000 < original_ms:
        raise ValueError("stop must be after the checkpoint and before the original finish")
    return seconds*1000


def replay_seat(config, requested=None):
    """An ordinary Classic mirror has two eligible seats. A paired experiment has just one."""
    if config.get("candidate"):
        seat = config.get("candidate_seat", 1)
        if seat not in (1, 2) or requested not in (None, seat):
            raise ValueError("use the candidate seat for a paired replay")
        return seat
    if requested not in (1, 2) or config.get("candidate_seat") is not None:
        raise ValueError("select --seat 1 or 2 for an ordinary Classic mirror")
    return requested


def replay(args, duel):
    base, out, request = args.source, args.out, args.checkpoint
    verified = json.loads((base / f"resume-{request}/verified.json").read_text())
    saved = base / f"checkpoint-{request}.sav"
    config = json.loads((base / "config.json").read_text())
    seed, = config["seeds"]
    seat = replay_seat(config, args.seat)
    args.seed, args.seconds = seed, config["seconds"]
    current = duel.copper.configuration(args.exe, args.data, args.seconds, [seed])
    for k in ("exe", "overlay", "switches"):
        if current.get(k) != config.get(k):
            raise ValueError(f"different {k} from saved game")
    expected = duel.checkpoint_record(base, base / f"resume-{request}", saved, verified["at_ms"], verified["ticks"])
    if verified != expected or not request <= verified["at_ms"] < request+1000:
        raise ValueError("checkpoint changed")
    original = duel.copper.read_result(base)
    cutoff = comparison_cutoff(args.stop_seconds, verified["at_ms"], original["game_ms"])
    if cutoff is not None:
        args.seconds = args.stop_seconds
    out.mkdir(parents=True)
    code = copy_scripts(base/"scripts", out/"scripts", args.groups, duel.ENGINES[seat-1], duel.copper.digest,
                        args.raid_patch, args.siege_patch, args.militia_patch)
    result = duel.simulate(args, out, out/"scripts", load=saved)
    if result["game_ms"] < min(args.seconds*1000, original["game_ms"]) and result["outcome"] == "time-cap":
        raise ValueError("incomplete branch")
    with tempfile.TemporaryDirectory(dir=out) as temp:
        origin = base
        if not (base/"trace").exists():
            origin = Path(temp)
            with (origin/"trace").open("wb") as f:
                subprocess.run(["zstd", "-qdc", str(base/"trace.zst")], stdout=f, check=True)
        duel.copper.check_load(origin, out, verified["at_ms"], seats=(1, 2), engines=duel.ENGINES)
    changed = bool(args.groups or args.raid_patch or args.siege_patch or args.militia_patch)
    if cutoff is None:
        ticks = duel.copper.compare(base, out, allow_drift=changed)
    else:
        if result["game_ms"] >= original["game_ms"]:
            raise ValueError("short branch reached the original finish")
        ticks = duel.copper.compare(base, out, allow_drift=True, trial_end_ms=result["game_ms"])
        if not changed and (not isinstance(ticks, int) or result["outcome"] != "time-cap"):
            raise ValueError("unchanged branch failed to reproduce the verified prefix")
    if not changed and cutoff is None and (ticks != verified["ticks"] or any(
            result[k] != original[k] for k in ("outcome", "winners", "game_ms"))):
        raise ValueError("unchanged branch failed to reproduce the verified continuation")
    summary = dict(seed=seed, seat=seat, save=verified["save"], at_ms=verified["at_ms"],
                   group_code=code, comparison=ticks, end_ms=result["game_ms"])
    if cutoff is not None:
        summary["stop_ms"] = cutoff
    if args.raid_patch:
        summary["raid_code"] = duel.copper.digest(out/"scripts"/duel.ENGINES[seat-1]/"army.lua")
    if args.siege_patch:
        summary["siege_code"] = duel.copper.digest(out/"scripts"/duel.ENGINES[seat-1]/"siege.lua")
    if args.militia_patch:
        summary["militia_code"] = duel.copper.digest(out/"scripts"/duel.ENGINES[seat-1]/"militia.lua")
    duel.copper.write(out/"branch.json", summary)
    print(summary)


def main():
    if sys.argv[1:2] == ["impacts"]:
        parser = argparse.ArgumentParser(description=impacts.__doc__)
        parser.add_argument("output", type=Path)
        parser.add_argument("branches", type=Path, nargs="+")
        for name in ("gun", "tower", "wall"):
            parser.add_argument("--"+name, required=True)
        args = parser.parse_args(sys.argv[2:])
        compare_branches(args.branches, args.output, args.gun, args.tower, args.wall)
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("checkpoint", type=int)
    parser.add_argument("out", type=Path)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--seat", type=int, choices=(1, 2), help="seat to change in an ordinary Classic mirror")
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--groups", type=Path, help="replacement for the private group script")
    parser.add_argument("--stop-seconds", type=int, help="absolute game time for a shorter combat replay")
    parser.add_argument("--raid-patch", action="append", type=Path, help="unified diff for the private army script")
    parser.add_argument("--siege-patch", action="append", type=Path, help="unified diff for the private siege orders")
    parser.add_argument("--militia-patch", action="append", type=Path, help="unified diff for the private defenders")
    parser.add_argument("--harness", type=Path, default=Path(__file__).resolve().parents[2],
                        help="tools/classic_ai from the same checkout used to make the save")
    args = parser.parse_args()
    args.out = args.out.resolve()
    sys.path.insert(0, str(args.harness.resolve()))
    import local_duel as duel
    replay(args, duel)


if __name__ == "__main__":
    main()
