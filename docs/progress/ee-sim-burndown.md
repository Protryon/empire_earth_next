# Simulation ownership progress

Linux production library at `9bf9e948f5`. The comparison uses a single version
of [the compiler probe](../../tools/port/sim_owner_calls.py) for the trial
baseline (`d8a2614997`), round 281 (`3566e12707`, code at `2dc216d963`)
and the current round. The last column measures the current round alone.
A zero can mean a retired API. See [the migration record](ee-sim-ownership-pivot.md)
for the replacements.

## What counts as direct access?

A session owns its World. Production code receives that session explicitly.
The direct counter recognizes four methods on `dyn GameWorld` in
[game_hooks.rs](../../crates/ee_sim/src/world/game_hooks.rs).
`inspect` opens a read, `update` opens an edit, `prepare_update` can
decide to skip an edit, and `draw_phase` can pause and resume around a
random draw. Each call site counts once even if a loop executes it often.

For example, in [the order host](../../crates/ee_sim/src/units/goals/host/mod.rs),
`self.owner.inspect(|world| world.command_unit(id, viewer))` opens the
session. Inside that closure, `world.command_unit(id, viewer)` already
has the borrow. A helper that receives `&World` can use that same borrow.

The store locks the session's arena. Two sessions can have separate
arenas. Reopening the same World during an active borrow can trip the
nested access guard. Separate reads and writes can also observe different
state if a callback runs between them. Keep one borrow for a complete
decision where possible. Release it before a callback that can reenter,
then resolve affected IDs again. Keep the guard in place.

## Progress at a glance

| Measure | Round 78 | Round 276 | Trial start | Round 281 | Round 282 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Direct sites | 1,669 | 62 | 114 | 189 | 195 |
| Explicit owner type mentions | 1,714 | 1,107 | 1,115 | 1,100 | 1,097 |

Historical counts come from the [handoff](ee-sim-handoff.md). Removing
115 unit step calls and 42 group update calls exposed many outer edits.
The low point of 62 direct sites still relied on those helpers. This
round removed 17 more sites across the original ten families and added six
direct sites. The project does not yet have a count of how many of the
195 can safely be fused. Start with the 14 in `units/host.rs`, ten in
`units/group_obj.rs` and nine in `units/player_body.rs`. Classify each
as a session entry, a resumption after a callback or a redundant opening.
Use the compiler to find callers of the last group and pass the borrow
from the enclosing decision.

| Production check | Round 282 |
| --- | ---: |
| Mutable globals in ee_sim | 0 |
| Implicit World sites in ee_sim | 0 |
| Immutable statics in ee_sim | 15 |
| Unsafe census total in ee_sim | 31 |
| Unsafe census total in ee_base | 39 |
| Unsafe census total in ee_game | 49 |

The global scan excludes test code. Session fields can still contain
locks and atomics. Shared content loading and callbacks require separate
review. These scans alone cannot establish deterministic replay.

## What remains

| Area | Evidence | Next step |
| --- | --- | --- |
| Mutable globals and implicit World access | Both production scans have stayed at zero since the explicit-owner migration. | Guard new state, including registries, locks and thread locals. |
| Session ownership | The game supplies the World. Unit steps resolve identities inside an edit. | Move repeated reads and writes into the caller’s borrow. Prioritize the largest remaining families below. |
| Commands and AI | Standalone tests replay orders, research, active AI and queued replies. | Move remaining synchronous game decisions into simulation. Preserve script budget and RNG order. |
| Scenario and effects | The shared driver runs scheduled triggers, weather and area passes. | Exercise interacting casts, campaign branching and delayed outputs with retail data. |
| Restoration | Eight portable saves, resumed input tapes and a Learning campaign replay exercise fresh sessions. | Add campaign, seed and later checkpoint coverage. Preserve the original failure cases. |
| Output and rendering | Ordered notices and headless comparisons exist. | Keep presentation separate from gameplay. Defer render snapshots until ownership is stable. |
| Verification | Linux replay, capture, game and cross-target checks are recorded in the [handoff](ee-sim-handoff.md). | Native Windows x64 and the full main merge matrix remain separate checks. |

## Static sites

Each row counts distinct compiler-resolved source locations. Helpers may
call one another. Some are generic over an already borrowed World and an
owner, including `UnitRecords::records`. Never sum the direct and helper
rows as independent acquisitions. A reduced count also says nothing about
runtime frequency. The four direct methods are the only rows summed into
the direct total.

### Direct World calls

| Compiler label | Trial start | Round 281 | Round 282 | Change |
| --- | ---: | ---: | ---: | ---: |
| `inspect` | 17 | 44 | 44 | 0 |
| `update` | 83 | 131 | 134 | +3 |
| `prepare_update` | 4 | 4 | 7 | +3 |
| `draw_phase` | 10 | 10 | 10 | 0 |
| `direct` | 114 | 189 | 195 | +6 |

### Direct calls by source directory

| Directory under ee_sim/src | Trial start | Round 281 | Round 282 | Change |
| --- | ---: | ---: | ---: | ---: |
| `units` | 63 | 118 | 124 | +6 |
| `tech` | 15 | 29 | 29 | 0 |
| `combat` | 12 | 12 | 12 | 0 |
| `cp` | 3 | 8 | 7 | -1 |
| `scenario` | 6 | 6 | 6 | 0 |
| `world` | 6 | 6 | 6 | 0 |
| `astar` | 5 | 5 | 5 | 0 |
| `app` | 3 | 3 | 3 | 0 |
| `ai` | 0 | 1 | 2 | +1 |
| `netmsg` | 1 | 1 | 1 | 0 |

### Ten trial families

