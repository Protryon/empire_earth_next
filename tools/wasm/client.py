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
import tempfile
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(1, str(ROOT / "tools"))
import media  # noqa: E402
import probe  # noqa: E402
import sim  # noqa: E402
import static_site  # noqa: E402

OUT = ROOT / "build/wasm-client"
SITE = OUT / "site"
TARGET = ROOT / "build/client-target"
ASSETS = SITE / "assets"


def build_worker():
    env = probe.emscripten_env()
    env.update(CARGO_PROFILE_RELEASE_LTO="off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS="32",
               CARGO_PROFILE_RELEASE_DEBUG="0", CARGO_PROFILE_RELEASE_OPT_LEVEL="2",
               CARGO_PROFILE_RELEASE_INCREMENTAL="true")
    flags = ["SUPPORT_LONGJMP=wasm", "STACK_SIZE=16777216", "ALLOW_MEMORY_GROWTH=1",
             "MODULARIZE=1", "EXPORT_NAME=createSimulation", "ENVIRONMENT=worker,node",
             "EXPORTED_RUNTIME_METHODS=FS"]
    probe.command("cargo", "rustc", "--locked", "--target", probe.WORKER, "--target-dir", TARGET,
                  "--release", "-p", "ee_game", "--bin", "ee-aoc", "--", *[f"-Clink-arg=-s{f}" for f in flags],
                  "-Clink-arg=-O1", env=env)
    package_worker(TARGET / probe.WORKER / "release")


def package_worker(directory):
    # Rust normalizes the hyphen in the secondary wasm output name.
    shutil.copyfile(directory / "ee-aoc.js", SITE / "ee_web_sim.js")
    # The full map generator can exceed the 25 MiB per-file hosting limit.
    wasm = (directory / "ee_aoc.wasm").read_bytes()
    (SITE / "ee_web_sim.pack").write_bytes(gzip.compress(wasm, compresslevel=6, mtime=0))


def build_lobby():
    # Kept out of the static site. Only the Worker needs server-side rules.
    probe.command("cargo", "build", "--release", "--target", probe.PAGE, "-p", "ee_lobby_edge", "--locked")
    bindgen = shutil.which("wasm-bindgen", path=str(probe.TOOLS / "bin")) or "wasm-bindgen"
    probe.command(bindgen, "--target", "web", "--out-dir", HERE / "lobby/generated", "--out-name", "edge",
                  "--no-typescript", probe.cargo_target() / probe.PAGE / "release/ee_lobby_edge.wasm")


def build_page():
    probe.command("cargo", "build", "--release", "--target", probe.PAGE, "-p", "ee_web", "--locked")
    bindgen = shutil.which("wasm-bindgen", path=str(probe.TOOLS / "bin")) or "wasm-bindgen"
    probe.command(bindgen, "--target", "web", "--out-dir", SITE, "--out-name", "client", "--no-typescript",
                  probe.cargo_target() / probe.PAGE / "release/ee_web.wasm")


def desktop_setup(stage, exe, language=None):
    """Read an untouched native Random Map Setup form. No generated world is published."""
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()
        setup = folder / "setup.json"
        args = ["--ai", "1", "--keep-human", "--human-defeat", "--desktop-defaults",
                "--export-setup", str(setup), "--game-seconds", "1"]
        config = folder / "config.yaml"
        if language:
            config.write_text(f"language: {json.dumps(language)}\n", encoding="utf-8")
        cmd = sim.command(exe, stage, args, config=config)
        result = subprocess.run(cmd, capture_output=True, timeout=180)
        if result.returncode or not setup.is_file():
            raise SystemExit(f"Failed to read native setup: {result.stderr[-1500:].decode(errors='replace')}")
        return json.loads(setup.read_bytes())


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
        blocks.append(dict(name=publish(blob, "pack"), bytes=len(blob), files=files.copy(),
                           unpacked=hashlib.sha256(payload).hexdigest()))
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


def language_asset(data):
    blob = gzip.compress(data, compresslevel=4, mtime=0)
    return dict(name=publish(blob, "pack"), bytes=len(blob))


