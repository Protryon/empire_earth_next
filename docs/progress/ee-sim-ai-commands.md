# Installed Lua commands

All ten regular commands and both permission-gated commands in the original
checklist now have a standalone path. The Lua bindings no longer use
`BindingWorld::game()` or the `command!` macro to require a published
game header. An installed match still needs a registered computer and
a standalone interpreter. Published games use their live records.

## Command checks

The integration tests in `crates/ee_sim/tests/standalone_ai.rs` execute
Lua during an AI turn. They check both the script result and the resulting
world state.

| Orders | What the fixture checks |
| --- | --- |
| `stop`, `explore`, `delete` | Exploration needs routes. Stop clears the goal. Only paid foundations receive the tested refund. |
| `stance` | A mixed group respects each member's behavior permissions. |
| `garrison`, `load` | The carrier and passenger get separate boarding goals. A missing installed replacement event grants no upgrade. |
| `unload` | The goal varies between edge and interior tiles. Issuing either order leaves cargo aboard. |
| `cast` | Missing calamity classes refuse the order. A targeted cast retains the target once more than a coordinate cast. |
| `replant` | An installed farm upgrade and enough IDs for all possible plots are required. Both ordinary and robotic farms place eight one-hit-point foundations on a clear grid or seven when one plot lacks a required adjacent tile. |
| `pack` | Both replacement directions require linked classes and upgrades. The successor inherits the health fraction. |
| `garrison_fill` | The manifest must grant `fills_garrison`. Over-capacity requests fail. |
| `test_spawn` | The session must explicitly enable this cheat. Its default is off. The destination player, class and terrain must exist. |

## Orders across ticks

The tick fixtures pass Lua commands to the standalone driver and install
unit action scripts. The sight spell spends the caster's power once,
temporarily expands visible terrain, and restores the original radius when
its lifetime ends. Tiles outside that radius remain explored.

A land transport boards a passenger and unloads it on an adjacent tile.
Boarding removes the passenger from the map and consumes one cargo slot.
Unloading restores map occupancy and the slot. The fixture loads a native
route graph because path requests use sub-sectors while the landing
search checks the continent of each candidate tile.

A worker approaches a solid capitol from its perimeter. The garrison
count increases, the worker leaves its tile, and the building's cargo
stays empty. A separate gather check requires a route grid and samples
the height on the resource's outer ring.

## Remaining limits

- Installed packing and test spawning admit single-tile land classes with
  valid player upgrades. Packing also requires the original unit on its
  registered tile and excludes foundations, linked parts and loaded cargo.
  Extend this set only with coverage of the corresponding constructors.
- Replanting counts occupied plots toward its ID budget because earlier
  spawns can change later placement decisions. It excludes plots whose
  footprint or required neighbours extend outside the installed tile grid.
- The tick fixtures start in range. They do not test long-distance
  pathfinding or rerouting around moving obstacles. For other queued goals,
  admission alone does not establish completion.
