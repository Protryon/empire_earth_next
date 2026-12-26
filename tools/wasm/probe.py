"""Build the native/WASM experiments, then serve or test them on loopback."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "build/wasm"
SITE = OUT / "site"
TOOLS = ROOT / "build/wasm-tools"
PAGE = "wasm32-unknown-unknown"
WORKER = "wasm32-unknown-emscripten"
DATA_PICTURES = {"colorpalette", "waterpalette", "volcano"}


def command(*args, env=None, capture=False):
    print("+", *args, flush=True)
    return subprocess.run(args, cwd=ROOT, env=env, check=True, text=True,
                          stdout=subprocess.PIPE if capture else None).stdout


def cargo_target():
    metadata = command("cargo", "metadata", "--locked", "--format-version=1", "--no-deps", capture=True)
    return Path(json.loads(metadata)["target_directory"])


def emscripten_env():
    env = os.environ.copy()
    sdk = Path(env.get("EMSDK", TOOLS / "emsdk"))
    if (sdk / ".emscripten").is_file():
        env.update(EMSDK=str(sdk), EM_CONFIG=str(sdk / ".emscripten"))
        env["PATH"] = os.pathsep.join([str(sdk / "upstream/emscripten"), str(sdk), env["PATH"]])
    if os.name == "nt" and shutil.which("emcc.exe", path=env["PATH"]):
        env.update(CC_wasm32_unknown_emscripten="emcc.exe", AR_wasm32_unknown_emscripten="emar.exe",
                   CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER="emcc.exe")
    return env


def node_tests(*, fixtures):
    """Keep the Node linker flags and runner separate from the browser builds."""
    env = emscripten_env()
    flags = ["SUPPORT_LONGJMP=wasm", "STACK_SIZE=8388608", "ALLOW_MEMORY_GROWTH=1",
             "ENVIRONMENT=node", "EXIT_RUNTIME=1", "MODULARIZE=1", "EXPORTED_RUNTIME_METHODS=FS"]
    runner = ["node", (HERE / "core.cjs").as_posix()]
    if not fixtures:
        runner.append("--no-fixtures")
    env.update(CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS=" ".join(f"-Clink-arg=-s{f}" for f in flags),
               CARGO_PROFILE_TEST_DEBUG="0", CARGO_PROFILE_TEST_INCREMENTAL="false")
    test = ["cargo", "test", "--locked", "--target", WORKER, "--target-dir", cargo_target() / "wasm-id-tests",
            "--config", f"target.{WORKER}.runner={json.dumps(runner)}", "--features", "ee_sim/test-rng"]
    return test, env


def test_ids():
    """Run the focused checks without game data or a browser."""
    test, env = node_tests(fixtures=False)
    command(*test, "-p", "ee_data", "-p", "ee_sim", "--lib", "--no-fail-fast", "--", "--test-threads=1",
            "keys::tests", "tables::simulation_data::tests", "ids::tests", "world::handle_map::tests",
            "records::tests::the_records_are_plain_c_layouts", "world::unit_class_fields::links_tests",
            "world::stats_fields::", "world::unit_fields::tests::behavior_ids", "native_header::tests",
            "native_player_state::tests", "native_computer::tests",
            "geom::graphic_store::tests::the_keys_of_a_table", "world::unit::tests::units_saved_id",
            "two_worlds_sharing_player_town_and_herd_handles_stay_isolated",
            "independent_owners_with_matching_ids_isolate_stores_notes_and_reentry", env=env)
    command(*test, "-p", "ee_sim", "--test", "standalone_units", "--", "--test-threads=1", env=env)


def test_core():
    """Run the wider single-threaded suite using checkout files in Emscripten's memory filesystem."""
    test, env = node_tests(fixtures=True)
    threaded = [
        "media::tests::a_later_user_and_a_change_wait_while_the_first_loads",
        "media::tests::a_user_who_comes_during_the_unload_loads_again",
        "media::tests::an_unload_can_release_a_medium_that_is_loading",
        "app::capture::tests::a_connected_writer_gets_every_record_in_order_and_ends_with_the_recording",
        "app::capture::tests::effect_sweep_filters_are_local_to_the_recording_and_end_after_the_sweep",
        "app::capture::tests::records_and_filters",
        "app::capture::tests::records_keep_their_session_and_apply_filters_at_commit",
        "cp::place_capture::tests::only_the_outermost_scope_of_a_kind_records",
        "netmsg::session::tests::a_player_leaves_while_the_server_delivers_a_tick",
        "units::physics_save::tests::an_edit_commits_whole_and_input_during_it_follows_that_commit",
        "units::physics_save::tests::daylight_delivery_during_a_clock_edit_follows_that_commit_without_waiting",
        "units::player_econ::tests::another_thread_does_not_record",
        "world::appended::entries_stay_in_place_and_in_order",
    ]
    heap = [
        "ai::lua_host::tests::part_b_as_the_cpp",
        "ai::units_lua::tests::helpers_as_the_cpp",
    ]
    print(f"The desktop gate covers {len(threaded)} OS thread tests and {len(heap)} exact Lua heap snapshots "
          "excluded from this worker run.")
    command(*test, "-p", "ee_data", "-p", "ee_sim", "--lib", "--test", "standalone_units",
            "--no-fail-fast", "--", "--test-threads=1", "--quiet", "--exact",
            *(arg for name in threaded + heap for arg in ("--skip", name)), env=env)