def language_assets(stage, exe, defaults):
    """Ship the same settings list, but download just one translation and its fonts.
    These files never enter the multiplayer fingerprint or the save data ID.
    """
    data = stage / "Data"
    metadata, translations = {}, {}
    for folder in sorted((data / "lang").iterdir()):
        tag = folder.name
        if not re.fullmatch(r"[A-Za-z0-9-]{1,63}", tag) or not (folder / "strings.csv").is_file():
            continue
        metadata[tag] = (folder / "language.yaml").read_text(encoding="utf-8")
        if tag == "en":
            continue
        setup = desktop_setup(stage, exe, tag)
        snapshot = setup.pop("snapshot")
        # Classic has a localized name in the LAN/crossplay computer menu.
        # Keep checking the actual engines, ordering and difficulty rules.
        ai_names = []
        for (_, ai), (_, default) in zip(setup["network_ais"], defaults["network_ais"], strict=True):
            ai_names.append(ai["name"])
            ai["name"] = default["name"]
        if setup != {k: v for k, v in defaults.items() if k != "snapshot"}:
            raise SystemExit(f"{tag} changed the game setup data")
        lobby = folder / "lobby.csv"
        pack = dict(snapshot=snapshot, aiNames=ai_names, strings=(folder / "strings.csv").read_text(encoding="utf-8"),
                    lobby=lobby.read_text(encoding="utf-8") if lobby.is_file() else None)
        translations[tag] = language_asset(json.dumps(pack, ensure_ascii=False, separators=(",", ":")).encode())
    fonts = {}
    for region in ("KR", "SC", "TC"):
        for weight in ("Regular", "Bold"):
            font = data / "Fonts" / f"NotoSans{region}-{weight}.otf"
            if font.is_file():
                fonts[font.name] = language_asset(font.read_bytes())
    license_text = (data / "Fonts/NotoSansCJK-LICENSE.txt").read_text(encoding="utf-8") if fonts else None
    return dict(metadata=metadata, translations=translations, fonts=fonts, fontLicense=license_text)


def catalog(stage, url, exe):
    if url != "./assets/" and (urlsplit(url).scheme != "https" or not url.endswith("/")):
        raise SystemExit("--assets needs an HTTPS directory URL ending in /")
    doc = dict(assets=url, parts=packs(stage / "Data"), setup=desktop_setup(stage, exe))
    doc["languages"] = language_assets(stage, exe, doc["setup"])
    (SITE / "match.json").write_text(json.dumps(doc, separators=(",", ":")), encoding="utf-8")


def verify():
    static_site.verify(SITE)


def compare_defaults(stage, exe):
    """Check a new Classic game against the regular desktop driver, outside crossplay."""
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()
        trace = folder / "trace.txt"
        setup = folder / "setup.json"
        seed = "2"
        args = ["--ai", "1", "--keep-human", "--human-defeat", "--desktop-defaults",
                "--seed", seed, "--game-seconds", "330", "--checksum-trace", str(trace),
                "--export-setup", str(setup)]
        cmd = sim.command(exe, stage, args, config=folder / "config.yaml")
        subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, timeout=180)
        if json.loads(setup.read_bytes()) != json.loads((SITE / "match.json").read_bytes())["setup"]:
            raise SystemExit("The browser setup differs from a fresh desktop setup")
        with server(0) as site:
            probe.run_test(site, "client/defaults-test.cjs", trace, seed)


def compare_matches(stage, exe):
    """Generate the same game locally on desktop and replay each browser order."""
    for key in ("upgrades", "gates", "flight", "transport", "prophet", "Victory", "Defeat"):
        compare_trace(stage, exe, key)
    for seat in (0, 1):
        compare_trace(stage, exe, "duel", seat)
    for seat in (0, 8, 15):
        compare_trace(stage, exe, "sixteen", seat)


