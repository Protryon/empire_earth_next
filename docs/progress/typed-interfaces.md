# Typed interfaces in game and simulation

The first four cleanup tracks landed together in `46bba4831e`, based on `496b62e7d6`. They cover 108 game files and 81 simulation files. The [native boundary report](game-native-boundary.md) covers the preceding work.

## Identities and lifetimes

- The world form registry issues monotonically increasing odd keys from 3. This keeps keys separate from the civilization menu sentinel and aligned player addresses. Removing a form retires its key. A delayed event cannot resolve to a newly allocated form at a reused address. Navigation and queued signals use `Option<FormKey>`. The message and atomic storage boundaries still encode zero for absence.
- A ground pick returns a position, hit flag and optional borrowed tile. A miss can have a closest tile. Picks resolve their original tile even while a second map is staged. Map lookup and some downstream UI messages still carry numeric keys.
- AI switching, scheduled starts, script bindings and save paths use `CpHandle`. A staged computer player can resolve before publication. Published controller links must match the seat. Missing controllers now fail computer-player save or load. Lua closures keep one integer upvalue in place of light userdata. The Lua implementation and accepted unsafe boundary are unchanged. The handle still represents a player with a 64-bit value.
- Scenario callbacks carry typed effect and object IDs. Airport operations check the unit generation before passing the airport to the existing air traffic controller. Dialog tests cover both 0.199 and 0.200.

## Game operations

The condition and effect pages replaced 22 numbered host operations with direct draft edits, typed scenario access and resource calls. Six lifecycle codes became `DetailEvent` variants. Other trigger pages still use shared numeric dispatch.

Campaign model and editor code replaced 34 operation codes and 17 field, list, directory and control selectors with methods and domain types. The UI retains scenario lists as vectors. Shared dialog callbacks and recorded event streams keep their original numeric encodings.

## Simulation queries

Pathfinding, transport, placement, AI, landing and area repair use `PathRegion`. Rust callers must choose water body, land mass, space or surface. The four capture codes remain 1 through 4 in that order. Tests check region selection and exact CNTQ bytes.

## Runtime records and file formats

The game registry owns a single shared `SaveChunk` enum per key. Its variant determines dispatch and the tag used on disk. This removes the separate type-erased allocation, downcasts and leading tag fields. Managers still need an explicit ownership transfer into the world. Staged records drop with their last reader. Tests check the eleven wire tags, retirement, failed loads and the exact 32-byte world field stream, including the Carbon flag introduced in 0.239.

The map transfer now owns its terrain selections directly. Physics, music, ambient audio, player snapshots, HUD plans and input records use native Rust layouts. The game still has fixture and offset dependencies in global records, settings, UI records, events and the game view. Seven unused opaque RTS types and the separate map save context were removed. See the [simulation layout audit](sim-layouts.md) for the combat codecs, removed public symbols and retained database contracts.

The follow-up in `53c37f166e` removed the obsolete public music kind constant and unused song tag. All five top-level effect pages now explicitly handle every detail event.

## Census

Run `python3 -I tools/port/unsafe_census.py --ratchet 496b62e7d6` from the repository root. The census uses text matches. It can count inline tests and comments, and one function can appear in multiple rows. These counts measure patterns, not independent defects or a percentage of work complete.

| Pattern | Game before | Game after | Sim before | Sim after |
| --- | ---: | ---: | ---: | ---: |
| Three or more plain integer parameters | 318 | 312 | 567 | 563 |
| Integer dispatch | 573 | 528 | 191 | 175 |
| Functions with raw pointer parameters | 33 | 16 | 15 | 6 |
| C-style function names | 159 | 159 | 128 | 127 |
| Explicit pointer casts | 31 | 22 | 10 | 9 |
| C type mentions | 251 | 190 | 300 | 275 |
| **Six patterns combined** | **1,365** | **1,227** | **1,211** | **1,155** |
| C layout matches | 48 | 14 | 154 | 42 |
| Unsafe blocks | 0 | 0 | 0 | 0 |

The six patterns across all 19 crates fell from 2,952 to 2,758. C layout matches fell from 331 to 185. The workspace still has 61 unsafe blocks, all in base, platform and Lua. The game and simulation lint policies are unchanged.

## What remains

