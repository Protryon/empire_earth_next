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
MAPS = [
    ("valley", "Green Valley", "Continental", 2),
    ("plains", "Open Plains", "Plains", 77),
    ("isles", "Twin Shores", "Large Islands", 42),
    ("ridge", "The Highlands", "Highlands", 10),
]
OPPONENTS = {"classic_lua": "Classic", "ageofai": "Age of AI"}


def settings(data, duel=False):
    epochs = media.epoch_names(data)
    for code, title, kind, seed in MAPS:
        for age, label in enumerate(epochs):
            if duel:
                yield dict(key=f"duel-{code}-{age}", title=title, kind=kind, seed=seed, age=age, epoch=label)
                continue
            for difficulty in ("Medium", "Easy", "Hard"):
                base = code if age == 0 and difficulty == "Medium" else f"{code}-{age}-{difficulty.lower()}"
                for engine, opponent in OPPONENTS.items():
                    key = base if engine == "ageofai" else f"{base}-classic"
                    yield dict(key=key, title=title, kind=kind, seed=seed, difficulty=difficulty, age=age,
                               epoch=label, engine=engine, opponent=opponent)


def build_worker():
    env = probe.emscripten_env()
    env.update(CARGO_PROFILE_RELEASE_LTO="off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS="32",
               CARGO_PROFILE_RELEASE_DEBUG="0", CARGO_PROFILE_RELEASE_OPT_LEVEL="2",
               CARGO_PROFILE_RELEASE_INCREMENTAL="true")
    flags = ["SUPPORT_LONGJMP=wasm", "STACK_SIZE=16777216", "ALLOW_MEMORY_GROWTH=1",
             "MODULARIZE=1", "EXPORT_NAME=createSimulation", "ENVIRONMENT=worker,node",
             "EXPORTED_RUNTIME_METHODS=FS"]
    probe.command("cargo", "rustc", "--locked", "--target", probe.WORKER, "--target-dir", TARGET,
                  "--release", "-p", "ee_web_sim", "--bin", "ee_web_sim", "--", *[f"-Clink-arg=-s{f}" for f in flags],
                  "-Clink-arg=-O1", env=env)
    for ext in ("js", "wasm"):
        name = f"ee_web_sim.{ext}"
        shutil.copyfile(TARGET / probe.WORKER / "release" / name, SITE / name)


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


