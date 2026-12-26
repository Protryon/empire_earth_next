"""Prepare the browser's immutable texture and sound objects from installed open data."""
import csv
import hashlib
import json
from pathlib import Path
import re
import struct


def entries(path):
    with path.open(encoding="utf-8-sig", newline="") as file:
        yield from csv.DictReader(line for line in file if not line.startswith("#"))


def leaf(name):
    return name.replace("\\", "/").rsplit("/", 1)[-1].lower()


def files(folder, extension):
    found = {}
    for path in folder.iterdir():
        if path.suffix.lower() == extension and path.is_file():
            name = path.stem.lower()
            if name in found:
                raise ValueError(f"Ambiguous asset {name} in {folder}")
            found[name] = path
    return found


def publish(folder, source):
    data = source.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    target = folder / (digest + source.suffix.lower())
    if not target.exists() or target.stat().st_size != len(data):
        target.write_bytes(data)
    return {"sha256": digest, "bytes": len(data)}


def png_size(path):
    with path.open("rb") as source:
        header = source.read(24)
    if not header.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"):
        raise ValueError(f"Bad PNG signature on {path}")
    return struct.unpack(">II", header[16:24])


def textures(data, high, root):
    sources = files(data / "Textures", ".png")
    if not sources:
        raise ValueError("No original textures installed")
    enhanced = files(high, ".png") if high is not None else {}
    for tier in ["original", "4x"]:
        (root / tier).mkdir(exist_ok=True)
    result = {}
    for name, path in sorted(sources.items()):
        width, height = png_size(path)
        entry = dict(width=width, height=height, original=publish(root / "original", path))
        if name in enhanced:
            variant = enhanced[name]
            if png_size(variant) != (width * 4, height * 4):
                raise ValueError(f"Wrong upscale size for {variant}")
            entry["upscale"] = publish(root / "4x", variant)
        result[name] = entry
    print("Textures", len(result), "original and", sum("upscale" in e for e in result.values()), "optional 4x")
    return result


def lobby_pack(data, root):
    """One lazy request for the installed lobby skin, outside the skirmish startup set."""
    body = bytearray()
    files = {}
    for folder in ("Images", "Icons", "Skin"):
        directory = data / "WONLobby Resources" / folder
        for path in sorted(directory.iterdir(), key=lambda p: p.name.lower()):
            if path.suffix.lower() in {".png", ".jpg"}:
                name = f"{folder}/{path.name}".lower()
                if name in files:
                    raise ValueError(f"Ambiguous lobby image {name}")
                blob = path.read_bytes()
                files[name] = [len(body), len(blob)]
                body.extend(blob)
    name = hashlib.sha256(body).hexdigest() + ".pack"
    target = root / name
    if not target.exists() or target.stat().st_size != len(body):
        target.write_bytes(body)
    return dict(name=name, bytes=len(body), files=files)


def build(data, high, site):
    db = data / "db"
    root = site / "assets"
    images = textures(data, high, root)
    samples = files(data / "Sounds", ".wav")
    sounds = {r["id"]: r for r in entries(db / "dbsounds.csv")}
    cues = {}
    (root / "audio").mkdir(exist_ok=True)
    buttons = list(entries(db / "dbbuttons.csv"))
    button_id = {r["id"]: int(r["row"]) for r in buttons}
    # Keep string IDs for the active game language. Only unnamed data rows need a literal fallback.
    strings = {r["id"]: int(r["id"]) for r in entries(data / "lang/en/strings.csv") if r["id"] != "0"}

    def sample(key):
        sound = sounds.get(key)
        if not sound:
            return ""
        name = leaf(sound["mSampleName"])
        path = samples.get(name.removesuffix(".wav"))
        if name.endswith(".wav") and path:
            digest = publish(root / "audio", path)["sha256"]
            # Share the original sound row with the desktop mixer. Only
            # browser playback needs the file digest and channel settings.
            cues.setdefault(digest, dict(row=int(sound["row"]), limit=int(sound["mMaxInstances"]),
                                         volume=int(sound["mVolume"])))
            return digest
        return ""

    hotkeys = {r["id"]: int(r["mKey"]) for r in entries(db / "dbuihotkey.csv") if r["mKey"] != "4294967295"}
    bindings = {r["row"]: hotkeys.get(r["mHotKey"], 0) for r in buttons if int(r["row"]) < 50}
    objects, names = {}, {}
    for row in entries(db / "dbobjects.csv"):
        label = strings.get(row["mNameStringID"]) or re.sub(r"^(b\s+|[A-Za-z]+\d+ - )", "", row["mName"])
        names[row["id"]] = label
        objects[row["row"]] = dict(
            name=label, icon=button_id.get(row["mButton"]), family=row["mFamily"], tiles=int(row["mTileSize"] or 1),
            building=row["mCategory"] in ("2", "19", "21", "24", "25", "29", "30", "32"), mobile=float(row["mMaxVelocity"] or 0) > 0,
            select=sample(row["mSelectionSound1"]), confirm=sample(row["mAcknowledgeSound1"]),
            create=sample(row["mCreationSound"]),
        )
    epochs = (db / "epochs.yaml").read_text(encoding="utf-8")
    epoch_buttons = re.findall(r"^    mButton: (\w+)", epochs, re.MULTILINE)
    tech = {str(i): dict(name=name, icon=button_id[epoch_buttons[i]], button=True, hotkey=hotkeys.get("a_key", 0))
            for i, name in enumerate(range(30145, 30160))}
    for row in entries(db / "dbtechtree.csv"):
        label = strings.get(row["mNameID"]) or names.get(row["mUnitClass"]) or row["label"]
        tech[row["mID"]] = dict(name=label, icon=button_id.get(row["mButton"]), button=row["mButton"] != "whoops",
                                hotkey=hotkeys.get(row["mHotKey"], 0))
    # UiDb::load compiles these same text tables for the native screens.
    tables = {name: (db / f"{name}.csv").read_text(encoding="utf-8")
              for name in ("dbuiforms", "dbuifonts", "dbuicontrols", "dbuicontrolevents", "dbuiback", "dbbuttons")}
    hud = {"dither", "flare", "unit improvements_01", "unit improvements_02", "unit upgrades_03"}
    for table, fields in [("dbuiback", ["mTextureFile"]), ("dbuicontrols", ["mNormalFileName", "mPressedFileName"])]:
        for row in entries(db / f"{table}.csv"):
            if row["mFormID"] == "scott_main_game_form":
                hud.update(leaf(row[k]).removesuffix(".sst") for k in fields if row[k])
    ui = dict(strings=(data / "lang/en/strings.csv").read_text(encoding="utf-8"),
              tables=tables, hud=sorted(hud), lobby=lobby_pack(data, root))
    if "button3" in samples:
        ui["click"] = publish(root / "audio", samples["button3"])["sha256"]
    doc = dict(objects=objects, tech=tech, images=images, sounds=cues, buttons=bindings, ui=ui)
    (site / "media.json").write_text(json.dumps(doc, separators=(",", ":")), encoding="utf-8")


def upscale_dir(data, main, path):
    if path:
        if not path.is_dir():
            raise ValueError(f"Missing 4x image directory {path}")
        return path
    for folder in [data / "Textures-4x", Path("data/Textures-4x"), main / "data/Textures-4x"]:
        if folder.is_dir():
            return folder
    return None
