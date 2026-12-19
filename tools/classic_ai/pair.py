"""Build a test-only dual Classic manifest for sim_bench --ai-scripts."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AI = ROOT / "data/ai"


def prepare(out, candidate, candidate_engine="classic_alt"):
    manifest = json.loads((AI / "ais.json").read_text())
    entry, = [e for e in manifest["ais"] if e["id"] == "classic_lua"]
    manifest["ais"].append(dict(entry, id="classic_alt", name="Classic candidate", script="classic_alt.main"))
    out.mkdir(parents=True)
    hashes = {}
    base = AI / "classic_lua"
    files = {p.name for p in base.glob("*.lua")}
    if candidate and (not candidate.is_dir() or not any(candidate.glob("*.lua"))
                      or any(p.name not in files for p in candidate.glob("*.lua"))):
        raise ValueError("expected a directory of replacement Classic Lua modules")
    for seat in ("classic_lua", "classic_alt"):
        dest = out / seat
        dest.mkdir()
        for name in sorted(files):
            src = base / name
            if seat == candidate_engine and candidate and (candidate / name).exists():
                src = candidate / name
            data = src.read_bytes().replace(b"\r\n", b"\n")
            hashes[f"{seat}/{name}"] = hashlib.sha256(data).hexdigest()
            (dest / name).write_bytes(data.replace(b"classic_lua.", seat.encode() + b"."))
    changed = sorted(name for name in files if hashes["classic_lua/" + name] != hashes["classic_alt/" + name])
    if candidate and not changed:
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
