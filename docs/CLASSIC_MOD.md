# Empire Earth Classic as a mod

A mod, off by default, that gives the game the content of the original *Empire Earth* (2001): the owner's decision of
2026-12-23. *The Art of Conquest* stays the base game and `data/db` its one source. The first plan had it the other way
round (OPENEE64_MODS_RESEARCH.md 5.2): the tables split in two, *The Art of Conquest* applied at every start.

The rules stay *The Art of Conquest*'s; only the content changes. With Classic on, `ee.mods.active("unearthed.aoc")`
is false, so that mods for both games choose their version for the original.

## Steps

| Step | Delivers | State |
|---|---|---|
| 1 | What the two games' tables differ in: `tools/eedata/classic.py` | Done |
| 2 | The game runs without *The Art of Conquest*'s content: an epoch left out, rows the code names absent, no civilization powers, Japan or Korea | Done |
| 3 | The mod, made from the comparison. It runs before every other mod. Check: `data/db` with the mod equals the original's tables but for a written list | Done: `mods/Empire Earth Classic` |
| 4 | Games on it: the normal game bit for bit as before; whole games against the computer players on Classic | Done on Linux (below); Windows and macOS not run |

## The tool

The original's data is `Data/data.ssa` of an *Empire Earth* install.

```
python -I tools/eedata/classic.py compare "<install>/Data/data.ssa"   # every difference -> build/classic/
python -I tools/eedata/classic.py mod "<install>/Data/data.ssa"       # the mod -> mods/Empire Earth Classic
cargo build --release -p ee_mods                                      # (check runs the mod with it)
python -I tools/eedata/classic.py check "<install>/Data/data.ssa"     # data/db with the mod against the original
python -I tools/eedata/classic.py selftest                            # the reader; no game data needed
```

The mod is committed, in `mods/Empire Earth Classic` (the owner's decision, 2026-12-23): make it anew after a change to
`data/db`, never edit it. `tools/own_mods.py` puts the mods of `mods/` in the game's `Mods` folder, each off until the
player turns it on; `make_play_dir.py`, `update_play_dir.py`, `fetch_data.py` and the release packages do so. A test of
`ee_mods` runs it on `data/db`, without the original's data.

It is written to be read. `main.lua` has a few helpers, with a line on what each does, and includes the rest:

| File | What |
|---|---|
| `events.lua`, `technologies.lua`, `units.lua`, `looks.lua` | What *The Art of Conquest* changed, changed back |
| `left_out.lua` | What it added: the Space Age, the rows of 19 tables, five maps and the civilizations' powers |
| `civilizations.lua` | The 21 premade civilizations |
| `names.lua` | The names it changed; last, since the other files find things by them |

- A reference is a name: `mProjectileType = "Artillery Shell"`. A thing without a name of its own goes by its id in
  `data/db`, `"@epoch_nano_5"`, and nothing at all is `none`. Two numbers stay: the original's unit 0 and its technology
  1081, which `data/db` does not have.
- A list says what is taken out of it, as long as that gives the original's list, entry for entry:
  `offers_no_longer({ "b  Dock" }, { "s11 Transport LST" })`. Only the single player settlement's is given whole.
- A change that three or more things share is written once (`each`).

What `compare` writes holds the game's data and is never committed. The original's records are older revisions of
ours; the tool's `OLDER` lists every difference, and the layouts it makes agree with all 35 of OpenEE64's specs of the
original.

## What the tables say (2026-12-23)

All 38 tables the original has; the other one of ours, dbcivpowers, is *The Art of Conquest*'s alone. The ones with a
difference, without the screens' (dbui...):

| Table | Rows both have | Only *The Art of Conquest* | Shared rows that differ |
|---|--:|--:|--:|
| dbobjects | 612 | 126 | 176 |
| dbtechtree | 665 | 128 | 16 |
| dbeffects | 1042 | 151 | 0 |
| dbevents | 280 | 37 | 33 |
| dbgraphics | 835 | 133 | 17 |
| dbupgrade | 68 | 7 | 0 |
| dbsounds | 753 | 119 | 0 |
| dbbuttons | 1032 | 106 | 11 |
| dbgfxeffects | 243 | 45 | 22 |
| dbunitset | 143 | 27 | 22 |
| dbterrain, dbterraintype, dbterraingraytextures | 63, 54, 45 | 14 each | 1, 0, 1 |
| dbcalamity | 23 | 13 | 0 |
| dbworld | 50 | 11 | 2 |
| dbfamily | 55 | 5 | 50 |
| dbareaeffect, dbambientsounds | 41, 23 | 5 each | 0 |
| dbcivilization, dbpremadecivs, dbcpbehavior | 25, 21, 124 | 2 each | 0, 21, 1 |
| dbanimals | 14 | 0 | 2 |

***The Art of Conquest* added; it hardly changed.** Every unit of the original is still there, and of its technologies
only one is gone, a test hero. So Classic is mostly a list of what to leave out.

- The events' differences are effects added to them. The units' are mostly shell holes and blood stains, the entries
  added to buildings' lists, and one command of the aircraft. No unit's hit points, attack or armour differ, but for the
  parachute bomb's attack. The families' are the damage against the five new families.
- Each premade civilization got a special power on top of its upgrades, England three upgrades more and Spain five.
  Their files are media, not tables, so Classic makes all 21 anew with `ee.add_civilization`.
- `data/db` has two changes of our own since *The Art of Conquest*'s tables: the population limits (dbworld) and the
  epochs' title ids. Classic leaves both.
- Another 882 numbers differ in the last digit only: the two games' converters rounded differently. Classic leaves them.
- `mIsExpansionUnit` does not say what *The Art of Conquest* added. Of the 187 units with the mark, 125 are in the
  original too, and 64 of the 126 it added have none.
- Of the rows the code names (`crates/ee_data/src/known.rs`), 46 of 182 units and 18 of 37 technologies are not in the
  original.
- Strings: *The Art of Conquest* replaces 126 of the original's, adds 355 and takes 46 out.
- Random maps: Earth, Mars and the three kinds of planets are *The Art of Conquest*'s.

## The games played (2026-12-23, Linux)

- **Without mods nothing changed.** Four seeded EE-SIM games, each played by the program and data from before this work
  and by the new ones: the checksum traces are the same, line for line. They start in the Prehistoric Age, the Middle
  Ages, the Atomic Age and the Space Age, one of them on islands, with all three AIs.
- **On Classic** the three AIs played headless on five kinds of maps, from starts between the Prehistoric and the Nano
  Age. Side by side with the same games without the mod, they build up and advance at the same pace.
- On screen: the lobby lists fourteen epochs and no maps of *The Art of Conquest*'s; the civilization builder has no
  powers; the civilizations are the original's 21 in its four ages; games from the Prehistoric and the Nano Age.
- Over the LAN page: a game between two players with Classic on, and a join without it, which is refused
  (`lan_game.py --mods DIR [--joiner-without-mods]`). The message says that the mods differ.
- Not run: Windows and macOS.

## What Classic leaves as it is

`LEFT` and `ROWS_LEFT` in the tool, each with its reason; `check` fails on any other difference.

- The screens' tables (dbui...): the screens are this game's own.
- `mPopLimitBonus` of 54 units, a field ours lack. It does nothing in the original either: the player's sum is kept and
  saved, and nothing reads it.
- The settings of the original's computer player (dbcpbehavior), the damage against families that are not there, and
  the grey textures of Mars, for which scripts have no word.
- Two rows of the original that nothing uses: the test hero and an empty unit set.