def worker(target, package, example, export, stack, *extra):
    env = emscripten_env()
    flags = ["SUPPORT_LONGJMP=wasm", f"STACK_SIZE={stack}", "ALLOW_MEMORY_GROWTH=1",
             "MODULARIZE=1", f"EXPORT_NAME={export}", "ENVIRONMENT=worker", *extra]
    command("cargo", "rustc", "--locked", "--release", "-p", package, "--example", example,
            "--target", WORKER, "--", *[f"-Clink-arg=-s{f}" for f in flags], env=env)
    for ext in ("js", "wasm"):
        shutil.copyfile(target / WORKER / "release/examples" / f"{example}.{ext}", SITE / f"{example}.{ext}")


def build():
    target = cargo_target()
    native = command("cargo", "run", "--locked", "--release", "-p", "ee_lua",
                     "--example", "wasm_probe", capture=True).strip()
    print(native)
    (OUT / "native.txt").write_text(native, encoding="utf-8")
    worker(target, "ee_lua", "wasm_probe", "createLuaProbe", 2 << 20)
    command("cargo", "build", "--locked", "--release", "-p", "ee_web_probe", "--target", PAGE)
    bindgen = shutil.which("wasm-bindgen", path=str(TOOLS / "bin")) or "wasm-bindgen"
    command(bindgen, "--target", "web", "--out-dir", SITE, "--out-name", "client", "--no-typescript",
            target / PAGE / "release/ee_web_probe.wasm")


def dimensions(header):
    if len(header) < 24 or not header.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"):
        raise ValueError("expected a PNG with an IHDR")
    return struct.unpack(">II", header[16:24])


def asset_metadata(blob):
    return {"sha256": hashlib.sha256(blob).hexdigest(), "bytes": len(blob)}


def animations(originals):
    """The game's frames are name, name@1, name@2, ... in numeric order."""
    grouped = {}
    for name in originals:
        base, sep, suffix = name.rpartition("@")
        if sep and suffix.isdecimal():
            grouped.setdefault(base, set()).add(name)
    result = {}
    for base, frames in sorted(grouped.items()):
        ordered = [f"{base}@{i}" for i in range(1, len(frames) + 1)]
        if base not in originals or set(ordered) != frames:
            raise SystemExit(f"Missing or invalid original frame for {base}")
        result[base] = [base, *ordered]
    return result


def write_catalog(packs):
    """Dry run for two independently cacheable R2 indexes. Leave PNGs in place."""
    groups = animations(packs[0])
    directory = OUT / "catalog"
    directory.mkdir(parents=True, exist_ok=True)
    index = {"schema": 1}
    for tier, files in zip(("original", "4x"), packs, strict=True):
        if not files:
            continue
        excluded = set()
        if tier == "4x":
            excluded.update(DATA_PICTURES)
            for base, frames in groups.items():
                # A partial animation must stay at its original resolution.
                if base in DATA_PICTURES or any(name not in files for name in frames):
                    excluded.update(frames)
        entries = {}
        objects = {}
        for stem, (path, width, height) in sorted(files.items()):
            if stem in excluded:
                continue
            png = path.read_bytes()
            meta = asset_metadata(png)
            entries[stem] = {"width": width, "height": height, **meta}
            objects[meta["sha256"]] = len(png)
        if not entries:
            continue
        active = {base: frames for base, frames in groups.items() if base in entries}
        blob = json.dumps({"schema": 1, "tier": tier, "files": entries, "animations": active},
                          sort_keys=True, separators=(",", ":")).encode()
        index[tier] = asset_metadata(blob)
        (directory / (index[tier]["sha256"] + ".json")).write_bytes(blob)
        compressed = gzip.compress(blob, compresslevel=6, mtime=0)
        print(f"{tier}: {len(entries):,} entries, {len(active):,} animations, {len(objects):,} distinct PNGs "
              f"({sum(objects.values()) / 2**20:,.2f} MiB), "
              f"index {len(blob):,} bytes ({len(compressed):,} gzip)")
    (directory / "index.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")


