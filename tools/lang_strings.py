"""Check game and lobby catalogs. Use --check to require complete shipped packs."""
import argparse
import csv
import pathlib
import re
import sys

LANG = pathlib.Path(__file__).resolve().parents[1] / "data" / "lang"
SHIPPED = {"en", "cs", "de", "es", "fr", "it", "ko", "pl", "pt-BR", "ru", "zh-CN", "zh-TW"}


def read_table(path, columns):
    rows = {}
    with path.open(encoding="utf-8", newline="") as f:
        reader = csv.reader(f, strict=True)
        if next(reader, []) != columns:
            sys.exit(f"{path}: expected {columns}")
        for row in reader:
            where = f"{path}:{reader.line_num}"
            if len(row) != len(columns) or not all(row[:-1]):
                sys.exit(f"{where}: malformed entry")
            if len(columns) == 2:
                if not row[0].isascii() or not row[0].isdigit() or int(row[0]) > 65535 or not row[1]:
                    sys.exit(f"{where}: invalid string")
                key = int(row[0])
            else:
                key = tuple(row[:-1])
            if key in rows or any(ord(c) < 32 and c not in "\n\t" for c in "".join(row)):
                sys.exit(f"{where}: duplicate key or control character in {key}")
            rows[key] = row[-1]
    if not rows:
        sys.exit(f"{path}: empty table")
    return rows


def check(strict):
    if strict:
        missing = SHIPPED - {p.name for p in LANG.iterdir() if p.is_dir()}
        if missing:
            sys.exit(f"Missing language packs: {sorted(missing)}")
    for name, columns in [("strings.csv", ["id", "text"]), ("lobby.csv", ["resource", "key", "text"])]:
        english = read_table(LANG / "en" / name, columns)
        for folder in sorted(LANG.iterdir()):
            if not folder.is_dir():
                continue
            if not (folder / "language.yaml").is_file():
                sys.exit(f"{folder}: missing language.yaml")
            path = folder / name
            rows = {} if name == "lobby.csv" and not path.exists() else read_table(path, columns)
            for key in sorted(english.keys() & rows.keys()):
                # The English possessive suffix (30334) becomes a space in Polish and Russian.
                if key != 30334 and english[key].strip() and not rows[key].strip():
                    sys.exit(f"{path}: blank translation for {key}")
                if markers(english[key]) != markers(rows[key]):
                    sys.exit(f"{path}: placeholders differ for {key}")
            missing = english.keys() - rows.keys()
            if strict and folder.name in SHIPPED and missing:
                sys.exit(f"{path}: missing {len(missing)} entries, first keys: {sorted(missing)[:10]}")
            print(f"{folder.name:5} {name:12} {len(rows):4} entries, {len(missing):4} English fallbacks")


def markers(text):
    # Positional printf arguments must stay in order. Numbered lobby markers may move.
    printf = re.findall(r"%(?:[-+0-9.]*)([disufxXcg])", text.replace("%%", ""))
    return printf, sorted(re.findall(r"<[sl]\d+>", text))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true")
    check(ap.parse_args().check)


if __name__ == "__main__":
    main()
