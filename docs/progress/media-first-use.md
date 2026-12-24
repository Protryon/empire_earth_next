# What a match shows is loaded when it is first drawn

The simulation used to say what the renderer loads: each player counted the media of its units, buttons, effects and
sounds, and a tick could wait for a load. The simulation's models come from the catalog now
([sim-models-no-locks.md](sim-models-no-locks.md)), so the renderer decides alone.

## How it works

- **A graphic** (`ee_render::gfx::gobj_media::GraphicMedia`) is loaded once, by the first who asks, and stays until its
  table is replaced and nothing holds its row.
  - A drawing asks and never waits: a unit, an object or an effect that is not loaded appears whole in the first frame
    after its load. The thread "graphic media" loads it, and holds neither the World nor a lock that a tick takes. An
    effect asks for all its graphics when it is made.
  - The preloader loads directly, one row after the other.
- **What the preloader loads.** `ee_sim::units::graphics_needed` lists it, reading the World and changing nothing: on
  the loading screen what is on the map, what each player can build now and the shared effects; later what a technology
  brings, while it is researched.
  - Technologies that nobody can get are left out: the obsolete ones, and those that the scenario editor hides
    (`mScenEditorObsoleted`). 70 of the 147 under the Prehistoric Age are hidden: the campaigns' heroes, the later ages'
    houses, castles. A unit of theirs that a scenario or the editor's Test game has on the map is listed by its class.
- **A graphic the list should have named** is loaded at its first drawing, and the game log has a line for it:
  `graphic media: NAME loaded at its first drawing in N ms`.
- **Sounds**: a thread loads every sample after the sound table, about 24 MB. A sample stays as wide as in its file
  (`Wave` in `ee_audio::mixer`): 8 bits, 16 bits, or floats where neither gives the same values back.
- **The menus' music** is decoded on the thread that loads the samples. A screen says which track it wants and goes on.
  The track starts when it is ready, unless the screen has wanted another one, or none, by then. Decoding a track takes
  110 to 145 ms of one core, which the screens used to wait for.
- **A texture's decoded levels** go once the device has them (`renderer::textures::Pixels`). Another quality is another
  entry of the library, so nobody needs them again.
- **EE-SIM** loads a graphic when it is drawn, in the capture that draws it: a picture must not depend on a thread.

## A tick waits for no table of the renderer

The graphics thread keeps the texture tables locked while it draws, and a tick holds the World. A tick that needed a
texture for an area effect once stopped a whole game for 109 s with a software driver.

- The physics thread marks its tick (`ee_render::media::Ticking`), except in EE-SIM, where nothing else draws.
- The texture tables, the model table, a graphic's media and the graphics system look at the mark before they lock. In a
  debug build, so in every test, a tick that takes one panics. In the game the log has, once for each table,
  `a simulation tick waits for ...` and where it was.
