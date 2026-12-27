"""Stage the browser or headless training inputs from the same pinned data release.

Each range starts on a ZIP local header and ends before the next omitted entry.
Include the central directory, so zipfile verifies each extracted file's CRC too.
A server ignoring Range fails closed before reading its response body.
"""
import argparse
import hashlib
import http.client
from pathlib import Path
import shutil
import tempfile
import time
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / "build/wasm-downloads"
SOURCE = ROOT / "build/wasm-source"
RELEASES = "https://github.com/Protryon/empire_earth_next/releases/download"
MEDIA = "open-media-bf3053b49/ee_open_media-bf3053b49.zip"
TEXTURES = "open-textures-4x-cb74e27/ee_textures_4x-cb74e27.zip"
# Half-open ranges. Skip campaigns, movies, music and all MP3 files.
CONTENT = (
    (109694078, 182423495, "e792ac6d927d62ff8e67c8886e98aec01d2f7a032bae1514bcfd07575113f8b8"),
    (224798058, 225024662, "7fffdd3f35667b93adc540e6ba5049d55d7f48697893ab5b03a612167b29d3b9"),
    (225301013, 225374234, "747cb948e65fe256da0305ce25c5e5aff9cddb29b96e84ca52c06cf39477c0e1"),
    (228173359, 234296845, "d6fc9723fc99f0fc5dd9339184c1b08f3477a2271ea46a4a88c965006336c602"),
    (237093994, 238428833, "c81fd6fdcd78407705c0cf8c3a4d5178923779516aff916b018ff453643efccb"),
    (238464297, 239041872, "005dfcdf261f3d712be45f54ec0e0c50cc181c68fb830c7ea42704fd8aa84154"),
    (239094735, 243373782, "28a0c78ea13e008393e490eb54165168bbbf61ec6f5783147557e0c27f6adde4"),
    (243447987, 244925078, "8f30e430b998a7fa7e0303126f075d267f4c3edf5d03845ebc056ee3f8226268"),
    (247238329, 247254435, "6d6c10794fba35d9a1c9e6fd7a2c50023d29e0206181935b1edb1df4b40d9b11"),
    (247332687, 249201192, "3a1166cf7110405742f23f3b26b11894cafd1588c8b98ea48cf6d23d697b892b"),
    (249239933, 249502023, "ed8edf17d47e992c402186e10a0a23150bd5859dddb7e9cf625773a7cf5e7b1a"),
    (249569846, 358933305, "68df7470d18a318f8e1a0bf591ee725a9ffa10e35ef9a10cb6330593f2566eda"),
)
UPSCALE = ((0, 1304010052, "30b93efa1204bc8ac140aba9041e590b5f303ca44b93c5e11f67b084344048b9"),)
# Training needs the models, map scripts, two palettes and unit scripts. The last range includes the ZIP index.
TRAINING = CONTENT[:2] + (
    (302089420, 302090062, "f6ace927b3fd46156bffa9a6706a8123a5b7fb5609c642872b98fbbb2bf6a0ef"),
    (352946841, 352947695, "5c1a8780fe9da8b162e0dc109261665c7618e3697e41a3c4c20b2105b80ef0b8"),
    (352999193, 358933305, "bf1e77f51db7bd406e6623d140d27ad3282c58ad8fc89952752a73989d87abe5"),
)


def fetch(release, first, end, digest, size):
    """Cache by content. Verify even a restored cache before extracting."""
    path = CACHE / digest
    if path.is_file() and path.stat().st_size == end - first:
        with path.open("rb") as src:
            if hashlib.file_digest(src, "sha256").hexdigest() == digest:
                return path
    headers = {"User-Agent": "eenext-wasm"}
    if first or end != size:
        headers["Range"] = f"bytes={first}-{end-1}"
    request = urllib.request.Request(f"{RELEASES}/{release}", headers=headers)
    print(f"Fetching {release} [{first}, {end})", flush=True)
    for attempt in range(4):
        try:
            with urllib.request.urlopen(request, timeout=90) as response:
                if "Range" in headers:
                    expected = f"bytes {first}-{end-1}/{size}"
                    if response.status != 206 or response.headers.get("Content-Range") != expected:
                        raise SystemExit("Incorrect Content-Range for pinned asset release")
                left = end - first
                check = hashlib.sha256()
                with path.open("wb") as dst:
                    while left:
                        block = response.read(min(left, 1 << 20))
                        if not block:
                            raise OSError("Truncated asset download")
                        left -= len(block)
                        check.update(block)
                        dst.write(block)
                if check.hexdigest() != digest:
                    raise SystemExit(f"SHA-256 mismatch in {release} at offset {first}")
                return path
        except (OSError, http.client.HTTPException):
            if attempt == 3:
                raise
            time.sleep(2 ** attempt)


def wanted(name):
    return (name.startswith(("Data/Models/", "Data/Random Map Scripts/", "Data/Unit AI Scripts/",
                             "Data/Textures/", "Data/Textures-4x/", "Data/Civilizations/", "Data/Fonts/",
                             "Data/WONLobby Resources/", "Users/default/"))
            or (name.startswith("Data/Sounds/") and name.lower().endswith(".wav"))
            or name in ("WONLobby.cfg", "zzWONVersion.cfg"))


def training_input(name):
    return (name.startswith(("Data/Models/", "Data/Random Map Scripts/", "Data/Unit AI Scripts/",
                             "Data/Civilizations/", "Users/default/"))
            or name in ("Data/Textures/colorpalette.png", "Data/Textures/waterpalette.png"))


def unpack(release, ranges, dst, include=wanted):
    size = ranges[-1][1]
    with tempfile.TemporaryFile(dir=CACHE) as sparse:
        archive = sparse
        for start, end, sha in ranges:
            source = fetch(release, start, end, sha, size)
            if start == 0 and end == size:
                archive = source
                break
            archive.seek(start)
            with source.open("rb") as block:
                shutil.copyfileobj(block, archive)
        with zipfile.ZipFile(archive) as z:
            for entry in z.infolist():
                if entry.is_dir() or not include(entry.filename):
                    continue
                if not any(a <= entry.header_offset < b for a, b, _ in ranges):
                    raise SystemExit(f"{entry.filename} is outside the pinned ranges")
                z.extract(entry, dst)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--training", action="store_true", help="Stage only the headless PGO inputs in build/pgo/source")
    training = parser.parse_args().training
    dest = ROOT / "build/pgo/source" if training else SOURCE
    CACHE.mkdir(parents=True, exist_ok=True)
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.exists():
        raise SystemExit(f"Use a fresh checkout or move {dest} aside before staging a new release")
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        tree = Path(tmp) / "source"
        if training:
            unpack(MEDIA, TRAINING, tree, training_input)
        else:
            unpack(MEDIA, CONTENT, tree)
            unpack(TEXTURES, UPSCALE, tree)
        tree.rename(dest)
    print("Staged", "simulation inputs" if training else "browser sources", "in", dest)


if __name__ == "__main__":
    main()