- Of the 16 game signatures, five are UI lifecycle or owner lookups. Four are in gamecpp, two in preloading and two in editor calls. The menu, tech tree and RTS have one each. The next step is to pass owner references through UI creation and destruction and check stale callbacks against the owning registry.
- Simulation has five production signature matches and one inline test helper. The production matches are player references, unit registration and removal, the first physics phase and a unit-class pointer conversion macro. Unit registration needs a stable identity that survives relocation and rejects stale removal.
- Neither the signature count nor the cast count measures every numeric handle. The saved-game list still passes integer keys to the typed registry. Air traffic and several UI, map and scenario interfaces still encode identities at their boundaries.

The [standard types follow-up](standard-types.md) covers the subsequent migration and its compatibility checks.

## Validation

The initial release editor comparison caught 44 lines with incorrect condition labels starting at editor step 634. A shared helper looked up the effect name for both pages. Commit `bd0e0a148b` uses the condition field for condition refresh and restricts effect naming helpers to effect contexts. A new test verifies generated and custom labels in both the draft and scenario record. The original script and expected output are unchanged.

Final checks on `bd0e0a148b` on December 19, 2026

- Eight crates passed 9,832 tests with seven ignored. This includes the campaign model and editor replays, the new label test, region and scenario checks and the registry and field codec tests. The native random sequence test could not launch its child during an earlier overlapping rebuild. The same test passed in the final full suite.
- Workspace checks covered tests and examples. Formatting, diff checks, simulation globals, extern C classification, generated specs, the census self-test and the per-crate ratchet all passed. The production global World count remains zero.
- The Windows GNU target passed `cargo check -p ee_game --target x86_64-pc-windows-gnu --features test_profile`. The resource compiler was unavailable, so this did not verify the embedded icon, cursors or runtime on Windows.
- The release LAN fixture passed direct join, two-way staging chat, launch and play. The live tour passed input and view checks with all 54 distinct trace lines matching.
- The release editor produced all 9,358 expected lines byte for byte. The trace numbers threads by first access. Under parallel load a view read can precede the version lookup and split a repeat count. That run matched a pre-change trace with the same startup order (25,317 lines). A repeat with CPU affinity limited to one core matched the original 25,315 ordered trace lines. Both produced identical editor output.
- The release seed-2 simulation ran for 2,700 game seconds and matched all 3,086 baseline checksum samples byte for byte. Loading the save taken at 600,000 ms matched all 2,400 remaining samples starting at offset 686.

## Editor map updates (batch 47)

A `PaintRect` includes both end tiles. Painting starts on the highest row, proceeds left to
right and then descends. A `CliffBounds` scan visits a column at a time and stops before the
top and right edges. The editor expands the paint area by the existing margin when it requests
a cliff scan. Cliff scans keep the original unsigned comparison. A negative
start with a positive end gives an empty range on that axis.

The editor, random map adapter and simulation share these types. Terrain changes take a
`TilePoint` and vertex color changes take a `ColorSetId`. The capture still writes the same
coordinate fields in the same order. All 15 simulation map tests and 41 game map and editor
tests passed on Linux.

## Tiles, footprints and line tests (batches 56–59)

A unit view reads both tile coordinates together. A tile can have negative coordinates
before clipping. A compass step retains the original wrapping arithmetic and direction order.

A `TileSquare` carries its origin and side length. A `TileFootprint` distinguishes squares from
rectangles, including a rectangle whose sides happen to be equal. This distinction selects the
record type and fields in a capture. Rings keep their original order at equal distances.

Line tests pass the candidate tile first and the container second. The next candidate sees
any terrain changes made by a failed line test. The tests check both the direction of the
query and when it reads the terrain. All 813 tests in the focused run passed on Linux.

## Random map grids (batches 66 and 67)

A generator `Cell` keeps both unsigned coordinates. The game converts them to one signed
tile at the drawing and unit-placement boundary. The grid-size calculation reads the map's
two dimensions in the same record. Out-of-range values retain their original bits.

There are three ways to visit a square. Resource placement clips each end to the map,
visiting x first and y inside each column. This order matters when a herd picks a random
index. A test for space at the map edge includes the extra far corner on each axis.
A claim starts at its corner and writes a square of the given side length.

The 134 map tests include all twelve synthetic digests from the original generator.
They also cover wrapping at the edge, an empty grid, painting in two passes, and a paint
callback that changes the height before the next tile is read.

## Facing a building (batch 68)

Moving and stationary units now use the same footprint to pick a point to face.
They take the centre of the middle tile. An even side chooses the tile on the
positive side of the midpoint. Tests cover odd and even sizes across zero and
check the resulting pose. All 442 tests in the focused run passed on Linux.

