"""Validate the exact Cloudflare deployment directory produced by client.py."""
import hashlib
import json
from pathlib import Path
import re
import tempfile


SHELL = frozenset({
    "index.html", "host.js", "ui.js", "multiplayer.js", "network.js", "saves.js", "style.css", "_headers", "worker.js", "decode-worker.js",
    "client.js", "client_bg.wasm", "ee_web_sim.js", "ee_web_sim.pack", "match.json", "media.json",
})
ASSET = re.compile(r"(?:[0-9a-f]{64}\.(?:pack|ees)|(?:4x|original)/[0-9a-f]{64}\.png|audio/[0-9a-f]{64}\.wav)")
LIMIT = 25 << 20


def check_path(path):
    if path.is_symlink() or getattr(path, "is_junction", lambda: False)():
        raise SystemExit(f"Unexpected link in browser build: {path}")


def inventory(site):
    """Reject links before traversing directories or reading any manifest."""
    check_path(site)
    if not site.is_dir():
        raise SystemExit("Missing browser build")
    folders = [site]
    while folders:
        for entry in folders.pop().iterdir():
            check_path(entry)
            name = entry.relative_to(site).as_posix()
            if entry.is_dir():
                if name not in {"assets", "assets/audio", "assets/original", "assets/4x"}:
                    raise SystemExit(f"Unexpected directory in static site: {name}")
                folders.append(entry)
            elif entry.is_file():
                yield name, entry
            else:
                raise SystemExit(f"Unexpected entry in static site: {name}")


def expected_files(match, media):
    """The two manifests are the sole source of deployable game data."""
    expected = {}
    if "maps" in match or "duels" in match or not match.get("setup"):
        raise SystemExit("Expected the desktop setup form and no saved openings")
    languages = match.get("languages", {})
    for item in [*match["parts"], *languages.get("translations", {}).values(), *languages.get("fonts", {}).values()]:
        if not item["name"].endswith(".pack"):
            raise SystemExit("Expected a data pack")
        expected[item["name"]] = item.get("bytes")
    for image in media["images"].values():
        for key, directory in [("original", "original"), ("upscale", "4x")]:
            if key in image:
                item = image[key]
                expected[f"{directory}/{item['sha256']}.png"] = item["bytes"]
    if lobby := media.get("ui", {}).get("lobby"):
        expected[lobby["name"]] = lobby["bytes"]
    if click := media.get("ui", {}).get("click"):
        expected[f"audio/{click}.wav"] = None
    for obj in media["objects"].values():
        for key in ("select", "confirm", "create"):
            if obj[key]:
                expected[f"audio/{obj[key]}.wav"] = None
    return expected


def retire(site, stale):
    """Preserve old generated objects outside the static root. Never replace a backup."""
    archive = site.parent / "retired"
    check_path(archive)
    archive.mkdir(exist_ok=True)
    destination = Path(tempfile.mkdtemp(prefix="assets-", dir=archive))
    for path in stale:
        root = site if path == site / "ee_web_sim.wasm" else site / "assets"
        target = destination / path.relative_to(root)
        target.parent.mkdir(parents=True, exist_ok=True)
        if not path.resolve().is_relative_to(root.resolve()) or (
            not target.resolve().is_relative_to(destination.resolve()) or target.exists()
        ):
            raise SystemExit(f"Unexpected asset path: {path}")
        path.rename(target)
    print(f"Preserved {len(stale)} superseded objects under {destination}")


def revision(site, match):
    """Identify one release of the UI, worker, catalog and setup data."""
    doc = {k: v for k, v in match.items() if k != "revision"}
    digest = hashlib.sha256(json.dumps(doc, sort_keys=True, separators=(",", ":")).encode())
    for name in sorted(SHELL - {"match.json"}):
        with (site / name).open("rb") as stream:
            digest.update(hashlib.file_digest(stream, "sha256").digest())
    return digest.hexdigest()


def seal(site):
    manifest = site / "match.json"
    match = json.loads(manifest.read_bytes())
    match["revision"] = revision(site, match)
    manifest.write_text(json.dumps(match, separators=(",", ":")), encoding="utf-8")


def verify(site, *, archive=False):
    files = dict(inventory(site))
    if missing := SHELL - files.keys():
        raise SystemExit(f"Incomplete browser build: {min(missing)}")
    match = json.loads(files["match.json"].read_bytes())
    media = json.loads(files["media.json"].read_bytes())
    if match.get("revision") != revision(site, match):
        raise SystemExit("The browser files and game catalog are from different builds")
    expected = expected_files(match, media)
    stale = []
    size = largest = 0
    for name, path in files.items():
        length = path.stat().st_size
        if archive and name == "ee_web_sim.wasm":
            with path.open("rb") as stream:
                if stream.read(4) == b"\0asm":
                    stale.append(path)
                    continue
        if name not in SHELL:
            asset = name.removeprefix("assets/")
            if name == asset or not ASSET.fullmatch(asset):
                raise SystemExit(f"Unexpected file in static site: {name}")
            with path.open("rb") as stream:
                if hashlib.file_digest(stream, "sha256").hexdigest() != path.stem:
                    raise SystemExit(f"Checksum mismatch: {name}")
            # Earlier local builds produced hash-named saves. Only ever
            # move these out of the site, never accept one for deployment.
            if asset.endswith(".ees") or asset not in expected:
                stale.append(path)
                continue
            declared = expected.pop(asset)
            if declared is not None and length != declared:
                raise SystemExit(f"Wrong byte length: {name}")
        if not 0 < length <= LIMIT:
            raise SystemExit(f"Empty file or larger than 25 MiB: {name}")
        size += length
        largest = max(largest, length)
    if expected:
        raise SystemExit(f"Missing asset: {min(expected)}")
    count = len(files) - len(stale)
    if count > 20_000:
        raise SystemExit("More than 20,000 static files")
    if stale:
        if not archive:
            raise SystemExit(f"{len(stale)} unreferenced assets. Rebuild to archive them outside the site.")
        # Only change the output after every referenced file and every digest passed.
        retire(site, stale)
    print(f"PASS static site: {count:,} files, {size / 2**30:.3f} GiB, largest {largest / 2**20:.2f} MiB")
