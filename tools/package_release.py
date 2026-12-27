"""Package one native build with its matching rules, AI, translations and setup guide."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[1]
APP = "Empire Earth AoC.app"
PLATFORMS = ("windows-x86_64", "linux-x86_64", "macos-arm64")


def identity():
    manifest = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT))
    version, = [p["version"] for p in manifest["packages"] if p["name"] == "ee_game"]
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    return f"{version}@{commit}"


def stage_data(destination):
    # Only tracked game data belongs in a package, even after a local game or a PGO training run.
    paths = subprocess.check_output(
        ["git", "ls-files", "-z", "--", "data/db", "data/ai", "data/lang", "mods"], cwd=ROOT)
    for name in paths.decode("utf-8").split("\0"):
        if name:
            folder, relative = name.split("/", 1)
            target = destination / {"data": "Data", "mods": "Mods"}[folder] / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
    fonts = ROOT / "toolchain/fonts-cjk"
    folder = destination / "Data/Fonts"
    folder.mkdir(parents=True, exist_ok=True)
    for region in ("KR", "SC", "TC"):
        for weight in ("Regular", "Bold"):
            shutil.copy2(fonts / f"NotoSans{region}-{weight}.otf", folder)
    shutil.copyfile(fonts / "LICENSE", folder / "NotoSansCJK-LICENSE.txt")


def package(platform, label, out):
    if platform not in PLATFORMS or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._+-]*", label):
        raise ValueError("Invalid release platform or label")
    build = identity()
    stem = f"EE-AOC-{label}-{platform}"
    print(f"Packaging {stem} for {build}")
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as temp:
        root = Path(temp) / "ee-aoc"
        root.mkdir()
        data_root = root
        if platform == "macos-arm64":
            shutil.copytree(ROOT / "build/xbuild/macos-arm64/game" / APP, root / APP)
            exe = root / APP / "Contents/MacOS/ee-aoc"
            data_root = root / APP / "Contents/Resources"
        else:
            exe = root / ("EE-AOC.exe" if platform == "windows-x86_64" else "ee-aoc")
            shutil.copy2(ROOT / "build/game" / exe.name, exe)

        if platform == "linux-x86_64":
            debug = Path(temp) / "ee-aoc.debug"
            subprocess.run(["objcopy", "--only-keep-debug", exe, debug], check=True)
            subprocess.run(["strip", "--strip-debug", exe], check=True)
            subprocess.run(["objcopy", f"--add-gnu-debuglink={debug}", exe], check=True)
            with tarfile.open(out / f"{stem}-debug.tar.gz", "w:gz") as archive:
                archive.add(debug, arcname=debug.name)
        elif platform == "windows-x86_64":
            with zipfile.ZipFile(out / f"{stem}-pdb.zip", "w", zipfile.ZIP_DEFLATED) as archive:
                archive.write(ROOT / "build/game/EE-AOC.pdb", "EE-AOC.pdb")

        if build.encode() not in exe.read_bytes():
            raise SystemExit(f"{exe.name} does not contain the expected lobby identity {build}")
        stage_data(data_root)
        shutil.copyfile(ROOT / ".github/release/README.txt", root / "README.txt")
        (root / "BUILD.txt").write_bytes(f"{build}\n".encode("ascii"))
        if platform == "linux-x86_64":
            with tarfile.open(out / f"{stem}.tar.gz", "w:gz") as archive:
                archive.add(root, arcname="ee-aoc")
        elif platform == "macos-arm64":
            subprocess.run(["ditto", "-c", "-k", "--sequesterRsrc", root, out / f"{stem}.zip"], check=True)
        else:
            shutil.make_archive(str(out / stem), "zip", root)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=PLATFORMS)
    parser.add_argument("label", help="main or a version tag")
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    package(args.platform, args.label, args.out)