| Compiler label | Trial start | Round 281 | Round 282 | Change |
| --- | ---: | ---: | ---: | ---: |
| `cp.select` | 22 | 0 | 0 | 0 |
| `scenario.records` | 33 | 23 | 20 | -3 |
| `stored.read_records` | 10 | 6 | 6 | 0 |
| `goal.read_goal` | 17 | 12 | 12 | 0 |
| `class.map_records` | 37 | 30 | 28 | -2 |
| `group.inspect` | 18 | 0 | 0 | 0 |
| `physics.write_cx` | 27 | 16 | 7 | -9 |
| `utility.read_records_in` | 47 | 36 | 33 | -3 |
| `player.read` | 24 | 0 | 0 | 0 |
| `tech.with_in` | 6 | 0 | 0 | 0 |
| `tech.edit_in` | 15 | 0 | 0 | 0 |
| **Ten families** | **256** | **123** | **106** | **-17** |

### Other decision and edit helpers

| Compiler label | Trial start | Round 281 | Round 282 | Change |
| --- | ---: | ---: | ---: | ---: |
| `unit.records` | 65 | 65 | 54 | -11 |
| `goal.commit_for` | 53 | 53 | 43 | -10 |
| `scenario.edit` | 39 | 40 | 37 | -3 |
| `target.inspect_target_for` | 40 | 40 | 34 | -6 |
| `cp.notify` | 39 | 35 | 31 | -4 |
| `record.commit_in` | 27 | 27 | 24 | -3 |
| `rec.with_unit_and_class_in` | 19 | 19 | 19 | 0 |
| `rec.with_unit_in` | 18 | 18 | 17 | -1 |
| `rec.with_world_unit_in` | 19 | 18 | 18 | 0 |
| `player.run` | 16 | 17 | 15 | -2 |
| `rec.read` | 15 | 15 | 15 | 0 |
| `selection.read_for` | 13 | 13 | 13 | 0 |
| `action.step` | 10 | 10 | 10 | 0 |
| `group.apply_group_mutation` | 6 | 9 | 8 | -1 |
| `transition.run` | 7 | 8 | 8 | 0 |
| `query.live_in` | 8 | 8 | 7 | -1 |
| `goal.make_from` | 2 | 2 | 5 | +3 |
| `lua.with_mut` | 16 | 16 | 12 | -4 |
| `lua.scan` | 17 | 17 | 17 | 0 |
| `lua.charged_query` | 0 | 0 | 5 | +5 |
| `scenario.edit_unit` | 7 | 6 | 4 | -2 |
| `complex.write_record` | 4 | 4 | 4 | 0 |
| `complex.write_records` | 2 | 2 | 2 | 0 |
| `rec.with_unit_class_in` | 4 | 4 | 4 | 0 |
| `physics.with_cx_mut` | 1 | 1 | 1 | 0 |
| `group.update_world` | 42 | 0 | 0 | 0 |

### Clock, media and storage

| Compiler label | Trial start | Round 281 | Round 282 | Change |
| --- | ---: | ---: | ---: | ---: |
| `media.submit` | 29 | 28 | 28 | 0 |
| `tick.timer` | 5 | 5 | 5 | 0 |
| `clock.saved` | 6 | 6 | 6 | 0 |
| `clock.snapshot` | 1 | 1 | 1 | 0 |
| `clock.standalone_daylight` | 1 | 1 | 1 | 0 |
| `store.inspect` | 7 | 7 | 7 | 0 |
| `store.update` | 9 | 9 | 9 | 0 |
| `store.read_at` | 4 | 4 | 4 | 0 |
| `store.write_at` | 3 | 3 | 3 | 0 |
| `store.commit_phase` | 2 | 2 | 2 | 0 |
| `access.inspect` | 0 | 0 | 0 | 0 |
| `access.update` | 0 | 0 | 0 | 0 |

### Borrowed identity resolution

| Compiler label | Trial start | Round 281 | Round 282 | Change |
| --- | ---: | ---: | ---: | ---: |
| `step.resolve` | 14 | 14 | 14 | 0 |

The step resolver already receives a World. Its predecessor
`UnitStep::for_owner` had 115 calls before the first compiler trial and
was removed before the ten parallel trials.

## Where the six additional direct sites came from

| Source file | Round 281 | Round 282 |
| --- | ---: | ---: |
| `ai/units_more.rs` | 0 | 1 |
| `cp/place_game.rs` | 4 | 3 |
| `units/eu_hit.rs` | 0 | 1 |
| `units/host.rs` | 13 | 14 |
| `units/pm_host.rs` | 2 | 3 |
| `units/uc_create.rs` | 1 | 3 |
| `units/ucp_people.rs` | 0 | 1 |

Start the next compiler pass with `research_technology` in
[research.rs](../../crates/ee_sim/src/units/orders/research.rs). Check whether
the building, technology node and selected IDs can share the initial
read. Preserve the dead-building early exit and the first-on-tie rule.
An interruption can run an action, so recheck the affected unit after it.
Also check whether order preparation can share the read for member
selection and validation. Keep dry runs and live orders
consistent. In group code, preserve the order of notices when clearing a
group and replacing its last reference. In player code, resume the timer
cursor after a delivered event without repeating the event. Keep these
checks even when the edit count stays the same.

## Reproduce

Use the same revision of the tools, target and toolchain for each
comparison. The compiler probe inspects a committed tree. Run the other
scans in that revision’s checkout.

```sh
python3 -I tools/port/sim_owner_calls.py --all HEAD
python3 -I tools/port/sim_globals.py
python3 -I tools/port/unsafe_census.py --world-sites ee_sim
python3 -I tools/port/unsafe_census.py --owner-sites ee_sim | wc -l
python3 -I tools/port/unsafe_census.py --ratchet 3566e12707
```