def file_hash(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def scenarios(stage, exe, parts, choices):
    """Cache only exact openings from this executable, catalog and set of options."""
    generator = [file_hash(exe), [p["name"] for p in parts]]
    reused = 0
    for index, item in enumerate(choices):
        folder = OUT / "maps" / item["key"]
        folder.mkdir(parents=True, exist_ok=True)
        seats = (["--ai", "1", "--keep-human", "--human-defeat", "--seed", str(item["seed"]), "--engine", item["engine"]]
                 if "engine" in item else ["--two-humans", "--seed", str(item["seed"])])
        args = [
            *seats, "--cheats", "none", "--difficulty", item.get("difficulty", "Medium"), "--map-size", "Tiny", "--map-type", item["kind"],
            "--lobby", f"183=#{item['age']}", "--game-seconds", "6",
        ]
        save, trace = folder / "start.ees", folder / "full.txt"
        receipt = folder / "build.json"
        key = hashlib.sha256(json.dumps([generator, args, "--save-at=1000"]).encode()).hexdigest()
        if (receipt.is_file() and save.is_file() and trace.is_file()
                and receipt.read_text() == json.dumps([key, file_hash(save), file_hash(trace)])):
            reused += 1
            continue
        print(f"[{index + 1}/{len(choices)}] {item['key']}", flush=True)
        with tempfile.TemporaryDirectory(dir=folder) as tmp:
            opening, reference = Path(tmp) / save.name, Path(tmp) / trace.name
            cmd = sim.command(exe, stage, [*args, "--save-at", f"1000={opening}", "--checksum-trace", str(reference)])
            result = subprocess.run(cmd, capture_output=True, timeout=180)
            if result.returncode or not opening.is_file() or not reference.is_file():
                raise SystemExit(f"Failed to generate {item['key']}: {result.stderr[-1500:].decode(errors='replace')}")
            opening.replace(save)
            reference.replace(trace)
        receipt.write_text(json.dumps([key, file_hash(save), file_hash(trace)]), encoding="ascii")
    print(f"Openings: {len(choices)} total, {reused} unchanged")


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


def catalog(stage, url, exe, generate):
    data = stage / "Data"
    if url != "./assets/" and (urlsplit(url).scheme != "https" or not url.endswith("/")):
        raise SystemExit("--assets needs an HTTPS directory URL ending in /")
    doc = dict(assets=url, parts=packs(data))
    for group in ("maps", "duels"):
        choices = list(settings(data, duel=group == "duels"))
        if group in generate:
            scenarios(stage, exe, doc["parts"], choices)
        doc[group] = []
        for item in choices:
            blob = (OUT / "maps" / item["key"] / "start.ees").read_bytes()
            doc[group].append(dict(**item, name=publish(blob, "ees"), bytes=len(blob)))
    (SITE / "match.json").write_text(json.dumps(doc, separators=(",", ":")), encoding="utf-8")


def verify():
    static_site.verify(SITE)


def compare_matches(data, exe):
    """Re-run exactly the browser orders against the same opening on native Rust."""
    for key in ("valley-0-easy.upgrades", "valley-5-easy.gates", "valley-12-easy.flight",
                "valley-12-easy.transport", "valley-5-easy.prophet", "valley-0-easy", "valley"):
        compare_trace(data, exe, key)
    for seat in (0, 1):
        compare_trace(data, exe, "duel-valley-0", seat)


def compare_trace(data, exe, key, seat=None):
    turns = json.loads((OUT / f"{key}.turns.json").read_text(encoding="utf-8"))
    save = OUT / "maps" / key.partition(".")[0] / "start.ees"
    args = [exe, data, save] + ([] if seat is None else [str(seat)])
    print("+", *args, flush=True)
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as game:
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
    parser.add_argument("--all-maps", action="store_true", help="also compare every start to EE-SIM")
    parser.add_argument("--full-matches", action="store_true", help="win and lose against the AI and replay on native")
    parser.add_argument("--port", type=int, default=8787)
    parser.add_argument("--assets", default="./assets/")
    parser.add_argument("--upscale", type=Path, help="optional Textures-4x directory")
    parser.add_argument("--data", default="open")
    parser.add_argument("--exe", type=Path, help="existing native ee-sim used for generating starts")
    parser.add_argument("--only", nargs="+", choices=["worker", "maps", "duels", "catalog", "media", "page", "shell", "lobby"])
    args = parser.parse_args()
    os.chdir(ROOT)
    if args.action == "build":
        static_site.check_path(OUT)
        static_site.check_path(SITE)
        static_site.check_path(ASSETS)
        ASSETS.mkdir(parents=True, exist_ok=True)
        # A partial build can populate missing files but must never write through a link.
        list(static_site.inventory(SITE))
        parts = set(args.only or ("worker", "maps", "duels", "catalog", "media", "page", "shell", "lobby"))
        if "worker" in parts:
            build_worker()
        if parts & {"maps", "duels", "catalog", "media"}:
            stage = sim.prepare(args.data, "web-client")
            exe = None
            if parts & {"maps", "duels"}:
                exe = args.exe
                if exe is None:
                    probe.command("cargo", "build", "--locked", "-p", "ee_game", "--bin", "ee-sim")
                    exe = probe.cargo_target() / "debug" / ("ee-sim.exe" if os.name == "nt" else "ee-sim")
                exe = exe.resolve(strict=True)
            if parts & {"maps", "duels", "catalog"}:
                catalog(stage, args.assets, exe, parts)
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
        if not args.only or (complete and parts & {"maps", "duels", "catalog", "media"}):
            static_site.verify(SITE, archive=True)
    elif args.action == "verify":
        verify()
    elif args.action == "serve":
        print(f"http://127.0.0.1:{args.port}/", flush=True)
        with server(args.port) as site:
            site.serve_forever()
    else:
        verify()
        tests = [("worker", []), ("duel", []), ("network", []), ("controls", []), ("commands", []),
                 ("age", []), ("save", []), ("setup", []), ("mobile", []), ("settings", ["--autosave"] if args.full_matches else []),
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
