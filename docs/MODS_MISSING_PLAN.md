# The mod features still missing: plan

Status (2026-12-23): stages 8 to 14 are done (of 13, what it says below), 15 is a plan. Stages 1 to 7 are done too
([OPENEE64_MODS_RESEARCH.md](OPENEE64_MODS_RESEARCH.md) section 5); what works today is in [MODS.md](MODS.md). Compared
with OpenEE64 `develop` 3bbb546d (2026-12-18).

## 1. What is missing

A mod that uses one of these is refused by name, so nothing here fails silently.

| Missing | What it is for | Public mods that use it |
|---|---|---|
| `refill`, `scroll_camera` and `string` of `ee.ui` | Smaller helps for a mod's screens | none |
| 20 `editor_*` events, `ee.editor_actions`, `ee.ui.editor_*` | Scenario editor tools | none |
| `ee.net`, `ee.machine` | NeoEE's CD key service | NeoEE |
| Native modules, function overrides | Replacing the engine's C++ | none of the script mods |

Two gaps were our own, not OpenEE64's (closed by stage 9):

- **The rules documents** (`combat.yaml`, `gameoptions.yaml`, `aipersonalities.yaml`, `civpowers.yaml`, ...) hold rules
  that OpenEE64 keeps in C++. A mod cannot change them: only entries that name a row it removed are taken out. Empire
  Earth Classic needed a function of its own for the map types (`ee.leave_out_maps`).
- **Computer players' scripts** (`Data/ai`) cannot come from a mod.

## 2. Stages

Each is useful alone, and each is merged when its check passes. Size is relative: S is about the lobby's "other mods"
message, M about stage 3 (media), L about stage 5 (events), XL more than any stage so far.

| Stage | Delivers | Size | Needs | Done when |
|---|---|---|---|---|
| 8 (done) | **Maps**: a mod's random map scripts and `ee.map_size` | M | - | NeoEE's maps are in the list and each one generates; two machines make the same map |
| 9 (done) | **Rules documents** and **computer players** from a mod | M | - | `ee.leave_out_maps` is a use of the general way, and Classic's tables and documents stay the same |
| 10 (done) | **API version and drift check** | S | - | `eedata.py check` fails when a field, string key or original row number changes |
| 11 (done) | **Presentation**: a third script state, the 9 events, camera, retexture, sound counts, `ee.store` | L | - | A cosmetic mod with every event leaves the simulation's checksum trace unchanged |
| 12 (done) | **Texture layers** | M | - | One model shows two colours for two civilizations, at the original and the 4x size |
| 13 (done) | **Commands and screens**: `ee.command`, then a first part of `ee.ui` | XL | 11 | A mod's screen spends a player's resources in a LAN game without a desync |
| 14 (done) | **Set-up and civilization builder**: 2 events, `ee.civ_builder`, `roles` | M | 9 | A mod's upgrade can be bought, saved in a civilization and used by a computer player |
| 15 | **Scenario editor**: 20 events and its controls | XL | 13 | - |

### Stage 8: maps

Done ([MODS.md](MODS.md) "Random maps and map sizes").

- `ee_mods::media` takes `Data/Random Map Scripts` like the other folders, and `ee_game::gamecpp::rmap_host` looks for a
  script, and for each file it includes, in the mods' folders first. The scripts' hash is in the mods' sum.
- `ee.map_size` is an entry of `gameoptions.yaml`'s `map_sizes` (`ee_mods::map_size`).
- Checked: NeoEE's 28 maps are in the list, and each one generates at 58 and at 300 tiles. The same seed gives the same
  checksum trace. A game on 500 tiles plays at 8 times real time or more on a busy machine, with a right minimap. A game
  saved on 300 tiles goes on with the same trace, with the mod or without it. The two runs were on one machine: a game
  between two is not tried.
- Open: maps that are not square. OpenEE64 has them; the game's map has one side length throughout.

### Stage 9: rules documents and computer players

- A script reads and writes a document's keys (`ee.rules.combat.damage.minimum = 2`); `rules_schema.json` checks the
  type and range, as it does for the files. This is our extension: OpenEE64 has no such names, so a mod for both games
  tests `if ee.rules then`.
- A mod's `Data/ai` adds personalities to `ais.json`'s list and cannot replace the game's own. Their hash goes into the
  join check, as they run in the simulation.
