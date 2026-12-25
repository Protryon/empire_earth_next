# Simulation record layouts

This audit covers production code under `crates/ee_sim/src` except `ai`, `units` and `scenario`. At `496b62e7d6` this scope held 131 C layout attributes. It now holds **22**, a reduction of 109. The text census also counted two comments in `records.rs` and `world/heads.rs` that mentioned the attribute. Both comments are gone. The test fixture in `world/view_tests.rs` is outside the count.

## What changed

| Family | Removed | Contract preserved |
| --- | ---: | --- |
| Combat | 49 | 46 records use the little-endian field lists in `combat/capture.rs`. `DropRecord` explicitly writes three coordinates and an ID. The two stored snapshots are read by field. |
| IDs | 36 | Discriminants and casts stay intact in `game_ids` (14), `unit_ids` (11), `rmap_ids` (4), `tech_consts` (4), `tech_tree_ids` (2) and `message_ids` (1). The rule tools read names and numbers. |
| Regions, towns and herds | 12 | Nine boxed area and sector types, two CP objects and the continent manager use typed field access. `astar/cm_io.rs` already serializes records field by field. |
| World heads | 11 | Ten unused types retired. Live calamities still own their fields, links and tail. The database row for a calamity retains its layout. |
| Computer player | 1 | CPEV hashes the serializer's exact output through `mAttackStarted`. The 220 words and 18 flags total 898 bytes. The owned lists are excluded. |

Combat replay now splits payloads and checks lengths with `Plain::WIRE_SIZE`. A scalar is four bytes. Arrays multiply their element width by the element count. The record macro sums widths from the same field list it reads and writes. Existing fixture size checks now verify encoded lengths, including the projectile launch test in `units/movement/pm_flight.rs`. A padded test record checks different declaration and encoding orders, short input, exact bytes and excess padding. CBTC writes the two records into one buffer. The generic capture helpers still use memory size as an allocation hint only.

The area stores continue to use boxed allocation addresses as opaque table keys. Consumers resolve the keys through the stores. They do not locate members by adding offsets. The only references to `astar::objects::LAYOUT` were assertions in the sector deletion test. That test still checks child removal. The unused public constant and `EeAStarCmLayout` were removed together.

The retired public world types were `NESynchronousCommunicationsHead`, `ClientHead`, `ServerHead`, `TechNodeHead`, `TechTreeHead`, `GameOptionsHead`, `GameOptionsPlayerHead`, `GameStateHead`, `EnvironmentManagerHead` and `TerrainTableHead`. No workspace consumer used them outside their definitions and a test of the two tech wrappers. External Rust users would need to switch to the corresponding records. External implementations of `Plain` must provide the encoded length.

## Remaining attributes

| Files | Count | Reason to retain |
| --- | ---: | --- |
| `app/unit_sets.rs`, `tech/{area_effect,calamity_class,nodes,civ}.rs` | 8 | Seven database rows are named by `tools/eedata/overlay.py`. The parser in `specgen.py` expects a C layout declaration and size assertion. `EeTechCivLevel` is nested in the 600-byte category row. |
| `world/{heads,unit_class,unit_class_upgrade,unit_class_fields,stats_fields}.rs` | 7 | Two live class types match two prefix types at compile time. The counter prefix and two link tables participate in those layouts. Tests check effect, model and upgrade slots. |
| `records.rs` | 6 | The two world records have local offset checks. Game state, weather and session tails have cross-crate checks in `ee_game/src/gamecpp/{state,weather,session_objs}.rs`, including aliased server and client types. |
| `geom/viewport.rs` | 1 | The viewport checks its 0x288-byte size and individual matrix, plane and clipping offsets. |

The next review should trace consumers of the session and weather offsets in the game crate. Replace obsolete offset assertions with behavior tests in the same change as the associated records. Keep database generator changes together with regenerated row checks.

## Reproduce the count

From `crates/ee_sim/src`, count declarations with the following command.

```sh
rg '^\s*#\[repr\(C\)\]' -g '*.rs' -g '!units/**' -g '!ai/**' -g '!scenario/**' \
  -g '!*_tests.rs' -g '!tests.rs' -g '!**/tests/**' | wc -l
```