## Graph node locations (batch 69)

A graph node keeps its location as a `TilePoint` during flood fill, graph
search and save restoration. Each saved location still ends in two signed
coordinates, x followed by y. A test checks those words with unequal values
on opposite sides of zero. The fuzz seed generator uses the same constructor
as the game. The focused runs passed 561 simulation and 36 fuzz tests.

## Combat lines and search bounds (batches 71–73)

A line walk passes its start and end as tile pairs. The capture still writes
each signed coordinate in x, y order. One test checks every tile of a line
from (−1, 7) to (2, 7).

Placement, combat and effects now share the inclusive `TileRect` in
[the tile utilities](../../crates/ee_sim/src/units/searches/uu_tiles.rs).
A rectangle can be reversed, empty or partly outside the map. Its edges
stay in the order the caller supplied. Each search decides how to round.

For example, a radius of one around (0.5, −2.25) gives the following bounds.

| Search | Left | Top | Right | Bottom |
| --- | ---: | ---: | ---: | ---: |
| Area effect, all edges rounded down | −1 | −4 | 1 | −2 |
| Nearby units, high edges rounded up | −1 | −4 | 2 | −1 |
| Units in radius, centre near a tile edge | −1 | −4 | 0 | −3 |

The focused Linux runs passed 449, 809 and 820 tests. They overlap.

## Strategy scans and Lua routes (batches 81 through 89)

### Distance and storage

The strategy subtracts signed tile coordinates at 32 bits, then squares and adds at
64 bits. The unit orders, attacks and reflexes also square and add at 32 bits. The two
rules disagree on some distant tiles. The comparisons covered 248,832 strategy reach
queries and 50,625 pairs for the unit rule.

A scan closes by averaging the armies of players with soldiers, then forgetting missing
enemies. A comparison of 1,024 scans included 104,659 sightings. The roster can count
a building under construction. A worker delivering wood needs a finished site on the
map. Granaries accept only food, and sites equally far from town keep their order in
the player's list. The comparison matched 1,179,648 reach results and 4,096 wood
search orders. The three storage tests live in `next_drops`, beside `next_game`.
The latter is excluded from unit tests.

### Reports and routes

A hit records the visible attacker and an optional tile. Repeated hits that share a
report still charge each loss to its own cell and minute. The save retains the same
four signed words per trade. The report and trade comparison matched 393,216 cases,
including 77,806 dropped reports.

The danger grid and its route search are in `units_state/danger.rs`. The file split
preserved 108 function bodies, including 41 tests. The later changes pass both corners
of a region and both endpoints of a route as signed tiles. The grid divides by the
cell size before clipping. The checks matched 57,344 updates, 344,064 queries and
169,984 routes. These included every arrangement of blocked cells in a three-by-three
grid. They checked the route and cost, the order of visits and the work charged to
the Lua script.

`ai.drop_site` returns the whole number of tiles to the site. It now handles the
largest signed squared distance without counting past the last representable square.
The test calls the installed binding with a real granary and checks both the site
and the distance.

## Threat maps and command traces (batches 100 through 102)

The AI can now read enemy memories and friendly units while writing the influence
grid. It no longer builds a second list of memories for every scan. The comparison
covered 28,672 complete maps with 458,346 enemy memories and 229,320 friendly units.
All cells agreed, including the visibility fade and saturation at the range limits.

A command trace records its selection size and any refusal along with the arguments.
A failed command still contributes the same IDs to the checksum in the same order.
The strategy distance uses integer square root after clamping a negative signed
word to zero. The root is narrowed last. In debug and optimized builds, 1,344,073
inputs gave the same result. The three changes together passed 542 focused tests
with one ignored.

The binding comparison used to undercount by one event per game. It now skips
only the engine header, requires a binding trace from each game and keeps a failed
rerun from leaving an old trace in place. The six comparison tests are part of
the 78 harness tests on Linux.

## Search coordinates and recorded answers (batches 136 through 140)

Hull and path goals now share the signed [TilePoint](../../crates/ee_base/src/sparse/mod.rs)
used by sparse grids. The continent ring takes a tile and visits neighbours
in its original order without building a temporary ring. The same inclusive
[AStarRect](../../crates/ee_sim/src/astar/storage.rs) describes hulls, flood
bounds and sectors. The sub-sector repair walk takes half-open row and
column ranges. It can still consult the preceding row and column.

