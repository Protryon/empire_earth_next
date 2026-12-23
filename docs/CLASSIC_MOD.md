# Empire Earth Classic as a mod

A mod, off by default, that gives the game the content of the original *Empire Earth* (2001): the owner's decision of
2026-12-23. *The Art of Conquest* stays the base game and `data/db` its one source. The first plan had it the other way
round (OPENEE64_MODS_RESEARCH.md 5.2): the tables split in two, *The Art of Conquest* applied at every start.

The rules stay *The Art of Conquest*'s; only the content changes. With Classic on, `ee.mods.active("unearthed.aoc")`
is false, so that mods for both games choose their version for the original.

## Steps

| Step | Delivers | State |
|---|---|---|
| 1 | What the two games' tables differ in: `tools/eedata/classic.py` | The tool is done; 6 of the tables compared (below), the others wait for the original's `data.ssa` |
| 2 | The game runs without *The Art of Conquest*'s content: an epoch left out, rows the code names absent, no civilization powers, Japan or Korea | - |
| 3 | The mod, made from the comparison. It runs before every other mod. Check: `data/db` with the mod equals the original's tables but for a written list | - |
| 4 | Games on it: the normal game bit for bit as before; whole games against the computer players on Classic | - |

## Comparing the tables

```
python -I tools/eedata/classic.py compare "<Empire Earth>/Data/data.ssa"      # -> build/classic/
python -I tools/eedata/classic.py selftest                                     # no game data needed
```

A source may also be a folder of the db files, or of the tables as text in the converter's old format 2. The output
holds the game's data and is never committed. The original's records are older revisions of ours; the tool's `OLDER`
lists every difference, and the layouts it makes agree with all 35 of OpenEE64's specs of the original.

## What the first six tables say (2026-12-23)

From an export of the original's tables in one of the Empire-Unearthed repositories, which its owners let us use:

| Table | Rows both have | Only *The Art of Conquest* | Shared rows that differ |
|---|--:|--:|--:|
| dbobjects | 612 | 126 | 176 |
| dbtechtree | 665 | 128 | 16 |
| dbeffects | 1042 | 151 | 0 |
| dbevents | 280 | 37 | 33 |
| dbgraphics | 835 | 133 | 17 |
| dbupgrade | 68 | 7 | 0 |

***The Art of Conquest* added; it hardly changed.** Every unit of the original is still there, and of its technologies
only one is gone, a test hero. So Classic is mostly a list of what to leave out.

- The events' differences are effects added to them. The units' are mostly shell holes and blood stains, the entries
  added to buildings' lists, and one command of the aircraft. No unit's hit points, attack or armour differ, but for the
  parachute bomb's attack.
- Another 829 numbers differ in the last digit only: the two games' converters rounded differently. Classic leaves them.
- The original's units have one field that ours lack, `mPopLimitBonus`. It does nothing there either: the player's sum
  is kept and saved, and nothing reads it.
- `mIsExpansionUnit` does not say what *The Art of Conquest* added. Of the 187 units with
  the mark, 125 are in the original too, and 64 of the 126 it added have none.
- Of the rows the code names (`crates/ee_data/src/known.rs`), 46 of 182 units and 18 of 37 technologies are not in the
  original. Step 2 has to let them be absent.
- Strings: *The Art of Conquest* replaces 126 of the original's, adds 355 and takes 46 out.
