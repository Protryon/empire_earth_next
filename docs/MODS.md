# Mods

Mods use [OpenEE64](https://github.com/Empire-Unearthed/OpenEE64)'s format, with Setrilo's permission (2026-12-22): a
mod folder and its Lua mean the same in both games. The code is ours (`crates/ee_mods`). Why, and the stages ahead:
[OPENEE64_MODS_RESEARCH.md](OPENEE64_MODS_RESEARCH.md).

**State: stage 4.** The game loads mods that change tables, epochs and texts, bring models, pictures and sounds, and
declare upgrade lines, civilizations and their traits. Events are still to come: a mod that uses them does not run, and
the game says so at its start.

## Playing with mods

Put the mod's folder in `Mods`, beside `Data`. It runs when its `mod.ini` says `DefaultOn = 1`; `config.yaml` has the
last word, by folder:

```yaml
mods:
  Extended Ages: on
  Extra Animals: off
```

- `Mods/mods.log` says what each mod did. A change needs a restart.
- Every player of a multiplayer game needs the same simulation mods: a sum of them and of the tables they changed is in
  the join check (`BuildIdentity`, `Identity.mods`). Cosmetic mods may differ, except for their models: the simulation
  reads a model's size and tag points, so every mod's models are in the sum.
- A saved game or a scenario holds the ids of its units, technologies and epochs, and the mods it was made with. It
  loads only where each id has the same number (`ee_data::saved_rows`); else the game names the mods it lacks.
- An epoch a mod adds plays as the one before it in every rule of the code and the computer players that names an epoch
  (`ee_data::era`).

Headless: `python -I tools/sim.py --mods <Mods folder> -- <EE-SIM options>`.

## Trying a mod without the game

```
cargo run -p ee_mods -- <Mods folder>                           # the mods that are on
cargo run -p ee_mods -- <Mods folder> --only "Extended Ages"    # just this one (repeatable)
      --out DIR              write the merged tables
      --media DIR            import the mods' models, pictures and sounds into a folder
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
| `Data/` | Models, pictures and sounds (below) |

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
- `ee` has `text`, `log`, `include`, `setting`, `mod`, `mods.active` and `epochs`, and what the next section names.
  Everything else OpenEE64 has there (events, forms, sockets) is refused by name. So are a unit's `roles`.
- *The Art of Conquest* is built in: `ee.mods.active("unearthed.aoc")` is true.
- An epoch can be added or moved, not left out.

## Upgrade lines, civilizations and traits

```lua
ee.upgrade_line("Old Trooper", "New Trooper", { epoch = ee.epochs.nano, cost = { food = 115, gold = 115 } })

ee.add_civilization("Moors", {                    -- a premade civilization, unless there is one of that name
    name = "moors", era = "prehistoric_to_dark_ages",   -- string keys
    upgrades = { { "Civ - Economy", "farming" }, { "Cavalry - Sword", "civ_bonus_speed" } },   -- or file = "x.civ"
    computers = { from = ee.epochs.dark, to = ee.epochs.renaissance },   -- when computer players may take it
})
ee.civilization("Japan"):tag("asian")
ee.trait("Samurai", { tags = { "japan" }, replace_unit = { "Inf06 - LongSword", "x06 Samurai" } })
ee.trait("Asian Houses", {
    tags = { "asian" },
    look_of = { "b  House", "x House - Asian", from = ee.epochs.middle },
})
ee.civilization_tag("japan"):replace_unit("Inf07 - Arquebus", "x07 Ashikagu Arquebus")
```

- **A tag** belongs to a premade civilization. Its file's name is one (`great_britain`). A player has a premade
  civilization when the upgrades are exactly that one's, whatever its name: a custom civilization with the same
  upgrades has the same traits.
- **`replace_unit`**: the old unit's technology makes the new unit, at the new one's price and under its name and
  picture, in the old one's place on the panel. The new unit's own technology is hidden. When the player gets the
  civilization, the units there are turned into the new ones. What improves, upgrades or converts the old unit does it
  to the new one. Of two traits that replace a unit, the first declared one does.
- **`look_of`**: the unit has the other's model, size and picture in those epochs (`from`, `to`, or `ages = { ... }`),
  and stays itself in everything else. After the last of them it keeps the look until an epoch gives it a new model.
- A saved game holds the replacements that were made. A scenario that is loaded, or tested from the editor, gets the
  traits of its players' civilizations, but its units stay as they were placed. The editor itself shows none.
- Computer players see the new unit where the old one was, made by the old one's technology
  (`World::technology_of`). A script that names the old unit does not find it.

In the code: `ee_mods::civilizations` reads the declarations (`ee_data::traits`), and `ee_sim::tech::traits` applies
them, through the event engine of the game's own technologies.

## Models, pictures and sounds

A file in the mod's `Data` goes before the game's of the same name; of two mods, the later one's. `ee.mod.use("Folder")`
puts that folder's own `Data` on top.

| Folder | For a mod made for this game | Read for mods that exist |
|---|---|---|
| `Data/Models` | glTF 2.0: `<name>.glb`, or `<name>.gltf` with its `.bin` | `.cem`, version 2.0 |
| `Data/Textures` | `<name>.png`; more frames are `<name>@1.png`, `<name>@2.png`, ... | `.sst`, `.tga` |
| `Data/Sounds` | `.wav`, `.mp3` | |

- **Use glTF and PNG.** OpenEE64 reads only the original forms. A mod for both games can hold both: here the glTF or PNG
  goes first. What the game takes from a glTF (one mesh primitive for each material, morph targets as frames, empty
  nodes as tag points) is in [MODEL_FORMATS.md](MODEL_FORMATS.md) 4; a file from an editor needs no `EE_model` part.
  `python -I tools/eemodel/eemodel.py convert x.cem x.gltf` converts the original forms, both ways.
- A model's picture is the graphic's `texture_name`, in `Data/Textures`. One inside the glTF is not used.
- A picture of a mod is used at its own size: the 4x texture pack does not replace it.
- A model or picture that cannot be read stops the mod. So does any other folder in `Data` (map scripts, for one): it is
  not read from a mod yet.

At its start the game writes what it needs to `Mods/.imported/<folder>`: each model as one `.glb`, read back and compared
with the model it came from, and each picture as PNG. This is done again only when the mod's files change. The folder can
be deleted at any time.

## How it works

1. `manifest` finds the mods and puts them in order: the player's, with each mod after those it requires.
2. The scripts edit the tables' compiled rows (`table`, `things`), so a number a script sees is the game's number.
3. `emit` writes each changed table as text again, with an id on every row and every reference as an id. The epochs
   are numbered by their new order, and every table that names one is written too.
4. The result is compiled and compared with the edited rows, byte for byte. A difference fails the load.

5. `media` imports the mod's models, pictures and sounds.

In the game, `ee_game::mods::start` does this once, when the data path is first made. `gamecpp::db_text` serves the
changed texts, and `update_data_paths` puts the imported folders in front of `Data`. With no mod on, nothing is read and nothing changes.

Scripts must leave the same tables on every player's machine. The Lua state has a fixed hash seed, `ee_lua::sort` in
place of `table.sort`, no `math.random`, no files and no clock, and limits on instructions and memory.

Tests: `cargo test -p ee_mods`. One writes every table of `data/db` through `emit` and wants the same bytes back; the
others run small mods over `data/db`. Other people's mods are not kept in this repository.
