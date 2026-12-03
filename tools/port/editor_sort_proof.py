"""The scenario editor's three sorted lists keep MSVC's std::sort order in Rust: the proof over the real lists.

The lists (the object screen's unit types, the effect and condition types' technologies, the terrain tab's terrains)
are sorted by name, the names tie, and MSVC's std::sort is not stable above 32 elements. Rust sorts them with
ee_sim::units::msvc_sort (ee_game screens editor_sorted.rs). This script proves the two orders equal:

1. the lists as the editor builds them, before the sort (tools/port/editor_sort_lists.txt: each element's id and its
   name's string id; dumped from the game once, language-neutral; the technologies in both forms, with and without
   those that make a unit), with every language's names (the eleven
   src/Empire Earth/Language/Language*.rc, read as tools/lang_strings.py reads them for the game's table);
2. the Rust half (ee_game's test `editor_sort_emit`): each name's rank under the game's real comparator, checked
   against the comparator for every pair, and msvc_sort's order with the real comparator;
3. the C++ half (tools/port/editor_sort_driver.cpp, clang-cl with the MSVC STL): std::sort's order over the same
   ranks;
4. the two orders compared, case by case, and the two sorts' comparisons (each side's count and hash of the pairs
   it compared, in order: the terrain tab's comparator keeps the last name for a string a language lacks, so the
   same order needs the same questions); the golden rust/crates/ee_game/src/screens/editor_sort_golden.txt written
   (the head, the ids, the ranks, the C++ order, the C++ comparisons), which the test `sorted_lists_keep_the_msvc_order` checks on every
   run of the Rust gate.

  python -I tools/port/editor_sort_proof.py            # PASS, or the first differing case
"""
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import ee             # noqa: E402
import lang_strings   # noqa: E402
import rust_build     # noqa: E402

LISTS = ROOT / "tools" / "port" / "editor_sort_lists.txt"
GOLDEN = ROOT / "rust" / "crates" / "ee_game" / "src" / "screens" / "editor_sort_golden.txt"
OUT = ROOT / "build" / "editor_sort"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    lists = {}
    for line in LISTS.read_text(encoding="utf-8").split("\n"):
        if line and not line.startswith("#"):
            name, *items = line.split(" ")
            lists[name] = [tuple(int(v) for v in item.split(":")) for item in items]
    assert sorted(lists) == ["techs", "techs2", "terrains", "types"], sorted(lists)
    cases, missing = [], []
    for rc in sorted((ROOT / "src" / "Empire Earth" / "Language").glob("Language*.rc")):
        language = rc.stem.partition(".")[2] or "en"
        _, strings = lang_strings.parse_rc(rc)
        for name, items in sorted(lists.items()):
            rows = []
            for ident, key in items:
                # a name's string: none for a missing class or node (-1) and for type 0 (-2); a string the language
                # lacks is an empty name for the types and technologies (the terrain tab would keep the last text)
                text = strings.get(key & 0xffff, "") if key >= 0 else ""
                if key >= 0 and not text:
                    missing.append((language, name, ident, key))
                rows.append(f"{ident} {text.encode('utf-8').hex() or '-'} {1 if key == -2 else 0}")
            cases.append(f"case {language} {name} {len(rows)}\n" + "\n".join(rows) + "\n")
    (OUT / "cases.txt").write_text("".join(cases), encoding="utf-8", newline="\n")
    if not GOLDEN.exists():
        GOLDEN.write_text("", encoding="utf-8")   # (the test's include_str!; the emit test does not read it)
    env = dict(rust_build.cargo_env(), EE_EDITOR_SORT_CASES=str(OUT / "cases.txt"), EE_EDITOR_SORT_OUT=str(OUT / "rust.txt"))
    (OUT / "rust.txt").unlink(missing_ok=True)
    code = subprocess.run([rust_build.cargo(), "test", "-p", "ee_game", "--lib", "editor_sort_emit", "--", "--ignored"],
                          cwd=ROOT / "rust", env=env).returncode
    if code != 0 or not (OUT / "rust.txt").exists():
        sys.exit("editor_sort_proof: the Rust half failed (a comparator that is no order over a real list?)")
    exe = OUT / "driver.exe"
    # the game's compiler, STL and optimisation (tools/clang_build.py: clang-cl, MSVC 19.44 compatibility, -O1, /MT)
    msvc, sdk, _, _ = ee.modern_dirs()
    include = os.pathsep.join(str(d) for d in (msvc / "include", sdk / "ucrt", sdk / "um", sdk / "shared"))
    subprocess.run([str(ee.CLANG), "--target=x86_64-pc-windows-msvc", "/nologo", "/c", "/EHsc", "/std:c++17", "-O1", "-MT",
                    "-fms-compatibility-version=19.44", str(ROOT / "tools" / "port" / "editor_sort_driver.cpp"),
                    f"/Fo{OUT / 'driver.obj'}"], check=True, env=dict(os.environ, INCLUDE=include))
    subprocess.run([str(ee.LLD_LINK), "/nologo", f"/OUT:{exe}", str(OUT / "driver.obj"), *ee.lib_paths(),
                    *ee.RUNTIME_LIBS], check=True)
    cpp = subprocess.run([str(exe), str(OUT / "rust.txt")], check=True, capture_output=True, text=True).stdout.split("\n")
    rust = (OUT / "rust.txt").read_text(encoding="utf-8").split("\n")
    golden, differing, ties, big = [], 0, 0, 0
    for k in range(len(rust) // 5):
        head, ids, ranks, order, trace = rust[5 * k:5 * k + 5]
        assert cpp[3 * k] == head, (cpp[3 * k], head)
        r = [int(v) for v in ranks.split(" ")]
        ties += len(r) != len(set(r))
        big += len(r) > 32
        if cpp[3 * k + 1] != order or cpp[3 * k + 2] != trace:
            differing += 1
            print(f"DIFFERENT ({'order' if cpp[3 * k + 1] != order else 'comparisons'}): {head}")
        golden += [head, ids, ranks, cpp[3 * k + 1], cpp[3 * k + 2]]
    GOLDEN.write_text("\n".join(golden) + "\n", encoding="utf-8", newline="\n")
    count = len(rust) // 5
    print(f"editor_sort_proof: {count} cases ({len(lists)} lists x {count // len(lists)} languages), "
          f"{big} above 32 elements, {ties} with tied names, {len(missing)} names missing in a language")
    lacking = {}
    for language, name, _, _ in missing:
        lacking[(language, name)] = lacking.get((language, name), 0) + 1
    for (language, name), n in sorted(lacking.items()):
        print(f"  language {language} lacks {n} names of {name}")
    if differing or count < 44:
        sys.exit(f"editor_sort_proof: FAIL ({differing} cases differ)")
    print("editor_sort_proof: PASS (msvc_sort's order and comparisons equal std::sort's in every case)")


if __name__ == "__main__":
    main()
