# Lane rust-saves1: a loaded game plays on as the saved one

The goal is that a game loaded from a save has the same simulation as the game that was saved. Two losses found before
the lane started (`d4fec742cd`, `f6357610ca`) mattered only when the save fell on one particular step, so the lane
looked for more by reading every record that `ee_sim`'s `World` reaches.

## Fixed

| What the load lost or changed | Since |
|---|---|
| A save made while an ally's `attack_player`, `defend_player` or `flare` request waited for the AI did not load at all | all saves |
| A heal goal's base record (order flag, path attempts, inactive mark) and its location | 0.297 |
| A unit's roll, its packed mark and the mark of a build queued with Shift | 0.297 |
| A player's population bonus and gatherer limit set by a scenario trigger, and the instant building cheat | 0.298 |
| The lock on an epoch under research (`ai.tech_allowed`), and the next epoch's technologies came out as available | 0.298 |
| Which groups hold one formation together. The groups of a player's orders share the selection's, and each order turns it, so a path that arrives after a later order is laid out with that order's facing. The load gave each group a copy | 0.299 |
| An improved class's exact attributes. Rebuilding levels and civilization bonuses in another order changed a [Composite Bow hit](../Ai/CLASSIC_SAVE_REPLAY.md) from 15 to 14 | 0.300 |
| A calamity whose caster or target had died was dropped | saves written since the fix, no new version |
| The exhausted resource whose load a citizen still carries, which decides the drop site's bonus | saves written since the fix, no new version |
| The AI's last scan: home resources, enemy buildings, the order of the sorted forests | AI block 7 |
| The militia and naval flight intervals of the AI's reflexes | AI block 7 |
| The first deadline of the AI's micro step, in a game saved before it was set | all saves |
| What the AI scripts read once from `ai.class` and kept outside `memory` | script memory |
| A computer player's volcano (or other fixed unit) on a cliff tile was removed | saves from 0.283 |
| A storm or volcano named its unit after a load, which the out-of-synch checksum counts | all saves |

Older saves load as before. In a save of 0.283 or later the two calamity fixes also apply, as they need no new data.

## Declared changes of the played game

These three change a game that is never saved. All are intended.

- A micro turn starts with an empty step cache (`6785d7c4d6`). It used to read what the last full step had cached, which
  a loaded game does not have.
- Boom's soldiers follow their guard again after a recovery operation. They used to ignore its orders for the rest of
  the game.
- `ai.place` finds sites for docks, naval yards and the space buildings in its "classic" mode. The original collected
  the shore tiles in the build manager's first turn. After that manager was removed only a load collected them, so the
  mode found no such site in a game that was never loaded. They are now collected at the first search. Of the scripts,
  only `verbs.build` asks this way, and not for docks.

## Census: fields that need an argument

Everything not listed is saved.

### Units

| Field | Why a load may leave it out |
|---|---|
| `mCalamityFlags` | Marked again when the calamities are restored |
| `mIsCollidable`, `mCanBeHidden`, `mIsCitizen` | Come from the class or its category |
| `mNumPathRequests` | Counts requests. Only the traces and the checkpoints read it |
| `mFormationSlot` | Read to skip an equal write, and to choose which units show a marker |
| `mOrbitals` | Drawing |
| A dead unit that others still hold is live again | Nothing asks for the mark. `mIsValid` is false in both games |
| `mL334`, `mL338`, `mU356`, `mU35E` | Nothing reads them |

### Players

| Field | Why a load may leave it out |
|---|---|
| `mConversionFactor`, `mTributeFee`, `mPopulationLimitBonus`, `mBB44` | The civilization and the researched technologies are applied again |
| `mWonderState`, `mAreaConversion`, `mHealsUnits` | The wonders register again |
| Hero and teleporter counts | Counted again from the units. The checksum holds them |
| `mEarthquakeShaken` | Drawing, cleared in each tick |
| `mJITManufacturing` | Used up inside one message |
| `mNumAttacks` | Counted again from the attack goals. The played count drifts upwards (see Open), so the two differ. It only decides when `mCombatState` falls back and clears `mNextEnableTime`, `mBuildingDamaged` and `mCitizenDamaged`, and nothing in the simulation reads those |
| `mDamageFrom` | Only the traces and the checkpoints read it |
| `mLastAcknowledgedGroup`, a selection's `change_time` | When the player's units answer with their voices |
| The AI placement's `types_seen` | Only sets the town's tile from the first unit, and the tile is saved |
| The strategy's `seen` units | Buildings are saved. The scan reads its soldiers in the same call. The others only end a search early that finds nothing |
| `mShiftMode` | Whether the player holds Shift. It is left out on purpose: restored, it would stay on until the next Shift message |