def inventory(data, catalog):
    """Measure the installed PNGs without decoding or copying either pack."""
    packs = []
    for name in ("Textures", "Textures-4x"):
        files = {}
        total = 0
        for path in (data / name).glob("*.[pP][nN][gG]"):
            stem = path.stem.lower()
            if stem in files:
                raise SystemExit(f"Duplicate logical name in {name}: {stem}")
            with path.open("rb") as source:
                files[stem] = (path, *dimensions(source.read(24)))
            total += path.stat().st_size
        decoded = sum(w * h * 4 for _, w, h in files.values())
        print(f"{name}: {len(files):,} files, {total / 2**20:,.2f} MiB PNG, {decoded / 2**20:,.2f} MiB RGBA")
        packs.append(files)
    original, high = packs
    mismatches = [k for k, (_, w, h) in original.items() if k in high and high[k][1:] != (4 * w, 4 * h)]
    print(f"Original only: {len(original.keys() - high.keys())}, 4x only: {len(high.keys() - original.keys())}, "
          f"wrong scale: {len(mismatches)}")
    if not original or high.keys() - original.keys() or mismatches:
        raise SystemExit("Missing originals or invalid dimensions")
    if catalog:
        write_catalog(packs)


def stage_texture(data, name):
    if not re.fullmatch(r"[\w @.-]+", name) or name in (".", ".."):
        raise SystemExit("--texture expects a PNG stem, e.g. basegrass_1_1")
    original = (data / "Textures" / f"{name}.png").read_bytes()
    width, height = dimensions(original)
    files = {}

    def asset(tier, png):
        meta = asset_metadata(png)
        files[f"/{tier}/{meta['sha256']}.png"] = png
        return meta

    entry = {"name": name, "width": width, "height": height, "original": asset("original", original)}
    high = data / "Textures-4x" / f"{name}.png"
    if high.is_file() and name.lower() not in DATA_PICTURES:
        png = high.read_bytes()
        if dimensions(png) != (width * 4, height * 4):
            raise SystemExit("Selected texture does not have a 4x match")
        entry["upscale"] = asset("4x", png)
    files["/manifest.json"] = json.dumps(entry).encode()
    return files


def server(files, origin=None):
    """An explicit allowlist only. Never serve the checkout or a media directory."""
    media_types = {".wasm": "application/wasm", ".js": "text/javascript", ".html": "text/html",
                   ".css": "text/css", ".json": "application/json", ".png": "image/png", ".ttf": "font/ttf",
                   ".request": "application/octet-stream", ".csv": "text/csv", ".yaml": "application/yaml"}

    class Handler(BaseHTTPRequestHandler):
        def do_HEAD(self):
            self.do_GET()

        def do_GET(self):
            path = urlsplit(self.path).path
            if path not in files:
                self.send_error(404)
                return
            data = files[path]
            self.send_response(200)
            if origin:
                self.send_header("Access-Control-Allow-Origin", origin)
                self.send_header("Timing-Allow-Origin", origin)
            self.send_header("Content-Type", media_types[Path(path).suffix] if path != "/" else "text/html")
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "public, max-age=31536000, immutable" if path.endswith(".png") else "no-store")
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(data)

        def log_message(self, *args):
            pass

    return ThreadingHTTPServer(("127.0.0.1", 0), Handler)


def site_files(font, assets):
    files = {"/" + p.name: p.read_bytes() for p in (HERE / "site").iterdir() if p.is_file()}
    files["/"] = files["/index.html"]
    for name in ("client.js", "client_bg.wasm", "wasm_probe.js", "wasm_probe.wasm"):
        files["/" + name] = (SITE / name).read_bytes()
    files["/font.ttf"] = font.read_bytes()
    files["/config.json"] = json.dumps({"assets": assets}).encode()
    return files


