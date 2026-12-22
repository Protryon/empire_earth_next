# Mods

Mods use [OpenEE64](https://github.com/Empire-Unearthed/OpenEE64)'s format, with Setrilo's permission (2026-12-22): a
mod folder and its Lua mean the same in both games. The code is ours (`crates/ee_mods`). Why, and the stages ahead:
[OPENEE64_MODS_RESEARCH.md](OPENEE64_MODS_RESEARCH.md).

**State: stage 1.** Mods run offline, with the tool below. The game does not load them yet.

## Trying a mod

```
cargo run -p ee_mods -- <Mods folder>                           # the mods that are on
cargo run -p ee_mods -- <Mods folder> --only "Extended Ages"    # just this one (repeatable)
      --out DIR              write the merged tables
      --skip-unsupported     go on past what this game has not yet: to try a mod's tables, not for play
```

It prints what each mod did, then loads the merged tables with the game's own compiler. The exit code is 0 when every
mod that should run did and the tables load.

## A mod

| In `Mods/<folder>/` | What |
|---|---|
| `mod.ini`, `[Mod]` | `Id`, `Name`, `Version`, `Description`, `Kind = simulation` or `cosmetic`, `Requires = id, id`, `DefaultOn = 1` |
| `main.lua` | The script; it includes the others. Without it, every `.lua` file runs, in the order of the names |
| `Strings/<langid>.txt` | Texts by key, one file per language (`0409.txt` is English) |
| `config.ini` | Settings the player can change; the player's values are in `Mods/<folder>.ini` |
| `Data/` | Media. Not read yet (stage 3) |

```lua
unit "s08 Imperial Battleship" { hit_points = 3500 }      -- changes a thing that is there
unit "Test Tank" {                                        -- makes one: a copy with changes
    based_on = "s08 Imperial Battleship",
    stats_of = "s09 Royal Battleship",
    epoch = ee.epochs.digital,
}
technology "Gas Lamp" { prerequisites = { "Steam Engine Tech" }, obsolete = nil }
ee.text("epoch_note", "A new text")
local tin = ee.epochs.add("tin", "Tin Age", { after = ee.epochs.bronze })
for u in unit:rows() do if u.epoch == nil then ee.log(u.mName) end end
```

- There is a word for each of 36 tables (`crates/ee_mods/src/kinds.rs`). A field goes by the table's own name
  (`mHitPoints`) or its plain one (`hit_points`).
- `name`, `index` and `remove` are functions of a thing. Where a table has a field of that name, read the field by its
  own: `u.mName` for a unit.
- Mistakes are errors: an unknown field, thing, epoch, string key or global stops the mod. A mod that fails leaves no
  trace, and the mods that require it do not run either.
- `ee` has `text`, `log`, `include`, `setting`, `mod`, `mods.active` and `epochs`. Everything else OpenEE64 has there
  (events, traits, civilizations, forms, sockets) is refused by name. So are a unit's `roles`.
- *The Art of Conquest* is built in: `ee.mods.active("unearthed.aoc")` is true.
- An epoch can be added or moved, not left out.

## How it works

1. `manifest` finds the mods and puts them in order: the player's, with each mod after those it requires.
2. The scripts edit the tables' compiled rows (`table`, `things`), so a number a script sees is the game's number.
3. `emit` writes each changed table as text again, with an id on every row and every reference as an id. The epochs
   are numbered by their new order, and every table that names one is written too.
4. The result is compiled and compared with the edited rows, byte for byte. A difference fails the load.

With no mod on, nothing is read and nothing changes.

Scripts must leave the same tables on every player's machine. The Lua state has a fixed hash seed, `ee_lua::sort` in
place of `table.sort`, no `math.random`, no files and no clock, and limits on instructions and memory.

Tests: `cargo test -p ee_mods`. One writes every table of `data/db` through `emit` and wants the same bytes back; the
others run small mods over `data/db`. Other people's mods are not kept in this repository.