def compare_trace(stage, exe, key, seat=None):
    tape = json.loads((OUT / f"{key}.turns.json").read_text(encoding="utf-8"))
    start, turns = tape["start"], tape["journal"]
    args = [exe, "--match-replay"]
    print("+", *args, key, flush=True)
    with subprocess.Popen(args, cwd=stage, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as game:
        game.stdin.write(json.dumps(dict(start=start, seat=seat)).encode() + b"\n")
        try:
            for index, turn in enumerate(turns):
                game.stdin.write(json.dumps(turn["request"]).encode() + b"\n")
                game.stdin.flush()
                reply = json.loads(game.stdout.readline())
                if "error" in reply:
                    raise SystemExit(f"{key} turn {index}: {reply['error']}")
                frame = reply["frame"]
                if seat is not None:
                    turn["result"] = turn["results"][seat]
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

        def handle(self):
            # Browser cancellation may interrupt a download or a keep-alive read.
            try:
                super().handle()
            except (ConnectionResetError, ConnectionAbortedError, BrokenPipeError):
                pass

        def log_request(self, code="-", size="-"):
            if str(code) not in {"200", "304"}:
                super().log_request(code, size)
    return LocalServer(("127.0.0.1", port), partial(Static, directory=str(SITE)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "serve", "test", "verify"])
    parser.add_argument("--all-maps", action="store_true", help="exercise every installed map generator")
    parser.add_argument("--full-matches", action="store_true", help="win and lose against the AI and replay on native")
    parser.add_argument("--port", type=int, default=8787)
    parser.add_argument("--assets", default="./assets/")
    parser.add_argument("--upscale", type=Path, help="optional Textures-4x directory")
    parser.add_argument("--data", default="open")
    parser.add_argument("--exe", type=Path, help="native ee-sim for setup export or a desktop/browser comparison during test")
    parser.add_argument("--only", nargs="+", choices=["worker", "catalog", "media", "page", "shell", "lobby"])
    args = parser.parse_args()
    os.chdir(ROOT)
    if args.action == "build":
        static_site.check_path(OUT)
        static_site.check_path(SITE)
        static_site.check_path(ASSETS)
        ASSETS.mkdir(parents=True, exist_ok=True)
        # A partial build can populate missing files but must never write through a link.
        list(static_site.inventory(SITE))
        parts = set(args.only or ("worker", "catalog", "media", "page", "shell", "lobby"))
        if "worker" in parts:
            build_worker()
        if parts & {"catalog", "media"}:
            stage = sim.prepare(args.data, "web-client")
            if "catalog" in parts:
                exe = args.exe
                if exe is None:
                    probe.command("cargo", "build", "--locked", "-p", "ee_game", "--bin", "ee-sim")
                    exe = probe.cargo_target() / "debug" / ("ee-sim.exe" if os.name == "nt" else "ee-sim")
                exe = exe.resolve(strict=True)
                catalog(stage, args.assets, exe)
            if "media" in parts:
                data = stage / "Data"
                media.build(data, media.upscale_dir(data, sim.main_checkout(), args.upscale), SITE)
        if "lobby" in parts:
            build_lobby()
        if "page" in parts:
            build_page()
        if "shell" in parts:
            for name in ["index.html", "style.css", "host.js", "ui.js", "multiplayer.js", "network.js", "saves.js", "worker.js", "_headers"]:
                shutil.copyfile(HERE / "client" / name, SITE / name)
            shutil.copyfile(HERE / "site/decode-worker.js", SITE / "decode-worker.js")
        print(SITE)
        complete = all((SITE / name).is_file() for name in static_site.SHELL)
        if complete:
            static_site.seal(SITE)
        if not args.only or (complete and parts & {"catalog", "media"}):
            static_site.verify(SITE, archive=True)
    elif args.action == "verify":
        verify()
    elif args.action == "serve":
        print(f"http://127.0.0.1:{args.port}/", flush=True)
        with server(args.port) as site:
            site.serve_forever()
    else:
        verify()
        if args.exe:
            compare_defaults(sim.prepare(args.data, "web-client"), args.exe.resolve(strict=True))
        tests = [("worker", []), ("duel", []), ("sixteen", []), ("network", []), ("controls", []), ("commands", []),
                 ("age", []), ("civilization", []), ("diplomacy", []), ("save", ["--timers"] if args.full_matches else []), ("setup", []), ("preferences", []), ("cheats", []),
                 ("mobile", []), ("language", []), ("settings", ["--autosave"] if args.full_matches else []),
                 ("audio", []), ("play", []), ("play", ["--gl"]), ("library", [])]
        if args.all_maps:
            tests.append(("maps", []))
        if args.full_matches:
            tests.append(("match", []))
        for name, flags in tests:
            with server(0) as site:
                probe.run_test(site, f"client/{name}-test.cjs", OUT, *flags)
        if args.full_matches:
            probe.command("cargo", "build", "--release", "--locked", "-p", "ee_game", "--bin", "ee-aoc")
            native = probe.cargo_target() / "release" / ("ee-aoc.exe" if os.name == "nt" else "ee-aoc")
            compare_matches(sim.prepare(args.data, "web-client"), native.resolve())


if __name__ == "__main__":
    main()
