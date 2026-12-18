"""Summarize a test-profile session with EE_RENDER_STATS=1, e.g.

  python -I tools/render_compare.py run --set two-games --label profile
  python -I tools/render_profile.py build/render_compare/runs/<run>/two-games/game.log

Times are CPU wall time in microseconds. The world and graphics intervals include
acquisition overhead. Present may block for vsync or readback. The model staging
counts cover frame uniforms, pieces and states. gpu_creations counts the destination
buffers for those uploads. Memory counters are wgpu HAL snapshots after presenting,
including other passes. Only shown frames contribute to the presentation breakdown.
The hook includes readback when the fixture requests a screenshot. The wait covers
the oldest in-flight submission. Phase times exclude the outer lobby lock.
render_fps is the reciprocal of mean render duration for the sample. Gaps between
render calls are excluded, so it estimates throughput rather than display cadence.
"""
import argparse
import json
import math
import pathlib
import re

INTERVALS = ("world", "graphics", "scene", "ui", "present", "total")
COUNTS = ("model_bytes", "staging_growths", "mesh_uploads", "resident_meshes", "mesh_bytes")


PHASES = ("hook", "prepare", "acquire", "submit", "swap", "wait", "limit")
RESOURCES = ("textures", "texture_bytes", "buffers", "buffer_bytes")
DETAIL = PHASES + RESOURCES + ("gpu_creations", "shown", "readbacks")


def distribution(rows, key):
    values = sorted(row[key] for row in rows)
    return {f"p{p}": values[math.ceil(p * len(values) / 100) - 1] for p in (50, 95, 99)}


def render_fps(rows):
    elapsed = sum(row["total"] for row in rows)
    return round(len(rows) * 1_000_000 / elapsed, 3) if elapsed else None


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

    result = {
        "model_frames": len(frames),
        "render_fps": render_fps(frames),
        "time_us": {key: distribution(frames, key) for key in INTERVALS},
        "model_bytes_per_frame": distribution(frames, "model_bytes"),
        "staging_growths": sum(row["staging_growths"] for row in frames),
        "frames_with_growth": sum(row["staging_growths"] > 0 for row in frames),
        "mesh_uploads": sum(row["mesh_uploads"] for row in frames),
        "peak_resident_meshes": max(row["resident_meshes"] for row in frames),
        "peak_mesh_bytes": max(row["mesh_bytes"] for row in frames),
    }

    # Accept complete legacy logs, but never mix instrumented and legacy frames.
    if any(key in row for row in frames for key in DETAIL):
        if any(key not in row for row in frames for key in DETAIL):
            raise ValueError("incomplete presentation profile")
        shown = [row for row in frames if row["shown"]]
        result["model_gpu_buffer_creations"] = sum(row["gpu_creations"] for row in frames)
        result["frames_shown"] = len(shown)
        if shown:
            result["peak_hal"] = {key: max(row[key] for row in shown) for key in RESOURCES}
            for captured, name in ((False, "regular"), (True, "readback")):
                rows = [row for row in shown if bool(row["readbacks"]) == captured]
                if rows:
                    result[name] = {
                        "frames": len(rows),
                        "render_fps": render_fps(rows),
                        "time_us": {key: distribution(rows, key) for key in PHASES + ("present", "total")},
                    }
    return result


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
