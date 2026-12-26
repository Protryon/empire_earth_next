"""Produce and exercise a static, self-contained browser skirmish client."""
import argparse
from functools import partial
import gzip
import hashlib
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(1, str(ROOT / "tools"))
import media  # noqa: E402
import probe  # noqa: E402
import sim  # noqa: E402

OUT = ROOT / "build/wasm-client"
SITE = OUT / "site"
TARGET = ROOT / "build/client-target"
ASSETS = SITE / "assets"
MAPS = [
    ("valley", "Green Valley", "Continental", 2),
    ("plains", "Open Plains", "Plains", 77),
    ("isles", "Twin Shores", "Large Islands", 42),
    ("ridge", "The Highlands", "Highlands", 10),
]
AGES = {0: "Prehistoric Age", 3: "Bronze Age", 5: "Middle Ages", 12: "Digital Age"}


def settings():
    for code, title, kind, seed in MAPS:
        for age, label in AGES.items():
            for difficulty in ("Medium", "Easy", "Hard"):
                key = code if age == 0 and difficulty == "Medium" else f"{code}-{age}-{difficulty.lower()}"
                yield dict(key=key, title=title, kind=kind, seed=seed, difficulty=difficulty, age=age, epoch=label)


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


def build_page():
    probe.command("cargo", "build", "--release", "--target", probe.PAGE, "-p", "ee_web", "--locked")
    bindgen = shutil.which("wasm-bindgen", path=str(probe.TOOLS / "bin")) or "wasm-bindgen"
    probe.command(bindgen, "--target", "web", "--out-dir", SITE, "--out-name", "client", "--no-typescript",
                  probe.cargo_target() / probe.PAGE / "release/ee_web.wasm")


