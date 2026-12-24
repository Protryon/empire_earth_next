# Calls by a named base class

Read on 2026-12-24, after the powers aimed at a unit had failed for five weeks: the C++ asked
`theClass->EECalamityClass::CanCastAt(...)`, the base's body by name, and a later fold of the classes (d617a079e6)
answered with the class's own. No compiler and no test says anything when that happens, so every such call was looked up.

A script listed every `x->Base::Method()` in the C++ as first imported (af3cab7d63) where a class below `Base`
overrides `Method`, 178 calls. Each one of the simulation, the drawing and the network was read against the code of
bb237eac55. Only read: nothing was run for it.

**Result: one difference, `EEUGCastCalamity.cpp:232`, repaired in 0942dabe78.** File names and lines below are the
C++'s of af3cab7d63.

## On another object (43)

| C++ | Here | Same |
|---|---|---|
| `EEUGCastCalamity:232` CanCastAt | `units/calamity.rs` `ValidTarget` | no until 0942dabe78: a power aimed at a unit was never cast |
| `EEUGLoadTransport:119` FindRendezvousTiles | `units/load.rs` `transport_rendezvous`, `rust_goal.rs` | yes: without units the transport's own tile |
| `EEFOFindNewTargetNearOldTarget:1268` GetSurroundingTiles | `uu_host.rs` | yes: the plain ring or the class's own, by the callers' same flag |
| `EECPPersonnel:1260` DetachUnitFromAI | gone with the old computer player | both forms are apart in `player_kind.rs` `detach_in` |
| `EEWorld:490, 492` EEPlayer::Save, Load | `ee_game` `gamecpp/world.rs` `world_replace_player` | yes: the base's parts only |
| `EECPIntelligence:249` UpdateHull | gone with the old computer player | |
| `Unit12:352` URandom::Generate | `rmap/resources.rs` | yes: the draw from 0 to 1, not the whole number |
| `GEModel Caching:410, 543` Generate | gone | |
| 19 x RTSMap::GetTile | the map's `tile` | yes: not virtual, `EEMap`'s only forwards |
| 13 x UReferenceCounter::Dereference | gone: counts kept by hand | `EEComplexUnit:665` (a patrol group's release) was not traced further |
| `EESETriggerScreen:457` DrawBackground | gone with the old interface | |

## The own base, from another method (67)

| C++ | Here | Same |
|---|---|---|
| CreateUnit of `EEUCBuilding:188`, `EEUCNavalCitizen:72`, `EEUCSpaceBuilding:56, 67`, `EEUCSubmergedNaval:80, 105` | `uck_dispatch.rs`, `ucg_sea.rs`, `ucb_release.rs` | yes: all end in the base creation, not the building's |
| `EEUCBuildingPriest:218, 269, 278`, `EEUCSpaceTransport:241, 249, 268` | `uck_dispatch.rs`, `cls_condition.rs`, `cls_transport.rs` | yes: a body for each kind |
| `EEComputerPlayer:216` GetPopulationLimit | `cp/player_game.rs` `population_base` | yes: the own limit without the cap |
| `EEActiveGroup:179`, `EESelectedGroup:115` EEGroup::Add | `units/group_obj.rs` | yes |
| `EEUnit:171` RTSUnit::Invalidate | `units/player_roster.rs` | yes: no second removal |
| `EEUGLoadContainer:320, 415` the goal's Load, Save | `units/load.rs`, after the base goal's part | yes |
| `EEAIAStarBoundedStorage.h:20, 25` | `astar/storage.rs` | yes |
| `EEE3DEnergyWall:290` Load | `ee_render` `effect_wall.rs` `wall_file` | yes |
| `NEMessage:453` ExportSize | `netmsg/codec.rs` | yes: the list's size, without the tick's 12 or 14 bytes |
| `EECCSpecialLocation:81`, `EEAIRectangleArea:106`, `EECPASGSea:187` | gone | nobody calls the first two in the C++ |
| `EEWorld:756` SetCameraTransformation | `ee_game` `gamecpp/camera_io.rs` | open, left so: see below |

The camera: the original skips a move that is not forced while `mIsMovingCamera` is set. Here only saves, loads and
captures read the field. In the original nothing sets it either; only a save could carry it.

## Super calls that skip a nearer class (68)

| C++ | Here | Same |
|---|---|---|
| `EECCAEExtraDamage:101`, `EECCAEMindControl:103` Initialize | `tech/calamity_class.rs` `fill` | yes: time 0 without an effect, 600 only for the plain area effect |
| `EECCSpecialAttack:89` CanCastAt | `tech/calamity_cast.rs` | yes |
| `EEUCAirAnimal:135, 269, 341, 352`, `EEPMAirAnimal:117, 123` | `uca_air.rs`, `cls_condition.rs`, `pm_air.rs` | yes |
| `EEUCFortress:36, 91, 99, 164` | `cls_transport.rs`, `ucx_transports.rs`, `update.rs` | yes: not the land transport's |
| `EEUCGate:242` GetSurroundingTiles | `ucb_gate.rs` | yes |
| `EEUGHealUnit:87, 95` dump, checksum | `combat/goal_heal.rs` | yes |
| `EEE3DCommandConfirmation:145`, `EEE3DMarchingLine:101` Queue | `ee_render` `effect_2d.rs`, `effect_particles.rs` | yes: fog does not hide them |
| 19 x RepairPointers of effects | | the skipped body only forwards |
| 9 x `EECPASG*` | gone with the old computer player | |

The rest of the two lists is the old interface's controls, which are gone. The right click still has a handler on the
command buttons, the improvements, the saved groups, the players' colours and the editor's rotation; that was seen in the
code, not tried.

## What this does not cover

- The 867 ordinary super calls (the same method, the next class up) were not read one by one.
- The reverse, a virtual call that is answered with one fixed body here, is not found by looking for `Base::`.
