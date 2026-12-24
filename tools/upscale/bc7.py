"""The 4x texture pack with its world textures compressed (BC7): a quarter of the memory, nothing decoded at load time.

  python -I tools/upscale/bc7.py --out build/upscale/bc7/Textures-4x [--pack data/Textures-4x] [--zip FILE] [--list]

Reads a pack of PNGs (upscale.py pack; never changed) and writes another with the same names:
  <name>.dds   the skins, terrain, effects and shadows (inventory.py's categories): BC7 with the whole MIP chain, made
               by the program texture_blocks (crates/ee_render, feature `encoder`), which keeps opaque texels opaque
  <name>.png   the rest, as it is: the interface's pictures (they are drawn at their own size, by iced), the pointers
               (BC7 would break their colour key) and the space cliffs (the game reduces them to 16 bits a texel)
pack.json gets a `bc7` entry: the files' error in dB and what was left out. A pack has one form of a picture, never both.

--zip also packs it as the release's part (Data/Textures-4x/...). --list only says what would be compressed.
Takes about 40 minutes on ten threads, once a release. The output comes from retail data: never commit it.
"""
import argparse
import json
import os
import pathlib
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "upscale"))
import inventory  # noqa: E402

COMPRESSED = {"skin", "terrain", "fx", "shadow"}
KEPT = ("spacecliff_",)
KEPT_WORDS = ("pointer", "cursor")


def choose(pack, data_root):
    """(the PNGs to compress, the PNGs left as they are)"""
    category = {f.lower(): u.category for u in inventory.build(str(data_root)) for f in u.files}
    names = sorted(p.name for p in pack.glob("*.png"))
    unknown = [n for n in names if n.lower() not in category]
    if unknown:
        sys.exit(f"{len(unknown)} files of the pack have no original, such as {unknown[0]}")
    compress = [n for n in names if category[n.lower()] in COMPRESSED and not n.lower().startswith(KEPT)
                and not any(w in n.lower() for w in KEPT_WORDS)]
    return compress, sorted(set(names) - set(compress))


def encoder():
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "ee_render", "--features", "encoder", "--bin",
                    "texture_blocks"], cwd=ROOT, check=True)
    exe = "texture_blocks.exe" if os.name == "nt" else "texture_blocks"
    return ROOT / "build" / "rust" / "release" / exe


def encode(pack, out, names):
    """compresses `names` -> {name: (opaque, colour dB, alpha dB)}"""
    with tempfile.TemporaryDirectory() as tmp:
        listing = pathlib.Path(tmp) / "list.txt"
        listing.write_text("\n".join(names) + "\n", encoding="utf-8")
        run = subprocess.run([str(encoder()), str(listing), str(pack), str(out)], stdout=subprocess.PIPE, text=True,
                             encoding="utf-8")
    rows = [line.rsplit(",", 6) for line in run.stdout.splitlines()]
    if run.returncode or len(rows) != len(names):
        sys.exit(f"{len(names) - len(rows)} textures were not compressed")
    return {r[0]: (r[3] == "1", float(r[4]), float(r[5])) for r in rows}


def write_zip(out, target):
    part = target.with_name(target.name + ".part")
    target.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(part, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for p in sorted(out.iterdir()):
            z.write(p, f"Data/Textures-4x/{p.name}")
    part.replace(target)
    print(f"{target}: {target.stat().st_size / 1e6:.0f} MB")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--pack", type=pathlib.Path, default=ROOT / "data" / "Textures-4x")
    ap.add_argument("--data-root", type=pathlib.Path, default=ROOT / "build" / "data-root", help="for Data/Textures and Data/db")
    ap.add_argument("--out", type=pathlib.Path)
    ap.add_argument("--zip", type=pathlib.Path)
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    compress, kept = choose(a.pack, a.data_root)
    if a.list:
        size = lambda names: sum(w * h for w, h, _ in (inventory.png_info(a.pack / n) for n in names)) / 1e6
        print(f"to compress: {len(compress)}, {size(compress):.0f} million texels; left as PNG: {len(kept)}, {size(kept):.0f}")
        return
    if not a.out:
        ap.error("--out")
    out = a.out.resolve()
    if out == a.pack.resolve() or (out.exists() and any(out.iterdir())):
        sys.exit(f"{out} is not an empty folder")
    out.mkdir(parents=True, exist_ok=True)
    start = time.time()
    made = encode(a.pack, out, compress)
    for name in kept:
        shutil.copy2(a.pack / name, out / name)
    info = json.loads((a.pack / "pack.json").read_text())
    color = [c for _, c, _ in made.values()]
    info["files"], info["bytes"] = len(compress) + len(kept), sum(p.stat().st_size for p in out.iterdir())
    info["bc7"] = {
        "files": len(compress), "png": len(kept), "opaque": sum(o for o, _, _ in made.values()),
        "median_db": round(statistics.median(color), 2), "worst_db": min(color),
        "db": {name: [c, a] for name, (_, c, a) in sorted(made.items())},
    }
    (out / "pack.json").write_text(json.dumps(info, indent=1), encoding="utf-8")
    print(f"{len(compress)} compressed ({info['bc7']['median_db']} dB in the middle, {min(color)} at worst), {len(kept)} left as "
          f"PNG: {info['bytes'] / 1e6:.0f} MB in {time.time() - start:.0f} s -> {out}")
    if a.zip:
        write_zip(out, a.zip)


if __name__ == "__main__":
    main()
