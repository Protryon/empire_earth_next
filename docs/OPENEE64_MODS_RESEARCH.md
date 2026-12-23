# OpenEE64's mod framework: research

Status (2026-12-23): **stages 1 to 7 are built** (`crates/ee_mods`, [MODS.md](MODS.md)); what is still missing is
planned in [MODS_MISSING_PLAN.md](MODS_MISSING_PLAN.md). The question was: can this game run mods written for
[OpenEE64](https://github.com/Empire-Unearthed/OpenEE64) (Setrilo), and what would it take? Setrilo gave permission, and
OpenEE64's format is the mod format of this game.

Read at: OpenEE64 `develop` 3bbb546d; ours `origin/rust` 183c9ea6a, where the work would land. `main` is about 9,000
commits behind it, and file references below are to `rust`. Related: [MODDING_PLAN.md](MODDING_PLAN.md) phase 3,
[MODERNIZATION_PLAN.md](MODERNIZATION_PLAN.md) G7, H7 and H8.

## 1. Summary

- **Adopt the mod format and the Lua API, not the code.** OpenEE64 forked from an early C++ commit of this repository.
  Ours has no C++ left, so its 21,700-line mod layer (`src/Empire Earth/Mods`) can be neither linked nor merged.
- **Data mods are close to compatible already.** Both projects' tables come from the same converter, so tables, fields,
  rows and string keys have the same names. Four public mods ran unmodified against our tables in a stub (section 3).
- **The public example mods use no game events.** They change tables, epochs, texts, civilizations and traits. A first
  version that runs them needs no hooks in the simulation, except what traits need.
- **Out of reach or not wanted:** native modules and function overrides, joining retail games, `ee.ui` as it stands.
- **Epochs were positions** in our code and the AIs' scripts, which a mod that adds one broke. They go by id now
  (section 5.1).

## 2. What the framework is

A mod is a folder in `Mods/` with a `mod.ini` (`Id`, `Name`, `Version`, `Kind = simulation|cosmetic`, `Requires`,
`DefaultOn`, ...), and any of `main.lua`, `Data/`, `Strings/<langid>.txt`, `config.ini` (settings) and a native module.
The player orders mods and turns them on; they apply at the next start.

| Part | What it does | Fit here |
|---|---|---|
| Table scripts | 36 kinds, one per db table: `unit "X" { hit_points = 5 }`, `based_on`, `stats_of`, `costs_of`, `:remove()`, `:rows()`. Merged per field, in load order | **Good.** The same tables and field names |
| `ee.epochs` | Adds, orders, renames and removes epochs | **Good.** `epochs.yaml` is already an open list |
| `ee.text`, `Strings/` | Texts by key | **Good.** 3,562 of its 3,602 keys exist here with the same id |
| `ee.add_civilization`, `ee.civilization` | Premade civilizations, tags | **Good.** Our upgrade ids have no 35/60 cap |
| `ee.trait`, `ee.upgrade_line` | A civilization's own units (`replace_unit`) and looks (`look_of`) | **Work.** Needs new engine behaviour, with saves |
| Media in `Data/` | Whole-file overlay | **Work.** Mods ship `.cem` and `.sst`; we read only glTF and PNG (RUST_PLAN D9) |
| `ee.on` | 63 events (counted in `EEModEvents.cpp`; its plan document still says 32) | **Work.** 31 belong to the simulation |
| `ee.properties` | Typed state per game, player and unit; saved and in the sync checksum | **Work.** New save block |
| `ee.ui`, editor events | Forms and controls on the original toolkit | **Poor.** That toolkit is deleted on `rust`; iced replaced it |
| `ee.net`, `ee.machine` | Sockets and hardware serials, for NeoEE's lobby key | **No.** Mods are untrusted input |
| Native modules, overrides | A DLL replaces any of 412 marked C++ functions | **No.** C++ ABI |
| Retail join identity | Presents a retail install's checksum | **No.** Not a goal of this project |

The 63 events: 31 simulation, 20 scenario editor, 9 presentation, 2 set-up and civilization builder, 1 lobby.

*The Art of Conquest* is a mod there and the base game here. A script that asks `ee.mods.active("unearthed.aoc")` must
get true, and row numbers must be AoC's. Ours are: vanilla rows keep their retail positions (DATA_FORMATS.md 8.6).

## 3. Experiment: the public mods against our tables

A stub of the `ee` API over `data/db`, run by the Lua 5.5.1 we vendor (OpenEE64 uses 5.4.7). It checks that each script
runs, and that the rows, fields, epochs and string keys it names exist.

| Mod | Ran | Names resolved | Rows new / changed | Fields set | Not resolved |
|---|---|---:|---:|---:|---|
| Extended Ages | yes | 23 | 0 / 0 (2 epochs) | 0 | none |
| Civilization Units | yes | 242 | 0 / 15 | 15 | category `Special Powers` |
| Extra Animals | yes | 75 | 75 / 0 | 828 | none |
| NeoEE (its AoC layer) | yes | 99 | 5 / 94 | 178 | none |

- A script with planted errors (a wrong unit, field, epoch, string key and API name) had each one reported.
- `Special Powers` lives in `civbuilder.yaml` here, not in `dbcivilization`. It needs an alias. Only the mod's Japan
  names it, and AoC's own Japan would win over that one anyway.
- **What this does not show:** that the merged tables compile, that values are accepted, or that anything plays
  correctly. The stub has no engine behind it.

**Since then, with `ee_mods` itself (stage 1):** all four run, and their merged tables compile to the rows the scripts
left and load with the rules documents. `--skip-unsupported` was on: Extended Ages and Extra Animals need nothing it
skips, NeoEE skips `ee.store` and `ee.on`, Civilization Units its civilizations and traits. Extended Ages gives 17
epochs, two of them in the middle.

## 4. Proposed design

A new crate, `ee_mods`, on `ee_lua` and `ee_data`.

**Load time.** `ee_data::content` was built for this: "a later mod layer feeds it merged entries instead of files".
`Content` takes a reader that returns a table's text, and `read_text_table`
(`crates/ee_game/src/gamecpp/db_text.rs:110`) is the game's. The mod layer runs the scripts over the parsed rows and
returns merged text through that reader, so the compiler and every loader stay as they are. It has to handle:

- **References.** Scripts write numbers (`graphic = 968`). Our compiler rejects a number that names a row and wants its
  id. Translate through `Index::ids`.
- **Implicit keys.** Our text omits `mUnitType` or `mMediaIndex` where it equals the row; scripts read them.
- **New rows** need a generated `id`, and the row number the script expects (one above the last).
- **Rules documents** (`combat.yaml`, `gameoptions.yaml`, `civpowers.yaml`, ...) have no OpenEE64 kind. Extensions of
  ours could cover them later, under a separate name so that they never clash with OpenEE64's.

**Run time.** One Lua state per mod for simulation handlers, hardened like the computer players' host: fixed hash seed,
fixed sort, instruction budget, memory cap. OpenEE64 has no instruction budget, so a looping mod hangs its game.
Presentation handlers get a **separate** state; sharing one is a desync risk OpenEE64 documents as open. Handlers get
unit ids and player numbers, never handles. Sites that exist today include `compute_damage` (`combat/cg_query.rs:278`),
`node_cost` (`tech/tree.rs:277`) and `tree_set_epoch` (`tech/nodes.rs:1210`), all in `crates/ee_sim/src`.

**Multiplayer.** The join check sums `Data/db`, `Data/ai`, models and the build's commit. It would not see a mod, so two
players with different mods would join and desync. Before any simulation mod is allowed online, the check needs a hash
of the active mods' **contents**, in order. OpenEE64's sum covers ids, versions, start-up settings and native
registrations, but not file contents. The new lobby's `Identity.mods` field is already reserved for this
(`crates/ee_lobby_api/src/game.rs`).

**Saves.** They store integer ids, so a save made with other tables is not protected. Record the ordered mod list, and
refuse or warn on a difference.

**Media.** Mods for this game bring glTF and PNG. OpenEE64's bring `.cem` and `.sst`: the game imports those into its own
glTF and PNG files at its start (`ee_mods::media`), because players have no Python for `tools/eemodel`. The readers for
play still know only open formats.

## 5. Plan

Each stage is useful alone. Stop after any of them.

| Stage | Delivers | Runs | Done when |
|---|---|---|---|
| 1 (done) | `ee_mods`: `mod.ini`, order, table scripts, epochs, texts; a command-line tool, no game | Extended Ages, Extra Animals, NeoEE's tables (offline) | Merged tables compile; every table written again gives the same bytes |
| 2a (done) | Epochs by id in the code, the data and the AIs' scripts (5.1) | - | No behaviour changes without mods; an AI game with an epoch added at the front plays like one without |
| 2b (done) | Stage 1 in the game; a hash of the merged data in the join check; the mod list in saves | Extended Ages | Gates pass with no mods; EE-SIM is reproducible with the mod; a LAN join with other mods is refused (still to be played; the sum is tested) |
| 3 (done) | Media overlay and import: glTF and PNG, and the original forms | Extra Animals | The new animals appear in the editor and behave |
| 4 (done) | Tags, traits, upgrade lines, added civilizations | Civilization Units | Units are replaced, also after save and load |
| 5 (done) | The 31 simulation events and `ee.properties` | Script mods | The same seed gives the same trace on Windows, Linux and macOS |
| 6 (done) | The Mods page in iced (a tab of Game Settings, there only with mods), mod settings | - | Parity rules do not apply: it is new |
| 7 (done) | *Empire Earth* Classic as a mod, off by default ([CLASSIC_MOD.md](CLASSIC_MOD.md)) | - | `data/db` with the mod equals the original's tables, but for a written list |

### 5.1 Epochs by id

Epochs have ids in the data, and `ee_mods` renumbers every reference when their order changes. A number is only a
place in the loaded list, so no rule may compare it with a fixed one:

- **The code** asks for the era: `world.tech().era(epoch)` gives an `ee_data::era::Era`, the last epoch up to that place
  that the code knows by its id. An epoch a mod adds plays as the one before it.
- **The AIs' Lua** compares `view.era` with a name of `lib/era.lua` (`view.era >= ERA.copper`). `view.epoch` stays the
  place, for the next epoch, the last one and lists with an entry an epoch (`view.epoch_count`).
- **`mEpoch` in `dbobjects.csv`** names the unit's own epoch, or `none`. It named the epoch after until 2026-12-22.
- **`dbmusic`'s 14 flags** are not read; the songs come from `epochs.yaml`'s `music` lists.
- **Saves and scenarios** hold numbers, and the id of each (`ee_data::saved_rows`, save version 294): one that names a
  row the game lacks, or has at another number, is refused.

Units and technologies the code names are in one list, `ee_data::known`, checked against the tables at load.

### 5.2 The Art of Conquest as a mod

**Turned round (2026-12-23):** the original game becomes the mod instead: [CLASSIC_MOD.md](CLASSIC_MOD.md). What
follows is the first plan.

OpenEE64 has it as one. Two readings:

- **A content mod: feasible after stage 4.** Its units, technologies, Space Age, civilizations, texts and media
  become a mod folder; its rules stay in the engine, unused without the content. The check is exact: base tables plus
  the mod must equal today's `data/db`.
- **Swapping behaviour as well: not recommended.** OpenEE64's mod replaces 403 functions, about 62,000 lines, through
  a native module. We would carry two versions of much of the simulation.

It needs the original game's tables from an *Empire Earth* install, and the owner's approval to commit them: today's
exception for `data/db` covers only *The Art of Conquest*'s.

## 6. Risks and decisions

**Risks**

- **Permission.** Setrilo gave it (2026-12-22). The repositories have no license file all the same, so our code stays
  our own, and other people's mods are neither committed nor shipped here.
- **A moving target.** The API grew from 32 events (its plan document, 2026-12-04) to 63 (2026-12-18). Pin a supported
  API version, and refuse unknown calls by name.
- **Drift.** Compatibility lasts only while field names, string keys and vanilla row numbers stay put here. Add a check
  to `eedata.py` that fails when one changes.
- **Lua 5.4 and 5.5** differ (loop variables are read-only in 5.5, `global` is a keyword). No public mod was affected.

**Decided (2026-12-22)**

1. OpenEE64's format is *the* mod format. The `mod.yaml` layer of MODDING_PLAN 3.1-3.2 is dropped: two formats would
   split a small community.
2. Rules may be Lua. MODDING_PLAN 3.4 argued against it, mainly over lockstep and the C++ engine. The C++ is gone, and
   a deterministic Lua host already runs the computer players.

**Open**

3. How far to go after stage 7: [MODS_MISSING_PLAN.md](MODS_MISSING_PLAN.md) proposes stages 8 to 15.
4. A shared specification with Setrilo: one written API with a version number and shared test mods, so that a mod can
   say which games it runs on.