- Done as said, but for the check: a write goes through the game's own reader of the document, which knows more than
  the schema (docs/MODS.md "Rules", "Computer players").

### Stage 10: API version and drift check

Done: `ee_mods::API_VERSION`, and `tools/eedata/mod_names.txt` with part (d) of `eedata.py check` (docs/MODS.md "The
API's version"). The members of `ee` are on the list; those of its handles are not: the tests of `ee_mods` use them by
name.

### Stage 11: presentation (done)

The scripts have two states today: the simulation's and the one the interface asks. Drawing needs a third. A value that
a presentation handler keeps in a table can then never reach the simulation; OpenEE64's header names this as an open
hole of its own.

Order of use: `command_buttons` and `can_gather` first, then `unit_opacity`, the unit bar's three, then the camera's
two and `frame_shown`. Events asked each frame are asked once for each unit and frame, and cost nothing without a
handler.

### Stage 12: texture layers

**Built** ([MODS.md](MODS.md) "Texture layers"). `ee.retexture`, which OpenEE64 draws in the same place, is in stage 11.

### Stage 13: commands and screens

`ee.command` is a new message in `netmsg`: a player number that the receiver sets, a name and up to five values, run at
the same tick on every machine. It is of size M alone, and useful with `command_buttons`. **Built**
([MODS.md](MODS.md) "Commands").

The core of `ee.ui` follows the first of the three ways below. **Built** ([MODS.md](MODS.md) "Screens"), with the
alerts, top buttons and resources of the game's panels ("The game's panels"), but for the functions of the scenario
editor. Mods also hear the game's own forms open and close, and open theirs over the menus.

`ee.ui` describes screens as rows of the original toolkit's tables (`form`, `control`, a free place on a form). That
toolkit is gone here; the screens are iced. Three ways:

1. **A mod's forms only (recommended).** An iced screen draws the `form` and `control` rows that a mod makes: labels,
   buttons, pictures, lists, groups, plus alerts and top buttons. Changing the game's own screens stays refused.
2. **All of `ee.ui`.** Every screen of the game would need the original's control names again. Not worth it.
3. **Our own API.** Better suited to iced, but it splits the mods between the two games.

### Stage 14: set-up and civilization builder

Done ([MODS.md](MODS.md) "The civilization builder", "A unit's roles").

- A mod's upgrade is an attribute of `civbuilder.yaml` that raises nothing, at a level of its own, and the trait that a
  player with it has. A civilization's file and a saved game name it, so both are refused by name without the mod.
- `ee_data::unit_roles` says which units have a role where no mod says otherwise. The rules that ask for a role in
  OpenEE64 ask for it here, in place of unit types and categories.

### Stage 15: scenario editor

No public mod uses it, and it is as large as the screens. Leave it until someone asks.

## 3. Not planned

- **Native modules and overrides.** They replace C++ functions that this game does not have.
- **`ee.net`, `ee.machine`.** Free network access and hardware serials for a script that came with a download are a
  risk to players, and only NeoEE's lobby, which this game cannot join, needs them.
- **`lobby_key_needed`.** Our lobby has no CD keys. It is accepted as an event that never comes, with `ee.store`, so
  that NeoEE needs `--skip-unsupported` only for its map scripts (stage 8): it uses `ee.net` and `ee.machine` only in
  that event's handler.

## 4. Order

8, 9, 10, 11, then `ee.command` and the mod's own screens (13), 12, 14. Stage 15 on request.

- 8 first: it is the only gap a public mod's content meets, and it is small.
- 9 and 10 next: they make more mods possible with rules we already have as data, and keep the format from drifting.
- 12 moves up if a mod that recolours by civilization is to be released soon.

**Before any of it goes to `main`:** the Windows builds, `tools/gates.sh`, the macOS build, and one checksum trace
compared between the platforms. They have not run for stages 1 to 7 either.

## 5. Risks

- **Moving target.** OpenEE64's API nearly doubled its events in two weeks. Stage 10 pins the version we follow.
- **Lockstep.** Stages 8, 9 and 13 add simulation inputs. Each goes into the join check's sum and gets a two-machine
  test (`lan_game.py --mods`).
- **Mods we cannot test.** Most of this has no public mod that uses it. Each stage needs a small mod of our own in the
  tests.
