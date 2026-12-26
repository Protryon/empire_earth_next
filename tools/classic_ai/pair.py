"""Build a test-only dual Classic manifest for sim_bench --ai-scripts."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AI = ROOT / "data/ai"


def fingerprint(folder):
    if folder is None:
        return None
    return {p.relative_to(folder).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(folder.rglob("*.lua"))}


def prepare(out, candidate, candidate_engine="classic_alt", *, common=None, control=None, control_engine=None,
            restrict_alt=False):
    if control_engine is None:
        control_engine = candidate_engine
    if any(engine not in ("classic_lua", "classic_alt") for engine in (candidate_engine, control_engine)):
        raise ValueError("unknown Classic engine")
    manifest = json.loads((AI / "ais.json").read_text())
    entry, = [e for e in manifest["ais"] if e["id"] == "classic_lua"]
    alt = dict(entry, id="classic_alt", name="Classic candidate", script="classic_alt.main")
    if restrict_alt:
        alt.update(sees_all=False, fills_garrison=False)
    manifest["ais"].append(alt)
    out.mkdir(parents=True)
    hashes = {}
    base = AI / "classic_lua"
    files = {p.name for p in base.glob("*.lua")}
    # A change to Data/ai/lib would affect both seats. Load the candidate's
    # groups module in its private Classic namespace instead.
    for overlay in (common, control, candidate):
        if overlay is not None:
            modules = {p.relative_to(overlay).as_posix() for p in overlay.rglob("*.lua")}
            if not modules or not modules <= files | {"lib/groups.lua"}:
                raise ValueError("expected a directory of replacement Classic Lua modules")
    for seat in ("classic_lua", "classic_alt"):
        dest = out / seat
        dest.mkdir()
        # A checkpoint may already have an overlay on either seat. The
        # trial can change that player's policy or the opposing tactic.
        layers = (candidate if seat == candidate_engine else None,
                  control if seat == control_engine else None, common)
        overlays = [p for p in layers if p is not None]
        group_file = next((p / "lib/groups.lua" for p in overlays if (p / "lib/groups.lua").is_file()), None)
        if group_file:
            groups = group_file.read_bytes().replace(b"\r\n", b"\n")
            (dest / "trial_groups.lua").write_bytes(groups)
            hashes[f"{seat}/trial_groups.lua"] = hashlib.sha256(groups).hexdigest()
        for name in sorted(files):
            src = next((p / name for p in overlays if (p / name).is_file()), base / name)
            data = src.read_bytes().replace(b"\r\n", b"\n")
            if group_file:
                data = data.replace(b'require("lib.groups")', b'require("classic_lua.trial_groups")')
            hashes[f"{seat}/{name}"] = hashlib.sha256(data).hexdigest()
            (dest / name).write_bytes(data.replace(b"classic_lua.", seat.encode() + b"."))
    modules = {path.split("/", 1)[1] for path in hashes}
    changed = sorted(name for name in modules
                     if hashes.get("classic_lua/" + name) != hashes.get("classic_alt/" + name))
    if candidate and not changed and control is None:
        raise ValueError("candidate is identical to Classic")
    (out / "ais.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (out / "sources.json").write_text(json.dumps(dict(changed=changed, hashes=hashes), indent=2) + "\n")
    print("Changed modules", changed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--candidate", type=Path, help="replacement modules, omit for identical players")
    args = parser.parse_args()
    prepare(args.output, args.candidate)