The [ASRN writer](../../crates/ee_sim/src/astar/world_view_capture.rs)
encodes 33 kinds of world answers. It writes consecutive rows for path
areas, blockers and modifier costs. An absent walker uses zero, while an
absent blocker or gate uses minus one. Quiet queries return the same typed
results and skip recording.

The two seeds in each of the oracle, late, calamity, scenario and units
profiles produced identical ordered captures on batches 125 and 140
with the same scripts. The 1,083 per-tag digests include 119,415
tile searches, 21,947 graph searches, 6,687,580 continent
queries and changes, and 23,358 neighbour lists.

## Placement and map geometry (batches 141 through 147 and 156 through 160)

Shots and ground probes share the [walk across tile corners](../../crates/ee_sim/src/combat/walks.rs).
Ground probes keep the starting height. A shot tests the interior corners
half a step early and uses its last height for the final corner. A skipped
wall check differs from checking a tile and finding no wall.

The [placement code](../../crates/ee_sim/src/units/searches/uu_ffi/placement.rs)
carries the footprint, facing and search rules from creation or unloading.
It checks blockers twice when needed. A rejection cannot ask units to
step aside. The preview uses the same map and class queries. Tests cover
a restored diamond, both wall directions and the placement record.

[Map creation](../../crates/ee_sim/src/world/map.rs) and loading agree on
the dimensions and player count. [Tile rows](../../crates/ee_sim/src/terrain/mesh.rs)
have inclusive ends in the same order for terrain and save readers.
The mesh has an extra column of points. A map script resets both random
streams from its seed and counts Gaia among the slots. Checking river
spacing in one pass keeps the number of random draws unchanged.

## Editor geography and desktop bounds (batches 161 through 168 and 175 through 177)

The [area drag](../../crates/ee_game/src/editor/editor_actions.rs) keeps both
corners. Crossing an axis changes the rectangle without moving the anchor.
Painting the same tile twice during a drag has no effect. Shoreline and
underwater edits still visit the same columns in order. The farm preview
and the field use opposite vertical directions and agree on edge contact.

[Diplomacy controls](../../crates/ee_game/src/editor/editor_players/diplomacy.rs)
share a grid for drawing, help and clicks. Tests check gaps, both edges
and hidden players across 120 buttons. Trigger controls keep both ends of
the slider range. Each camera and flare selector keeps its own buttons.
The toolbar crops active pictures only for selectable tabs.

Technology help can have no unit class. The start screen keeps each
bitmap's width and height together. The minimap capture writes the same
bounds it used to read the pixels.

## Texture filters and terrain geometry (batches 169 through 174)

The [filter](../../crates/ee_render/src/renderer/filter.rs) knows the pixel
format, source rectangle and destination size. [Halving an image](../../crates/ee_render/src/renderer/textures.rs)
reads RGBA directly and writes the smaller buffer. It keeps the filter's
sampling and accumulation order. A local comparison matched all 1,024
pitched copies with fractional bounds across eight formats. All 36,864
mipmap chains matched across 9,012,152 output pixels. For a single
4,096 by 4,096 image halved in its own Linux process, peak resident memory
fell from 161.7 to 81.8 MiB. Two runs in opposite orders
gave the same output.

The [visibility pass](../../crates/ee_render/src/renderer/terrain_visible.rs)
borrows the map's texture sets and clips a tile once for its layers.
The water and land triangles go directly into their destination lists.
The terrain skirt uses the first vertex of each section.

A local CPU comparison compiled the two polygon builders with `rustc -O`.
The baseline came from `8a6db7390e`. Four clipping configurations with both
land and water matched on 1,310,720 layers and all 2,607,388 polygons in
order. In twelve alternating trials of 65,536 tiles, one to four layers
each, the median fell from 7.30 to 2.45 ms. The test times triangle
selection and list construction only. It excludes drawing and the rest of
a game frame.

## Terrain buffers and placement edges (batches 181 through 184)

[Water animation](../../crates/ee_render/src/renderer/terrain_water.rs)
keeps its last tick and current frame if the period is zero or the texture
set has no frames. A normal step keeps the remainder of a period, even
across a clock wrap. The 33 by 33 texture grid still draws in the same
order from a fresh generator. It now fills the destination directly.

The terrain builder reuses material storage and keeps the first index of
each material when keys repeat. [Placement edges](../../crates/ee_render/src/scene/unit_marks.rs)
travel in draw batches. Tile coordinates stay paired through the preview.