### World

| Field | Why a load may leave it out |
|---|---|
| The formation of `mSelectedGroup` | Only the interface reads it |
| A running group's goal | Read when the order starts and at its end, to delete it. The units have their own goals |
| `live_influence` | Sums of the placed units per region, built again by the placement |
| `collision_period` | Sampled again at the start of each tick |
| `voting` | Only a later proposal reads it, to refuse a second one |
| `ai_inbox` | Chat lines that no AI has read yet. Accepted: the AI reads them at its next turn |
| `ai_traces`, `game_log`, `logged_selections`, `fanaticism_colors`, `voices` | Traces, logs, drawing and sound |
| `reload_range`, the calamity and unit class tables | Read from the data |

### The AI's Lua

Only `memory` survives a load, and `EE_AI_RELOAD=1` forgets everything else at every turn of a running game.

| Local or cache | Why a load may leave it out |
|---|---|
| The step cache (`lib/verbs`) | Every step and every micro turn starts with an empty one |
| Class caches in Age of AI's `holy`, `creep`, `ferry`, `tactics`, `packing` | Hold only class data that no improvement changes |
| `can_hurt`, `factor`, `role`, `sProducers` | The same |
| `busy_now`, `sees_all`, `G.committed`, `SN_TR_CAP` | Set at the start of each step. Boom never emptied `G.committed`, which was a bug of the played game (fixed) |
| `PENDING` in `voice.lua` | Requests to the language model |

A static cache still costs work budget (`ai.used`) at its first use. After a load the first step pays that again, which
can matter only when that step reaches its budget.

## Open

- An attack that ends after its attacker or target is gone is never taken off the player's `mNumAttacks`. A played game
  counted 32 attacks with 7 attack goals in the whole world.

## How to check

`docs/PORTING.md` and `sim_oracle.py saveload -h` have the commands. Many saves of one played game find the most:

```
python3 -I tools/sim_oracle.py saveload NAME --settings calamity --seeds 5 --at 330-2630:100 --play 45
```

Results on 2026-12-22, with the program of `95d3d514d5` (save version 0.299, every fix above):

- `calamity` and `next`, seed 5, a save every 100 s from 330 s to 2630 s: all 48 play on identically for 45 s.
- The oracle game, seeds 2-7 at 600, 1350 and 2100 s: all 18 saves reach the end (2700 s) identically. Calamity seeds
  2-3 at 1000 and 1900 s do as well.
- `sim_oracle.py reload` for Classic, Boom and Age of AI, seeds 2 and 5, 2700 s: each game is the same with the script
  loaded again at every turn as with the script kept.
- Classic asked for a dock site once a minute in games never loaded (Large Islands and the oracle map, seed 5): the
  mode found sites on both maps, and three docks were built on them. No naval yard was built.

Before that, 68 saves of oracle, space, Mediterranean and Highlands with four AIs (seed 9) played on identically with a
program that lacked the calamity, technology, micro step and later fixes.

For a failure, run the one save again with `--dump-tick MS` at the tick that the report names, and compare the two dumps.
`--world` dumps every field, for `cargo run -p xtask -- world-diff A B`.

## One version per archive (batches 103 through 125)

The file header supplies [`SaveVersion`](../../crates/ee_sim/src/save_versions.rs).
Both writers use `SaveVersion::CURRENT`. At batch 125 this was 0.304.
[Version 0.305](shared-messages.md#restoring-a-game) also records whether the game
chose a computer player’s name. A loader passes the version it
read down to the individual records. `LoadSource` distinguishes the parts that
depend on whether this is a saved match or a scenario.

| Passes | Where the same header applies |
|---|---|
| 103 and 104 | The 42 feature boundaries, including two at 0.297, and the choice of computer player layout |
| 105 and 106 | Scenario capture, objects, effects and the unit extensions for live and running games |
| 107 through 111 | World, player, civilization, computer, herd and patrol records |
| 112 through 115 | Combat, pathfinding and worker goals within each queue |
| 116 through 120 | Simulation clock, game chunks, map tiles and remembered images |
| 121 through 125 | Upgrades, calamities, projectiles, scenario loading, captures and fuzz seeds |

The standalone reader also follows the game's boundaries for saved data rows,
civilization replacements, AI scans and pending wall routes. A citizen's last
resource may already have left the live roster. Look up that retained unit when
checking the saved reference. Longer standalone continuations remain a separate
check from running the game on the other build's save.

All 172,536 comparisons against the previous feature tests agreed. The tests
also check the cursor after a unit, a combat goal and an older memory record.
The [integration results](modernization-passes.md#batches-103-through-125)
cover both directions between builds.