def scenarios(stage, exe):
    for item in settings():
        folder = OUT / "maps" / item["key"]
        folder.mkdir(parents=True, exist_ok=True)
        probe.command(*sim.command(exe, stage, [
            "--ai", "1", "--keep-human", "--human-defeat", "--seed", str(item["seed"]), "--engine", "ageofai",
            "--cheats", "none", "--difficulty", item["difficulty"], "--map-size", "Tiny", "--map-type", item["kind"],
            "--lobby", f"183=#{item['age']}",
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
    for item in settings():
        blob = (OUT / "maps" / item["key"] / "start.ees").read_bytes()
        maps.append(dict(**item, name=publish(blob, "ees")))
    doc = dict(assets=url, maps=maps, parts=packs(data))
    (SITE / "match.json").write_text(json.dumps(doc, separators=(",", ":")), encoding="utf-8")


def verify():
    """Check what a static deployment would include, without contacting Cloudflare."""
    files = [p for p in SITE.rglob("*") if p.is_file()]
    shell = {"index.html", "host.js", "saves.js", "style.css", "_headers", "worker.js", "decode-worker.js",
             "client.js", "client_bg.wasm", "ee_web_sim.js", "ee_web_sim.wasm", "match.json", "media.json"}
    if not all((SITE / name).is_file() for name in shell):
        raise SystemExit("Incomplete browser build")
    if len(files) > 20_000:
        raise SystemExit("More than 20,000 static files")
    match = json.loads((SITE / "match.json").read_bytes())
    media_doc = json.loads((SITE / "media.json").read_bytes())
    expected = {item["name"] for item in match["parts"] + match["maps"]}
    for image in media_doc["images"].values():
        for key, directory in [("original", "original"), ("upscale", "4x")]:
            if key in image:
                expected.add(f"{directory}/{image[key]['sha256']}.png")
    for obj in media_doc["objects"].values():
        expected.update(f"audio/{obj[k]}.wav" for k in ("select", "confirm", "create") if obj[k])
    size = largest = 0
    for path in files:
        name = path.relative_to(SITE).as_posix()
        if path.is_symlink() or not path.resolve().is_relative_to(SITE.resolve()):
            raise SystemExit(f"Unexpected link {name}")
        length = path.stat().st_size
        if not length or length > 25 << 20:
            raise SystemExit(f"Empty file or larger than 25 MiB: {name}")
        size += length
        largest = max(largest, length)
        if name in shell:
            continue
        if not re.fullmatch(r"assets/(?:[0-9a-f]{64}\.(?:pack|ees)|(?:4x|original)/[0-9a-f]{64}\.png|audio/[0-9a-f]{64}\.wav)", name):
            raise SystemExit(f"Unexpected file in static site: {name}")
        if hashlib.sha256(path.read_bytes()).hexdigest() != path.stem:
            raise SystemExit(f"Checksum mismatch: {name}")
        expected.discard(path.relative_to(ASSETS).as_posix())
    if expected:
        raise SystemExit(f"Missing asset: {min(expected)}")
    print(f"PASS static site: {len(files):,} files, {size / 2**30:.3f} GiB, largest {largest / 2**20:.2f} MiB")


def compare_matches(data, exe):
    """Re-run exactly the browser orders against the same opening on native Rust."""
    for key in ("valley-0-easy.upgrades", "valley-5-easy.gates", "valley-12-easy.flight",
                "valley-12-easy.transport", "valley-5-easy.prophet", "valley-0-easy", "valley"):
        turns = json.loads((OUT / f"{key}.turns.json").read_text(encoding="utf-8"))
        save = OUT / "maps" / key.partition(".")[0] / "start.ees"
        print(f"+ {exe} {data} {save}", flush=True)
        with subprocess.Popen([exe, data, save], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as game:
            try:
                for index, turn in enumerate(turns):
                    game.stdin.write(json.dumps(turn["request"]).encode() + b"\n")
                    game.stdin.flush()
                    reply = json.loads(game.stdout.readline())
                    if "error" in reply:
                        raise SystemExit(f"{key} turn {index}: {reply['error']}")
                    frame = reply["frame"]
                    for field in ("pt", "ms", "inputs", "checksum", "result"):
                        if turn[field] != frame[field]:
                            raise SystemExit(f"{key} turn {index} at PT {turn['pt']}, {field}: "
                                             f"browser {turn[field]!r}, native {frame[field]!r}")
            finally:
                game.stdin.close()
        if game.returncode:
            raise SystemExit(f"Native worker failed ({game.returncode})")
        end = turns[-1]["result"] or f"PT {turns[-1]['pt']}"
        print(f"PASS {key} desktop/browser agreement for {len(turns)} samples through {end}", flush=True)


def server(port):
    class LocalServer(ThreadingHTTPServer):
        # A new HUD selection may fetch icons alongside the streamed textures.
        request_queue_size = 64

    class Static(SimpleHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def copyfile(self, source, outputfile):
            # Turning off 4x aborts in-flight texture transfers in the browser.
            try:
                super().copyfile(source, outputfile)
            except (ConnectionResetError, ConnectionAbortedError, BrokenPipeError):
                pass

        def log_request(self, code="-", size="-"):
            if str(code) not in {"200", "304"}:
                super().log_request(code, size)
    return LocalServer(("127.0.0.1", port), partial(Static, directory=str(SITE)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "serve", "test", "verify"])
    parser.add_argument("--all-maps", action="store_true", help="also compare every start to EE-SIM")
    parser.add_argument("--full-matches", action="store_true", help="win and lose against the AI and replay on native")
    parser.add_argument("--port", type=int, default=8787)
    parser.add_argument("--assets", default="./assets/")
    parser.add_argument("--upscale", type=Path, help="optional Textures-4x directory")
    parser.add_argument("--data", default="open")
    parser.add_argument("--exe", type=Path, help="existing native ee-sim used for generating starts")
    parser.add_argument("--only", nargs="+", choices=["worker", "maps", "catalog", "media", "page", "shell"])
    args = parser.parse_args()
    os.chdir(ROOT)
    if args.action == "build":
        ASSETS.mkdir(parents=True, exist_ok=True)
        parts = set(args.only or ("worker", "maps", "catalog", "media", "page", "shell"))
        if "worker" in parts:
            build_worker()
        if parts & {"maps", "catalog", "media"}:
            stage = sim.prepare(args.data, "web-client")
            if "maps" in parts:
                exe = args.exe
                if exe is None:
                    probe.command("cargo", "build", "--locked", "-p", "ee_game", "--bin", "ee-sim")
                    exe = probe.cargo_target() / "debug" / ("ee-sim.exe" if os.name == "nt" else "ee-sim")
                scenarios(stage, exe.resolve(strict=True))
            if parts & {"maps", "catalog"}:
                catalog(stage / "Data", args.assets)
            if "media" in parts:
                data = stage / "Data"
                media.build(data, media.upscale_dir(data, sim.main_checkout(), args.upscale), SITE)
        if "page" in parts:
            build_page()
        if "shell" in parts:
            for name in ["index.html", "style.css", "host.js", "saves.js", "worker.js", "_headers"]:
                shutil.copyfile(HERE / "client" / name, SITE / name)
            shutil.copyfile(HERE / "site/decode-worker.js", SITE / "decode-worker.js")
        print(SITE)
        if not args.only:
            verify()
    elif args.action == "verify":
        verify()
    elif args.action == "serve":
        print(f"http://127.0.0.1:{args.port}/", flush=True)
        with server(args.port) as site:
            site.serve_forever()
    else:
        verify()
        tests = [("worker", []), ("controls", []), ("commands", []), ("age", []), ("save", []),
                 ("play", []), ("play", ["--gl"]), ("library", [])]
        if args.all_maps:
            tests.append(("maps", []))
        if args.full_matches:
            tests.append(("match", []))
        for name, flags in tests:
            with server(0) as site:
                probe.run_test(site, f"client/{name}-test.cjs", OUT, *flags)
        if args.full_matches:
            probe.command("cargo", "build", "--locked", "-p", "ee_web_sim")
            native = probe.cargo_target() / "debug" / ("ee_web_sim.exe" if os.name == "nt" else "ee_web_sim")
            compare_matches(sim.prepare(args.data, "web-client") / "Data", native)


if __name__ == "__main__":
    main()
