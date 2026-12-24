# Mods

Mods use [OpenEE64](https://github.com/Empire-Unearthed/OpenEE64)'s format, with Setrilo's permission (2026-12-22): a
mod folder and its Lua mean the same in both games. The code is ours (`crates/ee_mods`). Why, and how it was planned:
[OPENEE64_MODS_RESEARCH.md](OPENEE64_MODS_RESEARCH.md).

**State (API 1.4).** The game loads mods that change tables, rules, epochs and texts, bring models, pictures, sounds,
random maps and computer players, declare upgrade lines, civilizations and their traits, run handlers for the
simulation's events, change what the screen shows, open screens of their own and add to the scenario editor; the player
chooses them on a page of the settings. What OpenEE64 has beyond that is in
[MODS_MISSING_PLAN.md](MODS_MISSING_PLAN.md): a mod that uses it does not run, and the game says so at its start.

## Playing with mods

One mod comes with the game, off until it is turned on: **Empire Earth Classic**, the content of the original *Empire
Earth* ([CLASSIC_MOD.md](CLASSIC_MOD.md); `mods/` in the repository, `Mods` beside the game's `Data`).

Put the mod's folder in `Mods`, beside `Data`. Game Settings then has a **Mods** tab: the mods in the order they run,
each with its switch, what it is, why it does not run if so, and its settings. The arrows beside the list move the
chosen mod up or down.

- OK writes the changes and reads **Restart** when they make another game than the one that runs: it then starts the
  game again. During a game OK stays OK, and the changes wait for the next start.
- Restore Defaults on this tab puts the chosen mod's settings back; the other tabs are left alone.

A mod runs when its `mod.ini` says `DefaultOn = 1`; `config.yaml` has the last word, by folder. Its order is the order
the mods run in, and those it does not name come after them, by name:

```yaml
mods:
  Extended Ages: on
  Extra Animals: off
```

- `Mods/mods.log` says what each mod did. A change by hand needs a restart too.
- A mod's settings are in `Mods/<folder>.ini`, as in OpenEE64, with one difference: every changed setting needs a
  restart here, not only those with `Startup = 1`, as a mod's script runs only when the game starts.
- Every player of a multiplayer game needs the same simulation mods: a sum of them and of the tables they changed is in
  the join check (`BuildIdentity`, `Identity.mods`), and a player it refuses is told that the mods differ. Cosmetic mods
  may differ, except for their models: the simulation reads a model's size and tag points, so every mod's models are in
  the sum.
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
| `mod.ini`, `[Mod]` | `Id`, `Name`, `Version`, `Description`, `Kind = simulation` or `cosmetic`, `Requires = id, id`, `Replaces = unearthed.aoc`, `DefaultOn = 1` |
| `main.lua` | The script; it includes the others. Without it, every `.lua` file runs, in the order of the names |
| `Strings/<langid>.txt` | Texts by key, one file per language (`0409.txt` is English) |
| `config.ini` | Settings the player can change; the player's values are in `Mods/<folder>.ini` |
| `Data/` | Models, pictures, sounds, random map scripts and computer players (below) |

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

- There is a word for each of 37 tables (`crates/ee_mods/src/kinds.rs`). A field goes by the table's own name
  (`mHitPoints`) or its plain one (`hit_points`).
- Three things are this game's own, and OpenEE64 refuses them:
  - `"@<id>"` is a name too: the row whose id in `data/db` is that, as `effect "@epoch_nano_5"` for one that has no name.
    A row named so itself goes first.
  - A field that names a row of another table takes its name or the thing itself, alone and in a list:
    `mProjectileType = "Artillery Shell"`, `event("Epoch Nano").effects:append "@epoch_nano_5"`. -1 is no row in all of
    them, also where the table holds 4294967295. Another field of whole numbers takes a thing for its number:
    `mCommand0 = button "Stop"`. Read, such a field is a number, as before.
  - `list:find(value)` is the first place in a row's list that holds the value, or nil.
- A unit's `tile_size` is at least 1: a smaller one is an error, as is a class without a size in `data/db`.
- `name`, `index` and `remove` are functions of a thing. Where a table has a field of that name, read the field by its
  own: `u.mName` for a unit.
- Mistakes are errors: an unknown field, thing, epoch, string key or global stops the mod. A mod that fails leaves no
  trace, and the mods that require it do not run either.
- `ee` has `text`, `log`, `include`, `setting`, `mod`, `mods.active` and `epochs`, and what the next sections name.
  Everything else OpenEE64 has there (sockets, the machine's numbers) is refused by name.
- *The Art of Conquest* is built in: `ee.mods.active("unearthed.aoc")` is true, and a mod may require it. A mod with
  `Replaces = unearthed.aoc` leaves its content out (Classic, [CLASSIC_MOD.md](CLASSIC_MOD.md)): it runs before all
  others, and with it on, that is false.
- A row can be left out (`unit("Zeppelin"):remove()`). Entries of civbuilder.yaml and civpowers.yaml that name it go
  with it.
- Three words are this game's own: `civ_power`, the rows of dbcivpowers; `ee.rules` (next section); and
  `ee.leave_out_maps { "Mars" }`, which takes the game's own random maps off the lists (it adds to
  `ee.rules.gameoptions.maps_left_out`).
- An epoch can be added, moved or left out (`ee.epochs.space:remove()`). Its technologies go with it, a unit of that
  epoch is of none, and what was obsolete from it on never is.

### A unit's roles

Some things the rules let a unit do stand in no column: farms, priests, what enters a navy yard. A unit's `roles` list
them by name, and a mod may give the unit others.

```lua
unit "b  Granary" { roles = { "food_drop_site", "shore_site" } }   -- it has these and no other
for _, role in ipairs(unit("b  Farm").roles) do ee.log(role) end   -- a copy: "farm"
```

- The names are OpenEE64's 30, with what each does, in `crates/ee_data/src/unit_roles.rs`. An unknown one is an error.
- Roles go by the unit type. A copy that keeps its source's unit type has its source's roles; to give it others, give it
  a `unit_type` of its own first (one block may do both). After that its unit type stays as it is.
- Most roles are asked of the unit alone. A few also need what the role works with: a `farm` still needs a farm's
  columns, and `airplane` does not make a unit fly.
- The Classic computer player goes by unit types where it plans its buildings, so it does not farm on a unit that a mod
  makes a `farm`. Another computer player finds the roles in `ai.class(type).roles`.
- `enables_space_travel` and `chosen_in_threes` do nothing by themselves: only the original's computer player asked for
  them.

## Rules

`ee.rules` holds the rules documents of `data/db` ([DATA_FORMATS.md](DATA_FORMATS.md) 8.8) by the names in the files:
`combat`, `gameoptions`, `civbuilder`, `civpowers` and `aipersonalities`. OpenEE64 has no such thing, so a mod for both
games tests `if ee.rules then`.

```lua
local rules = ee.rules
rules.combat.damage.minimum = 2
rules.combat.damage { ally_factor = 0.5, fanatic_factor = "fanaticism.F2" }   -- several keys, checked together
rules.combat.morale.buildings:append(unit "b  Town Center")                    -- a row stands for its id

local options = rules.gameoptions
options.map_sizes:append { id = "vast", name = "vast_map", tiles = 300, script_size = 5 }   -- name: a string's key
options.map_sizes.small.tiles = 64                -- an entry of a list by its id, or by its place: map_sizes[2]
options.map_sizes:remove("tiny")
options.defeat_without_recovery = nil             -- a key left out has the game's default
for _, size in ipairs(options.map_sizes) do ee.log(size.id, size.tiles) end
```

- Each write is checked by the game's own reader of the document: an unknown key, a wrong type, a number out of its
  range, or an id that names nothing is an error at that line, and changes nothing. Two keys that depend on each other
  (`start` and `full` of `epoch_pressure`) are changed in one block.
- A key that a document does not say is an error to read; in an entry of a list it is nil.
- An entry of civpowers or an effect is found by its `power` or its place. An entry that names a row goes with it when a
  mod takes the row out.
- Only a simulation mod changes them, while its scripts first run. A cosmetic mod and a handler can read them.
- What epochs.yaml says (songs, the citizen's looks) belongs to the epochs, not to `ee.rules`.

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

### The civilization builder

```lua
local elite = ee.civ_builder.category("Elite Units")         -- the mod's own; made when it is first named
elite:power("Royal Guard", { cost = 6, replace_unit = { "Inf04 - Short Sword", "x04 Royal Guard" } })
elite:power("Asian Houses", { cost = 5, look_of = { "b  House", "x House - Asian" } })
```

- A category has its place among the game's by the alphabet. Each power is an upgrade with a price in the builder's points,
  bought once. It gives what a trait does (`replace_unit`, `look_of`) and raises nothing.
- Its name is shown as it is written, or as the text `civ_power_<name>` (`civ_category_<name>` for the category) of the
  mod's `Strings` in the player's language.
- `ee.add_civilization` names a power like any upgrade, `{ "Elite Units", "civ_power_royal_guard" }`, and its
  `computers` lets computer players have that civilization.
- A saved civilization holds a power by the mod's id and its name (`mod_my_mod_elite_units.mod_my_mod_royal_guard`). A
  game without the mod refuses the file.
- A category that the game or another mod has is an error.

In the code: `ee_mods::civilizations` reads the declarations (`ee_data::traits`), and `ee_sim::tech::traits` applies
them, through the event engine of the game's own technologies.

## Events

```lua
ee.properties.unit { hits = 0 }                    -- declared once, each with its default
ee.properties.player { score = 0, share = 0.5 }
ee.properties.game { wave = 1 }

ee.on("unit_damaged", function(unit, attacker, damage)
    local u = ee.properties.unit[unit]
    u.hits = u.hits + 1
end)
ee.on("damage_dealt", function(unit, target, damage)   -- a question: what it returns is the answer
    if target and ee.properties.unit[target].hits > 9 then return damage * 2 end
end)
ee.on("epoch_advanced", function(player, epoch)
    local p = ee.player(player)
    if p.computer and p:spend { gold = 100 } then p:add_tag("rich") end
end)
```

| Event | Arguments | When |
|---|---|---|
| `players_created` | | A new game's players are there, with their first units |
| `civilization_applied` | player | The traits of its civilization are in place |
| `game_started`, `game_loaded` | | All of a new or a saved game is there |
| `game_saving` | | Before a game is written, on the machine that saves it |
| `player_tick` | player | At each tick, before the units move; nature is player 0 |
| `tick_end` | | The last thing of a tick |
| `unit_placed`, `unit_completed` | unit | It is on the map; it is built |
| `unit_removed` | unit | It is about to leave its player's counts |
| `unit_killed` | unit, killer or nil | |
| `unit_damaged` | unit, attacker or nil, damage | Before the hit points go |
| `unit_converted` | unit, the new unit | It went over to another player, or became another unit |
| `unit_action_changing` | unit, its action or 0, the new action | |
| `unit_action_changed` | unit, action | After an action that an order or a rule started. The ones that follow by themselves (walking on, the next swing) have only `unit_action_changing` |
| `research_queued`, `research_cancelled` | unit, technology | |
| `research_completed` | player, technology or epoch | |
| `epoch_advanced` | player, epoch | |
| `shot_fired` | unit, target or nil | |
| `projectile_hit` | projectile | |
| `cargo_loaded`, `cargo_unloaded` | carrier, cargo | Not when the cargo is lost with its carrier |

| Question | Arguments, the answer so far last |
|---|---|
| `damage_dealt` | unit, target, damage |
| `conversion_chance`, `can_convert` | priest, target, chance or yes/no |
| `tech_cost` | player, technology, resource, cost |
| `payment` | player, technology, unit class, scale, paid |
| `can_afford` | player, technology, unit class, scale, count, one resource, yes/no |
| `age_gate` | player, technology, whether its epoch keeps it back |
| `command_marker` | unit, command, whether the marker is shown |
| `can_buy_civ_attribute` | player, category (its number among the `civ_attribute` rows with an index above 0), yes/no |
| `unit_limit_step` | a unit limit in the set-up screens' list, the step to the next |

- A unit is its number, the same in a save and on every machine. A player is its number too; `ee.player(n)` is what a
  script reads and changes: `civilization`, `premade`, `tags`, `computer`, `epoch`, and the functions `researched`,
  `tech_shown`, `available`, `hide_tech`, `show_tech`, `research`, `resource`, `spend`, `convert_units`, `has_tag`,
  `add_tag`, `give_trait`, `replace_unit` and `texture_layer`. `ee.game.kind` is `random_map`, `scenario` or
  `campaign`.
- Each handler of a question gets the answer of the one before it. One that returns nothing leaves it.
- **What must last goes into `ee.properties`**: it is saved, checked between the players, and gone with its unit. A
  script's own variables start anew with each game and each load. A value keeps its default's type: a whole number, a
  fraction, or yes and no.
- `tech_cost`, `can_afford`, `can_convert` and `age_gate` are asked by the interface as well, so their handlers may not
  change anything. An attempt is an error in `mods.log`; so is any other mistake in a handler, once for each. The game
  goes on without that handler's answer.
- `can_buy_civ_attribute` is asked for each upgrade as a player gets a civilization, and for what a unit's adaptation
  takes from another. A no passes that upgrade over, unpaid. The builder's screen does not ask it.
- `unit_limit_step` is asked at the set-up screens, where no game runs: `ee.player` and the properties are errors there.
  A step below 1 is refused.
- In Lua, `^` and `/` give fractions: use `//` for a whole number.
- Two things differ between machines, and nothing stops a script from using them: the text of a table or a function
  (`tostring({})`), and the order of `pairs` over a table whose keys are tables or functions. Use names or numbers as
  keys.

Different from OpenEE64:

- What a `game_saving` handler writes into its properties is in the save only. The game that goes on has the values from
  before, since the other players' games do not know of the save. It cannot change the players.
- A cosmetic mod can hear these events, not answer the questions or change the game. It hears them at the next frame,
  in the state of the next section, not in the tick.
- `civilization` of a player with a premade civilization is its file's name.
- `player:replace_unit` with a pair that no trait declares leaves the button of the old unit on the panel.
- A unit that is still being made has no number yet: there it is `nil`, and nothing is told of it. OpenEE64 gives
  4294967295 for each.
- `unit_converted` comes when the new unit is on the map, after its `unit_placed`, so that a script can carry the old
  unit's properties over. They stay until the end of that tick.

The simulation tells its events through `ee_sim::mods` (`World::announce`, `ask_mods`, `inquire_mods`); `ee_game::mods`
joins them to the scripts (`ee_mods::handlers`). Each game starts the scripts again, twice: one state for the
simulation, one for what the interface asks of its rules.

## What the screen shows

```lua
ee.camera_shape { field_of_view = 40, view_distance = 50, fog_start = 0.7 }
ee.retexture("Inf04 - Phalanx", "textures\\red_phalanx", { from = ee.epochs.bronze })
ee.trait("Red Houses", { tags = { "japan" }, retexture = { "b  House", "textures\\red_house" } })

ee.on("unit_opacity", function(unit, opacity) if unit % 2 == 0 then return opacity * 0.5 end end)
ee.on("selection_card", function(unit, class, family) return family end)    -- one card for each family
ee.on("frame_shown", function(milliseconds)
    ee.store.set("Seen", "Frames", tostring(1 + (tonumber(ee.store.get("Seen", "Frames")) or 0)))
end)
```

| Event | Arguments, the answer so far last | When, and what the answer does |
|---|---|---|
| `command_buttons` | unit | The buttons of the selected unit were laid out |
| `frame_shown` | milliseconds since the last | Before a frame of a game or of the menus is drawn; not in a LAN or Internet lobby, nor while a saved game loads |
| `unit_opacity` | unit, opacity | For each unit on the screen in each frame. Below 1 it is drawn translucent |
| `can_gather` | player, target, resource, yes | The pointer and the right click over what the selected workers can gather from. With no, the pointer is a red X and the click sends them there |
| `selection_card` | unit, unit class, family, category, -1 | Once for a unit, while it stays selected. Units for which the same handler gave the same number share a card in the icon bar: the first one's picture and the average of their health. A click selects them, a right click drops them |
| `selection_card_number` | the card's first unit, its units, that number or -1 | The number on the card, less than 0 for none |
| `production_number` | unit, technology, how many are queued, whether one is being made, that number or -1 | The number on a production button, less than 0 for none |
| `camera_follow_ends` | unit, yes | A click on the map while the camera follows the unit. With no, it goes on following |
| `camera_pitch` | zoom, mode (0 normal, 1 epic, 2 world, 3 free), pitch | When the zoom, the mode or the game's own pitch changed. In radians |
| `lobby_key_needed` | | Never: this game's lobby has no keys |

- **The scripts have one more state for these**, from the game's start to its end: a variable that such a handler sets
  is not there for a handler of the simulation, and the other way round. A cosmetic mod runs in this state only.
  Handlers read the game (`ee.player`, `ee.properties`) and change nothing in it.
- `ee.camera_shape` takes the field of view in degrees (30 without a mod), the distance up to which the world is drawn
  (35) and the part of it where the fog starts. Of two mods that give one of them, the later one's counts. The free
  camera keeps its own distance.
- `ee.retexture(unit, texture, epochs)`, or a trait's `retexture` for its players only: the unit is drawn with a texture
  of `Data/Textures` on the parts that have its graphic's own. A player's traits go first, then the declarations in the
  mods' order; the first that covers the epoch counts. The unit has its own texture until the picture is read.
- `ee.store.get(section, name)` and `ee.store.set(section, name, text)` keep values on this computer, in the mod's file
  `Mods/<folder>.ini` beside its settings, which a script cannot write (`[Settings]`, `[Permissions]`).
- `ee.sound.statistics()` gives `channels`, `in_use` and `samples`: by a sample's id, how often it was `asked` for,
  `played`, `replaced`, `paused` and `dropped` since the game's start. It is nil without sound.

Different from OpenEE64:

- There, these handlers share the variables of the scripts with the simulation's, and nothing stops a game from
  depending on them.
- `ee.store` and `ee.sound` are this machine's own, so the scripts of a simulation mod get nil and `false` from them
  while they make the tables. In a handler of the simulation, and of what the interface asks of the rules, they are an
  error.
- The pointer of fishing boats asks `can_gather` too, as their click does in both games.

`ee_game::mods::presentation` calls the handlers, each time with the world that the interface's or the drawing thread
has borrowed; `mods::textures` finds and reads the units' textures.

## The scenario editor

```lua
ee.ui.editor_row("Brush", { tab = "terrain" })             -- a row above the tab's panel
ee.ui.editor_control("Limit", { kind = "check_box", text = "brush_limit", width = 140, row = "Brush" })
ee.ui.editor_control("Steepest", { kind = "edit_box", text = "0.2", width = 60, beside = "Limit", side = "right" })

ee.on("editor_paint_tile", function(x, y, height, slope, cliff)
    if ee.ui.value("Limit") then return slope <= (tonumber(ee.ui.value("Steepest")) or 1) end
end)
ee.on("editor_unit_listed", function(class, palette, owner, listed) return listed and class ~= 12 end)
ee.ui.editor_key("ctrl+f10", "press", function(key, what)   -- the selected units in a line
    local places = {}
    for i, id in ipairs(ee.ui.editor_selection() or {}) do
        places[i] = { id = id, x = 20.5 + i, y = 20.5, facing = 0 }
    end
    ee.ui.editor_place(places)
end)
```

| Event | Arguments, the answer so far last | When, and what the answer does |
|---|---|---|
| `editor_map_made`, `editor_elevation_made`, `editor_terrain_made`, `editor_units_made`, `editor_game_page_made`, `editor_made` | | In this order, once the editor and its tabs are there. The game makes it once and keeps it when it is left, also through a game, until the program ends |
| `editor_game_page_loaded`, `editor_game_page_saved` | | The page of the game's options took them from the scenario, or gave them to it |
| `editor_game_page_closed`, `editor_units_closed`, `editor_terrain_closed`, `editor_elevation_closed`, `editor_map_closed` | | In this order, when the editor goes. The tabs' four go to the last mod first |
| `editor_units_update` | whether something is being placed | At each pass of the unit tab |
| `editor_unit_listed` | unit class, palette (the button's place, from 0), owner (0 World, 1 Players), whether it is listed | For each class that the owner can place, when the unit list is filled |
| `editor_can_place` | unit class, player, x, y, whether it can stand there | For each part of what is placed or moved, at each pass. An airport stands only if its runway does |
| `editor_paint_tile` | x, y, height of its middle, height between its lowest and highest corner, whether it is a cliff, yes | For each tile under the terrain brush, and for each tree or ambient unit that the brush plants |
| `editor_create_map` | kind (0 blank, 1 random, 2 by seed), the size list's line from 0 | Create Map. With no, nothing is made until the mod calls `ee.ui.create_map()` |
| `editor_right_drag` | x, y where it began, facing | The selected units are turned by a drag of the right button |
| `editor_action` | an action's number, whether it is done | Before and after each change to the scenario. `ee.editor_actions.paint_terrain` and the others name them. Once done, it goes to the last mod first |

| In a handler of what the screen shows | Without an editor: nil, or false |
|---|---|
| `ee.ui.value(name)` | What a control shows: text, yes or no, or a list's line from 0 |
| `ee.ui.editor_selection()` | The ids of the selected units |
| `ee.ui.editor_unit(id)` | `{ x, y, facing, unit_class, player, size }` |
| `ee.ui.editor_place(places)` | Puts the units that can turn at their places, as one action |
| `ee.ui.refill("units.unit_list")` | Fills the unit list again |
| `ee.ui.create_map()` | Makes the map that this mod held back; the mods after it are asked first |
| `ee.ui.scroll_camera(dx, dy)` | One step of the arrow keys, each -1, 0 or 1 |
| `ee.ui.string(id)` | The game's string of that number |

- **Rows and controls** are declared while the scripts first run, on the tabs `map`, `elevation`, `terrain` and `units`.
  Each mod's row stands above the ones before it. A control is a `button`, `check_box`, `edit_box`, `label` or
  `combo_box` (with `items`). It stands in a `row` of the mod's, or `beside` another control at a `side` of it: one of
  the editor's own (`ee_mods::editor::ROLES` has their names, such as `terrain.type_list`), one of the mod's, or
  another mod's as `"modid:Name"`. A control without room is left out, and `mods.log` says so.
- **Keys** are `ee.ui.editor_key(key, moment, handler)`, with `ctrl+`, `shift+` or `alt+` before the key and the moment
  `press`, `held` or `release`. The handler gets both words.
- **`ee.ui.on`** ("Screens") hears a mod's controls here too: `click` of a button, `click`, `checked` and `unchecked` of
  a check box, `selected` of a combo box and `changed` of an edit box. The handler gets the control's name and the
  event, and `ee.ui.value` has the new value.
- **Handlers change nothing at once.** What they ask for is done at the editor's next pass, in the order asked, and
  waits for no key or click. Until then `ee.ui.editor_unit` gives the old place.
- **None of it reaches a game**, or a scenario that is tested from the editor: there `editor_selection` and
  `editor_unit` give nil, and what is asked for is not done and gives false. A cosmetic mod may use all of it.

Different from OpenEE64:

- The editor cannot undo. `editor.undo_button`, `editor.redo_button` and `units.title_label` are names without a
  control: what stands beside one is left out, and the actions `undo` and `redo` never come.
- The rows of the units tab begin at the right of its pane, not above it.
- The editor's own keys (`1` to `8`, `T`, `;`, `/`) come before a mod's. `f9` takes a picture of the screen here: a
  mod's key with it is left out, and `mods.log` says so.
- The editor's own controls call no handler: `ee.ui.on` for one is left out, and `mods.log` says so. `editor_action`
  tells what they did. The functions of "Screens" that change a control (`text`, `show`, ...) do not change one of the
  editor's, nor one that a mod gave it; only `ee.ui.value` reads both.

`ee_mods::editor` keeps what the scripts declared, `ee_game::editor::editor_mods` places it, and `ee_game::mods::editor`
calls the handlers.

## Random maps and map sizes

```lua
ee.map_size("Enormous", { text = "map_size_enormous", width = 300, height = 300 })
```

- **Maps:** each `.rmv` script in the mod's `Data/Random Map Scripts` is a map type in every list. One with the name of
  a game's map stands for it. A script, or a file that a script includes (`Common/...`), comes from the last mod that
  has it, else from the game: a mod holds only the files that differ.
- A map's title is the string that `StringTableID` names, by number or, for a mod's own string, by key. Without one the
  file's name is shown.
- **Sizes** follow those that are there, in every list and in the order of the mods. `text` is a string's key; without a string
  the name is shown. The scripts have a part for each of the game's sizes: a new size takes the part of the next larger
  one, and one past 220 tiles the part of Gigantic.
- Different from OpenEE64: `width` and `height` must be equal, since this game's maps are square.
- A game on 500 x 500 tiles takes 404 MB in EE-SIM; on Gigantic's 220 x 220 it takes 198 MB.
- A saved game holds its map: it goes on without the mod, if nothing else of the mod is in the game.
- Both are the simulation's: a cosmetic mod's scripts are not read, and it can add no size. The scripts are in the sum
  that the join check compares.
- A size is an entry of `ee.rules.gameoptions.map_sizes`, as `append` makes one. A mod may change or remove it there.

## Commands

```lua
ee.command("hire", function(player, count, note)     -- in a simulation mod, while its scripts first run
    if ee.player(player):spend { gold = 100 * count } then ... end
end)
```

A command is what a player asks of the game through a mod. It travels as one of that player's inputs, and its handler
runs in the same tick on every machine; it can do what the handler of an event can.

- `player` is the player whose machine sent it. The message does not say who that is: the host does, by the connection
  it came through.
- After it come up to five values: whole numbers of 32 bits, finite numbers, true or false, and texts of up to 255
  bytes. A name has up to 64 bytes and a whole message up to 512. These limits are OpenEE64's.
- Check what the values say. A player's machine can send anything that has the right form, at any time.
- A command that is not whole, or that no running mod has, is dropped on every machine, with a line in `mods.log`.
- Replays hold the commands with the other inputs.
- `ee.ui.send` ("Screens") sends one. A command is dropped, not kept, while a game with other players is paused.

In the code: `ee_data::mod_commands` is what the message `EEMModCommand` carries, `ee_mods::handlers::Handlers::command`
runs it and `ee_game::mods::running::send_command` sends it. The fixture's `modcommand` sends one in a test
(`lan_game.py --mod-command`).

## Screens

A mod can put forms of its own on the screen, in a game and in the menus:

```lua
ee.ui.form("Market", { based_on = "Diplomacy Screen" })          -- the scripts' first run makes them
ee.ui.control("Market Title", { based_on = "D OK Button", form = "Market", control_type = 15 })
ee.ui.control("Market Buy", { based_on = "D OK Button", form = "Market",
                              string_table_begin = "my.buy" })   -- a key of the mod's Strings/0409.txt
ee.command("buy", function(player) ee.player(player):spend { gold = 50 } end)

ee.ui.on("Market", "open", function() ee.ui.text("Market Title", "my.title", 50) end)
ee.ui.on("Market Buy", "click", function() ee.ui.send("buy") end)
ee.on("command_buttons", function(unit) ee.ui.open("Market", { pause = true }) end)
```

- `ee.ui.form(name, { based_on = "...", ... })` is a copy of a form of `dbuiforms` with its backgrounds and nothing on
  it. `ee.ui.control(name, { based_on = "...", form = "...", ... })` is a copy of a control of `dbuicontrols` on a
  mod's form; without `form` it goes where its source is. The other names in the braces are the table's fields.
- **The game's own forms cannot be changed**, only copied: this game does not make them from the tables. The kinds of
  control that a mod's form can have are pictures (`control_type` 0), buttons (1 and 28; 27 can blink), check boxes (2),
  radio buttons (11), labels (15, 16 for several lines), edit boxes (8, 6 for numbers), sliders (17, 18 upright), and
  art. A tool tip (24) may be there; the help shows at the pointer with it or without.
- **Art** is a control that the mod draws: `art = { layer, ... }`. A layer is a piece of a texture of `Data/Textures`
  (`texture`, `rect = { left, top, right, bottom }`), a `picture` of a unit, a technology or a button, a `text`, or an
  `area` that answers the pointer. It has `at`, `size`, `color`, `opacity`, `saturation`, `fill`, `round` and `name`; an
  area has a `tip`. Sizes are in the form's pixels, or in the window's with `pixels = true`. The mouse's wheel over the
  art moves the slider that `wheel` names. A `rect` is in the texture's own pixels, and the game's button pictures are
  64 or 128 wide: `picture` takes the whole of one.
- **Place:** a form keeps the shape that it was designed in, in the middle of the window. One whose offsets go from 0 to
  1 covers a window of any shape. An offset of type 0 is measured from the window's left or top edge, of type 3 from its
  right or bottom edge, of type 4 as a part of the design. A framed background has edges with `attribute1`, large
  corners with `attribute2`, and is plain with neither.
- `ee.ui.on(name, event, function)`: a control's events are `click`, `press`, `right_click`, `double_click`, `checked`,
  `unchecked`, `changed`, `enter` (in an edit box), `over` and `out`; a form's are `open`, `close`, `tick` (the game
  went on) and `command` (a command of the mod has run). The function gets the name, the event, and a slider's value or
  the name of the art's area.
- **The game's own forms** have the same four events, by their names in `dbuiforms`:
  `ee.ui.on("Single Player Menu", "open", function() ee.ui.open("Market") end)`. The panels of a game are the
  `"Scott Main Game Form"`. The handlers run once the game's own form is up, or gone. A form that another lies over is
  still open: the main menu opens once, when the program starts.

The other functions are for the handlers of what the screen shows, also those of `ee.on`:

| Function | What |
|---|---|
| `open(form, { pause = true })`, `close(form)` | Opens it over what is there. `pause` holds a game of one player. Only the form in front closes; the answer says whether it did |
| `text(control, key, ...)`, `format(key, ...)` | Shows a string, or gives it, with `{1}`, `{2}` filled with the values |
| `show(control, on)`, `group(form, number, on)`, `blink(button, on)` | A control shows while its group is on; group 0 is on when the form opens |
| `picture(control, unit)` | The picture of a unit, a technology or a button |
| `art(control, layers, part)`, `fill(control, layer, share, part)`, `tint(control, color, saturation)`, `scroll(control, x, y)`, `size(control)` | Changes an art, or the part of it with that name |
| `range(slider, least, most, value, step)`, `value(control)` | `value` also gives a check box's state and an edit box's text |
| `player()`, `age()` | The player whose game this machine shows, and which of the 5 sets of panels it has. Nil without a game |
| `send(command, ...)` | Sends the mod's command (above) as this machine's player: the way for a screen to change a game |

- A form opens as it was made: what the handlers changed is gone when it closes.
- Escape closes the form in front. All of them close with the game or the menu they lie over.
- **In the menus no game runs.** Forms, texts, pictures, art, sliders, `ee.store` and the tables work as in a game.
  `player()` and `age()` give nil, which tells a script where it is; `tick` and `command` do not come, and `pause` holds
  nothing. `send`, `ee.player(n)`'s values, `ee.game.kind` and `ee.properties` are errors.
- A form that a script opens on the loading screen or in a LAN or Internet lobby shows once that is gone.
- The forms are this machine's: a cosmetic mod may have them, and they are in no save and no checksum.

Different from OpenEE64:

- There, a mod can add to the game's own forms, change and follow their controls, and open them. Here only their `open`,
  `close`, `tick` and `command` are heard. A control on such a form is an error that names it; a handler of one of the
  game's own controls is left out, with a line in `mods.log`.
- There, `frame_shown` cannot use `ee.ui`.
- Lists, combo boxes, movies and maps are no kinds of control on a mod's form.

`ee_mods::ui` makes the forms and keeps what is open, `ee_game::iced_ui::mod_form` draws it, and
`iced_ui::bridge::mod_form` joins the two on the interface's thread.

### The game's panels

A mod can put its own alerts and buttons on the panels of a running game, and hide resources:

```lua
ee.ui.alert("Raid", { art = "my_raid", rect = { 0, 0, 64, 64 }, tip = "my.raid" })       -- the scripts' first run
ee.ui.top_button("Trade", { art = "my_buttons", rect = { 0, 0, 62, 34 }, tip = "my.trade" })

ee.on("unit_killed", function() ee.ui.raise("Raid") end)
ee.ui.on("Raid", "click", function() ee.ui.raise("Raid", false) end)
ee.ui.on("Trade", "click", function() ee.ui.open("Market") end)
ee.on("game_started", function() ee.ui.show_item("resources", "iron", false) end)
```

- An **alert** stands above the mini map, to the left of the game's own. It is hidden until `raise(alert, on)` shows it
  blinking; `raise(alert, false)` takes it away.
- A **top button** stands in the top bar, to the right of the civilization builder's, and always shows.
- Both take `art` (a texture), `rect` (its place there, in pixels), `pressed_art` and `pressed_rect` (without them the
  same picture) and `tip` (the key of a string). A top button without `art` looks like the civilization builder's.
- Their events are `click`, `press`, `right_click`, `double_click`, `over` and `out`. `show` and `blink` work on them
  too; the other functions are for the controls of forms.
- `show_item(list, item, on)` hides an item of a list or shows it again. The one list is `resources`, with `food`,
  `wood`, `stone`, `gold`, `iron` and `population`. The others close up toward the middle of the bar. The player still
  has the resource: only the bar changes.
- Every new or loaded game begins with no alert raised, every top button shown and every item there. So hide an item in
  `game_started` and `game_loaded`, not once.
- Four buttons of a line have the game's distance. More stand closer, and are smaller where they would touch.
  (OpenEE64 lets them overlap.)

`ee_mods::ui::hud` keeps what the mods changed, and `ee_game::iced_ui::hud_mods` puts it into the HUD.

## Computer players

A simulation mod adds computer players with a `Data/ai` of its own, laid out as the game's (`data/ai`): `ais.json` lists
them, and their Lua scripts lie in a folder of the mod's own name, so that they cannot meet another mod's.

```
Mods/My AI/Data/ai/ais.json          { "ais": [ { "id": "my_ai", "name": "My AI", "script": "my_ai.main",
                                                  "random": true, "lobby_difficulties": ["easy", "hard"] } ] }
Mods/My AI/Data/ai/my_ai/main.lua
```

- The scripts are not a mod's scripts: they run where the game's own computer players do, with the same functions, in
  the same closed state and under the same limits ([AI_LUA_PLAN.md](Ai/AI_LUA_PLAN.md)). They may `require` the game's
  modules (`lib.units`), and an entry may name a script of the game's.
- They reach no file, no network, no clock and no native module: `io`, `os`, `package` and `debug` are not there,
  `require` finds only the scripts that were read at the start, and `ai.llm` answers a mod's scripts that there is no
  model.
- A script that does not end or takes too much memory is stopped at the same step on every machine: work and memory are
  counted, not timed, inside a long `string.find` too. The step it was in gives no orders, and the game goes on.
- They come after the game's own in every list. `lobby_difficulties` puts one into the lobby's menu; `random` lets
  Random pick it.
- A mod replaces none: a script that the game or a mod before it has stops the mod, and an entry with an id that is taken
  is left out, with a line in the game's log. The lobby's Classic stays the game's.
- The files are read once, at the start, and are part of the sum that every player of a game must share. A saved game
  holds the ids of its computer players and does not load without them: the message names the mod that is missing.

## Models, pictures and sounds

A file in the mod's `Data` goes before the game's of the same name; of two mods, the later one's. `ee.mod.use("Folder")`
puts that folder's own `Data` on top.

| Folder | For a mod made for this game | Read for mods that exist |
|---|---|---|
| `Data/Models` | glTF 2.0: `<name>.glb`, or `<name>.gltf` with its `.bin` | `.cem`, version 2.0 |
| `Data/Textures` | `<name>.png`; more frames are `<name>@1.png`, `<name>@2.png`, ... | `.sst`, `.tga` |
| `Data/Sounds` | `.wav`, `.mp3` | |
| `Data/Layers/<layer>` | `.png`, by the name of the texture it lies on ("Texture layers") | |
| `Data/Random Map Scripts` | `.rmv` | |

- **Use glTF and PNG.** OpenEE64 reads only the original forms. A mod for both games can hold both: here the glTF or PNG
  goes first. What the game takes from a glTF (one mesh primitive for each material, morph targets as frames, empty
  nodes as tag points) is in [MODEL_FORMATS.md](MODEL_FORMATS.md) 4; a file from an editor needs no `EE_model` part.
  `python -I tools/eemodel/eemodel.py convert x.cem x.gltf` converts the original forms, both ways.
- A model's picture is the graphic's `texture_name`, in `Data/Textures`. One inside the glTF is not used.
- A picture of a mod is used at its own size: the 4x texture pack does not replace it.
- A model or picture that cannot be read stops the mod. So does any other folder in `Data` but `ai`: it is not
  read from a mod yet.

At its start the game writes what it needs to `Mods/.imported/<folder>`: each model as one `.glb`, read back and compared
with the model it came from, and each picture as PNG. This is done again only when the mod's files change. The folder can
be deleted at any time.

## Texture layers

A layer is a picture laid on the textures of units: one model then has another skin or cloth for each civilization.

```lua
ee.trait("African", { tags = { "mali", "egypt" }, texture_layers = {
    { "skin", color = "#8d5524" },
    { "cloth", mode = "tone", color = { 200, 60, 40 }, units = { "Inf04 - Phalanx" }, to = ee.epochs.middle },
} })
ee.civilization_tag("china"):texture_layer("skin", { color = "#c68642" })
ee.texture_layer("dirt")                                    -- for every player; a cosmetic mod may

ee.on("epoch_advanced", function(player)                     -- from a handler, for one player
    ee.player(player):texture_layer("cloth", { color = "#ffffff" })   -- false: none; nil: as declared again
end)
```

- Its pictures are `Data/Layers/<layer>/<the texture's file name>.png`, with `@1`, `@2`, ... for the texture's other
  frames. A texture or a frame without a picture stays as it is.
- The picture covers the texture as far as its alpha says, or its lightness when it has no alpha. The texture's own
  alpha stays, and with it the player's colour.
- `mode` says what becomes of the covered part, with `color` (`"#rrggbb"`, or red, green and blue):

| `mode` | The covered part | Without `color` |
|---|---|---|
| `recolor` | Its mean becomes the colour, its shading stays. The default with a colour | not allowed |
| `tone` | The colour, as much lighter and darker as the texture was: better on dark or grainy textures | not allowed |
| `multiply` | Times the colour, 255 being 1 | times the layer's own colour |
| `scale` | Times the colour, 128 being 1: it can make lighter | not allowed |
| `paint` | The colour itself | the layer's own colour. The default without a colour |

- `units` limits it to some units; `from` and `to`, or `ages`, to some epochs.
- A unit that `ee.retexture` gives another texture has its layers on that one, by that texture's file name.
- Layers go on one after the other: those a handler chose, the traits' in their order, then every player's. Of two with
  one name a unit has the first that is for it. A handler's choice stands for all of that name, and is saved.
- They are for units and buildings, also remembered ones in the fog and one that is being placed. Nature's units, trees
  and the pictures on the panel have none.
- They work with every texture resolution. A picture of the original's size is enough: on the 4x textures it is
  smoothed. OpenEE64 has no such textures and takes the nearest pixel.
- A layered texture is made in the background when it is first drawn, so a unit can have its plain one for a moment.
  OpenEE64 makes it in between. Those that are not drawn any more go when all together take more than 256 MB.

In the code: `ee_mods::civilizations` reads the declarations, `ee_data::traits` says which layers a unit has,
`ee_render::openformats::layers` lays them, and `ee_game::gamecpp::texture_layers` makes and keeps the textures.
A player's choice is part of the game (`ee_sim::mods::Given`), but only the drawing reads it.

## The API's version

The first line of `Mods/mods.log` has it: `mod API 1.4, after OpenEE64 3bbb546d, 2026-12-18`. The second part is the
state of OpenEE64's `develop` branch whose words we follow: what it had then and we have not is refused by name.

- The first number goes up when something that a mod may name is taken away or means another thing, the second when
  something is added. Both are `ee_mods::API_VERSION`.
- `python -I tools/eedata/eedata.py check` keeps the data's side of it. `tools/eedata/mod_names.txt` has every table
  word, field, row (by its number), string key, rules key, event, role and member of `ee` that a mod may name; the
  check fails when one is removed, renamed or gets another number. So a new row goes to the end of its table, and a new
  technology takes a new number.
- After adding some: `eedata.py modnames` freezes them too. A break on purpose: raise the first number, run
  `eedata.py modnames --accept-breaks`, and say here what goes. `tools/eedata/modnames.py` says how to freeze another
  kind of name.

## How it works

1. `manifest` finds the mods and puts them in order: the player's, with each mod after those it requires.
2. The scripts edit the tables' compiled rows (`table`, `things`), so a number a script sees is the game's number, and
   the rules documents' text (`rules`).
3. `emit` writes each changed table as text again, with an id on every row and every reference as an id. The epochs
   are numbered by their new order, and every table that names one is written too.
4. The result is compiled and compared with the edited rows, byte for byte. A difference fails the load.

5. `media` imports the mod's models, pictures and sounds, and `computers` reads its computer players
   (`ee_game::cp_engine` puts them behind the game's own).

In the game, `ee_game::mods::start` does this once, when the data path is first made. `gamecpp::db_text` serves the
changed texts, and `update_data_paths` puts the imported folders in front of `Data`. With no mod on, nothing is read and nothing changes.

Scripts must leave the same tables on every player's machine. The Lua state has a fixed hash seed, `ee_lua::sort` in
place of `table.sort`, no `math.random`, no files and no clock, and limits on instructions and memory.

Tests: `cargo test -p ee_mods`. One writes every table of `data/db` through `emit` and wants the same bytes back; the
others run small mods over `data/db`. Other people's mods are not kept in this repository.