- The first game with the mark, one with a calamity of each kind, found three locks, all in effects that built a model
  in a tick: the earthquake's crack, rain and snow, the volcano and the farm's field. The simulation now only shapes the
  triangles, where it needs them (a farm is hit by them, a volcano's size comes from them), and the queue pass, which
  holds the graphics system, makes and fills the model when the effect is first in view and its textures are loaded.
  The queue and draw passes are the only operations of an effect with a renderer: in any other one the draw list has
  none (`EeGfxEffect3DOp::has_renderer`), and a debug build stops when one builds or draws.
- An effect that ends in a tick only queues the release of its model (`renderer::built_models::BuiltCounts`).
- The mark covers the tick's own thread, not another thread that holds the World and waits for a table.

## A unit's model is simulation state

The request that loaded a unit's media also gave the unit its model (`unit_calls::game::install_model`), and a unit
without one is not drawn and nothing hits it. The first version of this work dropped it in four places with the
requests: the units of a new match, a loaded game or an editor's file, and a foundation at its first work. The capitols
of the Prehistoric pictures were missing, but no test failed. Each place has its call again, and two tests check them.

## Measured

Resident memory of the test profile's build, seed 2, median and range of two runs of each build on 2026-12-23. "Before"
is `324d758fe9`, "after" `7f8bcd0700`; the next two rows add one commit each. The peaks are the same as the end.

| Build | Main menu | After about 14 minutes with 3 computer players |
|---|---:|---:|
| Before | 270 MB (268-272) | 455 MB (442-469) |
| After | 363 MB (360-365) | 566 MB (561-572) |
| + samples as wide as their files | 312 MB (307-316) | 511 MB (495-526) |
| + decoded texture levels dropped | 298 MB (292-305) | 492 MB (486-498) |

In batch 21, a later build with other lanes' work in it, two starts reached the main menu with 302 and 308 MB, and one
game ended with 500 MB, which was its peak too (403 MB of it anonymous). Batch 22 had 300 and 305 MB in the main menu;
its game was not measured. These are single runs, so differences of a few MB between them mean nothing.

Counters in one game of each build say where the rest goes. All of this is what was decoded during the run:

| | Before | After |
|---|---:|---:|
| Sounds in the main menu, of it 27.5 MB the menu's music | 27.5 MB | 51.7 MB |
| Textures | 177, 14.3 MB | 329, 28.8 MB |
| Models | 68, 2.9 MB | 156, 12.6 MB |

- Both builds drew the same textures (5.5 MB) and meshes (1.2 MB). The others belonged to the hidden technologies, which
  were still in the list then, and to effects and calamities.
- No sound, texture or model is loaded twice.

- The core pictures of `render_compare.py` are the same in every scene of the editor, the map and the Prehistoric age.
  In the six home scenes of the Middle, Industrial and Nano ages 0.06% to 1.06% of the pixels differ: the citizens are
  at another animation frame, the same in each run. The likely cause is the model event below
  (`5838d1f23a`); this is not proven.
- A game with each of the eight calamities had no tick that waited for a renderer table, and no graphic of a unit or an
  effect was loaded at its first drawing. In the editor's scenes four trees were, in 5 to 20 ms: the editor places
  objects that no list can name before.
- Two fields placed in the editor, seen in its Test game (`0fa7f94cd1`): ground and crops have their textures, and the
  crops sway. About 40,000 pixels differ from one to the next of five pictures some seconds apart; in the two compared
  by eye the rows' upper edges had moved by a pixel or two.
- Rain and snow were not seen in a live game: only their unit tests ran. The first drawing of either reads the
  texture of the drop or the flake from disk.

## What is gone

The use counts of units, buttons, effects and animals, the media requests of a tick and their queues, and the wait for
a load. Nothing the simulation does depends on what is loaded.

Changes to the results, each a commit of its own:

- A scenario's start drew a player for each created unit with a random owner only to load its media. The effect drew
  again. Such a match gets other random numbers.
- An event that swaps a class's model restarts the animation of its units, also of a class that had no media loaded.

Changes for the player and the developer:

- Ctrl+D's media dump lists the graphics that are loaded, without use counts, and nothing for each player or button.
- The scenario editor no longer loads the media of an epoch or a terrain when it is chosen, so it has no line for it.

## Considered, not done: the menu's music in pieces

`sounds\eeintro.mp3` plays in the menus. Its file has 2.9 MB; decoded whole, its 3.43 million frames of floats take
27.5 MB. A match asks for no music of this kind, so it does not pay for it.

- In pieces: the file's bytes, half a second of decoded frames and one thread for each playing channel that decodes
  ahead and starts again at the first packet for the loop. About 3 MB, in the menus only.
- Against it: another thread and another lock, and the music would fall silent when the thread is late.
- As 16-bit values: 13.7 MB and no thread, but the output would not be the same to the bit.

## Open question

Does another texture quality, chosen in the settings of a running game, load other texture levels? A load reads the
settings once: `mMIPLevelsToDrop` for a unit or an effect (`crates/ee_game/src/preload_media.rs:285`) and
`mTerrainMIPLevelsToDrop` for the ground (`crates/ee_game/src/gamecpp/db_media.rs:536`). A graphic that is loaded stays
for the match, so it should keep its old levels. In a live run the ground and the crops looked the same at the lowest
and the highest quality. This was only looked at, not changed.
