"""Produce and exercise a static, self-contained browser skirmish client."""
import argparse
from functools import partial
import gzip
import hashlib
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import sys
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(1, str(ROOT / "tools"))
import probe  # noqa: E402
import sim  # noqa: E402

OUT = ROOT / "build/wasm-client"
SITE = OUT / "site"
TARGET = ROOT / "build/client-target"
ASSETS = SITE / "assets"
SCENARIOS = [
    ("valley", "Green Valley", "Continental", 2, "Medium"),
]


def build_worker():
    env = probe.emscripten_env()
    env.update(CARGO_PROFILE_RELEASE_LTO="off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS="32",
               CARGO_PROFILE_RELEASE_DEBUG="0", CARGO_PROFILE_RELEASE_OPT_LEVEL="2",
               CARGO_PROFILE_RELEASE_INCREMENTAL="true")
    flags = ["SUPPORT_LONGJMP=wasm", "STACK_SIZE=16777216", "ALLOW_MEMORY_GROWTH=1",
             "MODULARIZE=1", "EXPORT_NAME=createSimulation", "ENVIRONMENT=worker,node",
             "EXPORTED_RUNTIME_METHODS=FS"]
    probe.command("cargo", "rustc", "--locked", "--target", probe.WORKER, "--target-dir", TARGET,
                  "--release", "-p", "ee_web_sim", "--", *[f"-Clink-arg=-s{f}" for f in flags],
                  "-Clink-arg=-O1", env=env)
    for ext in ("js", "wasm"):
        name = f"ee_web_sim.{ext}"
        shutil.copyfile(TARGET / probe.WORKER / "release" / name, SITE / name)


def scenarios(stage, exe):
    for key, _, kind, seed, difficulty in SCENARIOS:
        folder = OUT / "maps" / key
        folder.mkdir(parents=True, exist_ok=True)
        probe.command(*sim.command(exe, stage, [
            "--ai", "1", "--keep-human", "--human-defeat", "--seed", str(seed), "--engine", "ageofai",
            "--cheats", "none", "--difficulty", difficulty, "--map-size", "Tiny", "--map-type", kind,
            "--game-seconds", "12", "--save-at", f"1000={folder / 'start.ees'}",
            "--checksum-trace", str(folder / "full.txt"),
        ]))


def publish(blob, suffix):
    digest = hashlib.sha256(blob).hexdigest()
    path = ASSETS / f"{digest}.{suffix}"
    if not path.exists() or path.stat().st_size != len(blob):
        path.write_bytes(blob)
    return path.name


def packs(data):
    """Split at file boundaries. No deploy-time compression or special server required."""
    blocks = []
    files = []
    payload = bytearray()

    def flush():
        blob = gzip.compress(payload, compresslevel=4, mtime=0)
        blocks.append(dict(name=publish(blob, "pack"), bytes=len(blob), files=files.copy()))
        files.clear()
        payload.clear()

    for name, path in sorted(probe.catalog_files(data).items()):
        if len(payload) + path.stat().st_size > 8 << 20 and files:
            flush()
        blob = path.read_bytes()
        files.append([name, len(blob)])
        payload.extend(blob)
    if files:
        flush()
    print("Simulation", len(blocks), "parts,", sum(b["bytes"] for b in blocks), "bytes")
    return blocks


def catalog(data, url):
    if url != "./assets/" and (urlsplit(url).scheme != "https" or not url.endswith("/")):
        raise SystemExit("--assets needs an HTTPS directory URL ending in /")
    maps = []
    for key, title, kind, seed, difficulty in SCENARIOS:
        blob = (OUT / "maps" / key / "start.ees").read_bytes()
        maps.append(dict(key=key, title=title, kind=kind, seed=seed, difficulty=difficulty,
                         name=publish(blob, "ees")))
    doc = dict(assets=url, maps=maps, parts=packs(data))
    (SITE / "match.json").write_text(json.dumps(doc, separators=(",", ":")), encoding="utf-8")


def server(port):
    class Static(SimpleHTTPRequestHandler):
        def log_request(self, code="-", size="-"):
            if str(code) not in {"200", "304"}:
                super().log_request(code, size)
    return ThreadingHTTPServer(("127.0.0.1", port), partial(Static, directory=str(SITE)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "serve", "test"])
    parser.add_argument("--port", type=int, default=8787)
    parser.add_argument("--assets", default="./assets/")
    parser.add_argument("--data", default="open")
    parser.add_argument("--exe", type=Path, help="existing native ee-sim used for generating starts")
    parser.add_argument("--only", nargs="+", choices=["worker", "maps", "catalog", "shell"])
    args = parser.parse_args()
    os.chdir(ROOT)
    if args.action == "build":
        ASSETS.mkdir(parents=True, exist_ok=True)
        parts = set(args.only or ("worker", "maps", "catalog", "shell"))
        if "worker" in parts:
            build_worker()
        if parts & {"maps", "catalog"}:
            stage = sim.prepare(args.data, "web-client")
            if "maps" in parts:
                exe = args.exe
                if exe is None:
                    probe.command("cargo", "build", "--locked", "-p", "ee_game", "--bin", "ee-sim")
                    exe = probe.cargo_target() / "debug" / ("ee-sim.exe" if os.name == "nt" else "ee-sim")
                scenarios(stage, exe.resolve(strict=True))
            catalog(stage / "Data", args.assets)
        if "shell" in parts:
            shutil.copyfile(HERE / "client/worker.js", SITE / "worker.js")
        print(SITE)
    elif args.action == "serve":
        print(f"http://127.0.0.1:{args.port}/", flush=True)
        with server(args.port) as site:
            site.serve_forever()
    else:
        with server(0) as site:
            probe.run_test(site, "client/worker-test.cjs", OUT)


if __name__ == "__main__":
    main()