def run_test(site, script, *args):
    env = os.environ.copy()
    env["NODE_PATH"] = os.pathsep.join(filter(None, [str(TOOLS / "node_modules"), env.get("NODE_PATH")]))
    if (TOOLS / "browsers").exists():
        env.setdefault("PLAYWRIGHT_BROWSERS_PATH", str(TOOLS / "browsers"))
    threading.Thread(target=site.serve_forever, daemon=True).start()
    try:
        command("node", HERE / script, f"http://127.0.0.1:{site.server_port}/", *args, env=env)
    finally:
        site.shutdown()


def build_sim():
    fixtures = OUT / "fixtures"
    native = command("cargo", "run", "--locked", "--release", "-p", "ee_sim", "--example",
                     "standalone_physics", "--", "--export-worker-fixtures", fixtures, capture=True)
    print(native)
    (fixtures / "native.txt").write_text(native, encoding="utf-8")
    worker(cargo_target(), "ee_sim", "standalone_physics", "createSimProbe", 8 << 20,
           "EXPORTED_RUNTIME_METHODS=FS")


def sim_files():
    files = {"/sim-worker.js": (HERE / "sim-worker.js").read_bytes()}
    for name in ("standalone_physics.js", "standalone_physics.wasm"):
        files["/" + name] = (SITE / name).read_bytes()
    for name in ("language.yaml", "strings.csv"):
        files["/Data/lang/en/" + name] = (ROOT / "data/lang/en" / name).read_bytes()
    return files


def simulate():
    fixtures = OUT / "fixtures"
    files = sim_files()
    files["/"] = b"<!doctype html><title>Simulation worker</title>"
    cases = []
    for name, ticks in (("physics", [24, 1027, 3072, 4096]), ("scenario", [8, 12, 24, 1027, 3072, 4096])):
        for start, end in zip(ticks, ticks[1:]):
            case = f"{name}-{start}-{end}"
            cases.append(case)
            files[f"/{case}.request"] = (fixtures / f"{case}.request").read_bytes()
    with server(files) as site:
        run_test(site, "sim.cjs", fixtures, *cases)


def catalog_files(root):
    """The standalone catalog's allowlist, shared by replay and live workers."""
    root = root.resolve(strict=True)
    selected = [root / "ai/ais.json", root / "lang/en/language.yaml", root / "lang/en/strings.csv",
                root / "lang/en/lobby.csv", root / "Textures/colorpalette.png", root / "Textures/waterpalette.png"]
    for directory, extensions in [
        ("Random Map Scripts", {".rmv"}), ("Civilizations", {".civ", ".scc"}),
        ("db", {".csv", ".yaml"}), ("ai", {".lua"}), ("Unit AI Scripts", {".tai"}),
        ("Models", {".glb", ".gltf", ".bin"}),
    ]:
        folder = root / directory
        items = folder.rglob("*") if directory in {"ai", "Random Map Scripts"} else folder.iterdir()
        selected.extend(path for path in items if path.is_file() and path.suffix.lower() in extensions)
    entries = {}
    seen = set()
    for path in selected:
        name = "/Data/" + path.relative_to(root).as_posix()
        if not path.resolve(strict=True).is_relative_to(root) or name.casefold() in seen:
            raise SystemExit(f"Outside the Data directory or duplicate file name: {name}")
        seen.add(name.casefold())
        entries[name] = path
    return entries


def match_inputs(root, save, tape):
    """Mirror the standalone catalog's input files into the worker's in-memory filesystem."""
    entries = catalog_files(root)
    entries["/game.ees"] = save
    entries["/input.eeib"] = tape
    index, pack = [], bytearray()
    for name, path in sorted(entries.items()):
        data = path.read_bytes()
        index.append([name, len(data)])
        pack.extend(data)
    return index, pack


