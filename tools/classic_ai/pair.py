"""Build a test-only dual Classic manifest for sim_bench --ai-scripts."""
import argparse
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AI = ROOT / "data/ai"
PRIVATE_MODULES = ("groups", "tactics", "navy")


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
    # Load combat libraries in the same private namespace as the seat.
    # Groups reads the siege list too, including during a saved game.
    allowed = files | {f"lib/{module}.lua" for module in PRIVATE_MODULES}
    for overlay in (common, control, candidate):
        if overlay is not None:
            modules = {p.relative_to(overlay).as_posix() for p in overlay.rglob("*.lua")}
            if not modules or not modules <= allowed:
                raise ValueError("expected a directory of replacement Classic Lua modules")
    for seat in ("classic_lua", "classic_alt"):
        dest = out / seat
        dest.mkdir()
        # A checkpoint may already have an overlay on either seat. The
        # trial can change that player's policy or the opposing tactic.
        layers = (candidate if seat == candidate_engine else None,
                  control if seat == control_engine else None, common)
        overlays = [p for p in layers if p is not None]
        sources = {name: next((p / name for p in overlays if (p / name).is_file()), base / name)
                   for name in files}
        private = {}
        for module in PRIVATE_MODULES:
            name = f"lib/{module}.lua"
            src = next((p / name for p in overlays if (p / name).is_file()), None)
            if src:
                private[module] = src
        if "tactics" in private:
            private.setdefault("groups", AI / "lib/groups.lua")
        for module, path in private.items():
            sources[f"trial_{module}.lua"] = path
        for name, src in sorted(sources.items()):
            data = src.read_bytes().replace(b"\r\n", b"\n")
            for module in private:
                # Keep the source of a groups-only checkpoint byte-identical,
                # including the module's own usage example in its header.
                if name == f"trial_{module}.lua":
                    continue
                data = data.replace(f'require("lib.{module}")'.encode(),
                                    f'require("classic_lua.trial_{module}")'.encode())
            hashes[f"{seat}/{name}"] = hashlib.sha256(data).hexdigest()
            (dest / name).write_bytes(data.replace(b"classic_lua.", seat.encode() + b"."))
    modules = {path.split("/", 1)[1] for path in hashes}
    changed = sorted(name for name in modules
                     if hashes.get("classic_lua/" + name) != hashes.get("classic_alt/" + name))
    if candidate and not changed and control is None:
        raise ValueError("candidate is identical to Classic")
    (out / "ais.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (out / "sources.json").write_text(json.dumps(dict(changed=changed, hashes=hashes), indent=2) + "\n")
    # Callers write machine-readable results to stdout, including parallel runs.
    print("Changed modules", changed, file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--candidate", type=Path, help="replacement modules, omit for identical players")
    parser.add_argument("--common", type=Path, help="base Classic modules for both seats")
    args = parser.parse_args()
    prepare(args.output, args.candidate, common=args.common)
