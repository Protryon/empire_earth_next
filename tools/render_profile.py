"""Summarize a test-profile session with EE_RENDER_STATS=1, e.g.

  python -I tools/render_compare.py run --set two-games --label profile
  python -I tools/render_profile.py build/render_compare/runs/<run>/two-games/game.log

Times are CPU wall time in microseconds. The world and graphics intervals include
acquisition overhead. Present may block for vsync or readback. The model staging
counts cover frame uniforms, pieces and states, not all process allocations.
"""
import argparse
import json
import math
import pathlib
import re

INTERVALS = ("world", "graphics", "scene", "ui", "present", "total")
COUNTS = ("model_bytes", "staging_growths", "mesh_uploads", "resident_meshes", "mesh_bytes")


def summarize(lines):
    frames = []
    for line in lines:
        _, marker, record = line.partition("frame_us ")
        if marker:
            row = {key: int(value) for key, value in re.findall(r"(\w+)=(\d+)", record)}
            if any(key not in row for key in INTERVALS + COUNTS):
                raise ValueError(f"incomplete frame record: {record.strip()}")
            if row["model_bytes"]:
                frames.append(row)
    if not frames:
        raise ValueError("no model frames found; use a test-profile build and EE_RENDER_STATS=1")

    def distribution(key):
        values = sorted(row[key] for row in frames)
        return {f"p{p}": values[math.ceil(p * len(values) / 100) - 1] for p in (50, 95, 99)}

    return {
        "model_frames": len(frames),
        "time_us": {key: distribution(key) for key in INTERVALS},
        "model_bytes_per_frame": distribution("model_bytes"),
        "staging_growths": sum(row["staging_growths"] for row in frames),
        "frames_with_growth": sum(row["staging_growths"] > 0 for row in frames),
        "mesh_uploads": sum(row["mesh_uploads"] for row in frames),
        "peak_resident_meshes": max(row["resident_meshes"] for row in frames),
        "peak_mesh_bytes": max(row["mesh_bytes"] for row in frames),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("logs", type=pathlib.Path, nargs="+")
    args = parser.parse_args()
    results = {}
    for path in args.logs:
        try:
            with path.open(encoding="utf-8", errors="replace") as stream:
                results[str(path)] = summarize(stream)
        except (OSError, ValueError) as error:
            parser.error(f"{path}: {error}")
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