def recorded_match(args):
    data, save, tape = (path.resolve(strict=True) for path in (args.data, args.save, args.tape))
    target = cargo_target()
    if not args.skip_build:
        command("cargo", "build", "--locked", "--release", "-p", "ee_sim", "--example", "native_match")
        worker(target, "ee_sim", "native_match", "createMatchProbe", 8 << 20, "EXPORTED_RUNTIME_METHODS=FS")
    executable = "native_match.exe" if os.name == "nt" else "native_match"
    native = command(target / "release/examples" / executable, data, save, tape, capture=True)
    reference = OUT / "native-match.txt"
    reference.write_text(native, encoding="utf-8")
    index, pack = match_inputs(data, save, tape)
    print("Recorded match", len(index), "files,", len(pack), "bytes", flush=True)
    files = {
        "/": b"<!doctype html><title>Recorded match test</title>",
        "/match-worker.js": (HERE / "match-worker.js").read_bytes(),
        "/index.json": json.dumps(index).encode(),
        "/content.request": pack,
    }
    for name in ("native_match.js", "native_match.wasm"):
        files["/" + name] = (SITE / name).read_bytes()
    with server(files) as site:
        run_test(site, "match.cjs", reference)


def exercise(args, data, font):
    textures = stage_texture(data, args.texture)
    if args.action == "test" and "upscale" not in json.loads(textures["/manifest.json"]):
        raise SystemExit("Browser tests need a matching 4x PNG. Use serve to inspect an original-only asset.")
    files = {}
    with server(files) as site:
        origin = f"http://127.0.0.1:{site.server_port}"
        with server(textures, origin) as media:
            assets = f"http://127.0.0.1:{media.server_port}"
            files.update(site_files(font, assets))
            if args.with_sim:
                files.update(sim_files())
            print("Client", origin + "/", "textures", assets, flush=True)
            threading.Thread(target=media.serve_forever, daemon=True).start()
            try:
                if args.action == "serve":
                    site.serve_forever()
                else:
                    flags = ["--hardware"] if args.hardware else []
                    if args.with_sim:
                        flags.append("--with-sim")
                    run_test(site, "test.cjs", assets, OUT, *flags)
            finally:
                media.shutdown()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["inventory", "catalog", "build", "serve", "test", "sim", "ids", "core", "match"])
    parser.add_argument("--data", type=Path, help="Installed Data directory, or the staged Data used to record a match")
    parser.add_argument("--save", type=Path, help="Native EE-SIM save for match")
    parser.add_argument("--tape", type=Path, help="EEIT input recording from the same run for match")
    parser.add_argument("--texture", default="basegrass_1_1", help="Texture stem without .png")
    parser.add_argument("--font", type=Path, help="Path to LiberationSans-Regular.ttf")
    parser.add_argument("--skip-build", action="store_true", help="Reuse compiled binaries")
    parser.add_argument("--hardware", action="store_true", help="Require a non-fallback Chromium WebGPU adapter")
    parser.add_argument("--with-sim", action="store_true", help="Test the texture upgrade during a physics replay")
    args = parser.parse_args()
    if args.with_sim and args.action != "test":
        parser.error("--with-sim applies to test")
    if args.action == "match":
        if not (args.data and args.save and args.tape):
            parser.error("match requires --data DIR --save FILE --tape FILE from the same EE-SIM run")
        SITE.mkdir(parents=True, exist_ok=True)
        recorded_match(args)
        return
    if args.save or args.tape:
        parser.error("--save and --tape apply to match")
    if args.action == "ids":
        test_ids()
        return
    if args.action == "core":
        test_core()
        return
    if args.action in ("build", "serve", "test", "sim"):
        SITE.mkdir(parents=True, exist_ok=True)
    if (args.action == "sim" or args.with_sim) and not args.skip_build:
        build_sim()
    if args.action == "sim":
        simulate()
        return
    if args.action in ("build", "serve", "test") and not args.skip_build:
        build()
    if args.action == "build":
        return
    common = Path(command("git", "rev-parse", "--path-format=absolute", "--git-common-dir", capture=True).strip()).parent
    data = args.data or next((p / "data" for p in (ROOT, common) if (p / "data/Textures").is_dir()), common / "data")
    if args.action in ("inventory", "catalog"):
        inventory(data, args.action == "catalog")
        return
    toolchain = Path(os.environ.get("EE_TOOLCHAIN", common / "toolchain"))
    font = args.font or toolchain / "fonts/LiberationSans-Regular.ttf"
    exercise(args, data, font)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
    except OSError as error:
        sys.exit(f"{error}\nSee tools/wasm/README.md for dependencies and local data paths.")
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
