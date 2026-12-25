//! The save versions' predicates (were ee/EESaveGameFiles.h's inlines): whether a save of version major.minor holds a
//! block or field the port added.
#![allow(non_snake_case)]

/// The archive being restored determines how to interpret pending effects
/// and unit scale, independently of the destination world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadSource {
    SavedGame,
    Scenario,
}

/// File version written by both the game and scenario capture serializers.
pub const CURRENT: (u32, u32) = (0, 304);

/// port: from 0.254 a save holds the running game's own values where the original wrote others or nothing, so a game
/// loaded from it plays on as the game that was saved ("load equals continue", docs/RUST_PLAN.md R5a.2). It was 0.253
/// on the rust branch until the merge of main ce3df9e4, whose 0.253 is the next engine's AI id (EEPPlayerHelper)
pub fn EESaveHasLiveState(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 254
}

/// From 0.255, text uses UTF-8. Older saves decode the header body and
/// every chunk as Windows-1252 using the version from the save header.
pub fn EESaveTextIsUtf8(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 255
}

/// port: from 0.256 a save holds more of the running state ("load equals continue", second round): the computer
/// players' round-robin schedule (EEArtificialIntelligence's next player and next update time, EEPWorldHelper; an older
/// save's loaded game updated its first computer player at its first tick), each computer player's own timers and
/// flags (EEComputerPlayer: pop cap, enable-time flag, regroup flag, population and damage times), and per unit the
/// contacts, the animation frame, the exact flight time, rotting time, research, last hit points, garrison and power
/// (EEComplexUnit; the original saved fractions or rebuilt them at load); the resource manager's timers and the
/// research manager's flags, the path manager's history, regions and timers, the area effects' locations and lists,
/// the units' order on each tile (EEPWorldHelper) and each attack sub group's targets, timers and path request
/// (EECPAttackSubGroup). 0.255 is the UTF-8 text (EESaveTextIsUtf8): a 0.255 save loads without these fields
pub fn EESaveHasRunningState(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 256
}

/// port: from 0.257 a save holds the order of the units in each map region (EEMap::mUnitRegions, EEPWorldHelper): a
/// load added them in its own order, and the projectiles' impact test and the target searches take the first match
pub fn EESaveHasRegionOrder(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 257
}

/// port: from 0.258 a save holds the computer players' experiment timers (ee/EECPExperimentTimers.h, EEPWorldHelper):
/// they were function statics, 0 in a loaded game's new process
pub fn EESaveHasExperimentTimers(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 258
}

/// port: from 0.260 a save holds the towns' ids, order and counters (EESaveTowns): a load rebuilt the towns with new
/// ids in its own order
pub fn EESaveHasTowns(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 260
}

/// port: from 0.262 a save holds the dead units the units' last attackers still reference (EEPWorldHelper): a load
/// read NULL where the running game kept the dead attacker
pub fn EESaveHasGhosts(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 262
}

/// port: from 0.263 a save holds the continent manager as it is (EEAIContinentSave.cpp): its areas with their serials,
/// the sectors and sub sectors, the grids and counters, and the serials of the herds and towns. A load rebuilt it from
/// the map as it then was, numbering the herds and towns before the regions: other path areas, sub sectors and choke
/// points under other serials than the running game's, which the computer players' tasks name
pub fn EESaveHasContinentRegions(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 263
}

/// port: from 0.265 a save holds the computer players' claim ranges and danger zones after the continent manager
/// (EECPSaveResourceState, ee/EECPExperimentTimers.h): FindResourceTarget reads them, a load started them empty
pub fn EESaveHasResourceState(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 265
}

/// port: from 0.268 the towns' block holds each town's area as it is (its tiles, hull, bounds and continent): a load
/// rebuilt the towns from their buildings in its own order, and a building the saved town's hull had taken could start
/// a town of its own (seed 6's 2100 s save: two towns and an extra patrol group where the saved game had one)
pub fn EESaveHasTownAreas(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 268
}

/// port: from 0.270 a save holds the order of each player's unit list (EEPWorldHelper): the load inserted the units by
/// hash bucket index, where the running list holds the buckets in the order they last filled
pub fn EESaveHasPlayerUnitOrder(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 270
}

/// port: from 0.272 each ghost (EESaveHasGhosts) also holds its resource type and amount, and the ghosts include the
/// resources and drop sites the gather goals still hold out of the world (a hunted animal's carcass gone, its gatherer
/// still walking to it): a load read NULL there, and the gatherer was counted with no resource (GetGatherCapacity)
pub fn EESaveHasGhostResources(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 272
}

/// port: from 0.273 a save holds the contagion manager's last helper id after its helpers (EEContagionManager): a load
/// went on from the highest saved helper's id (0 with none), so a calamity cast after it kept another helper id in its
/// placeholder than the running game's (the calamity's out-of-synch checksum differed from the next cast on)
pub fn EESaveHasContagionCounter(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 273
}

/// port: from 0.275 an attack goal writes its target while it holds one, dying or dead (the original wrote -1 for a
/// target with no hit points left, and the loaded unit lost the goal: RepairPointers failed and cleared the queue), and
/// the ghosts (EESaveHasGhosts) include the attack goals' targets and the gather goals' simple resources (a tree or a
/// mine used up while its gatherer still holds it) out of the world, each record with a complex flag
pub fn EESaveHasGoalGhosts(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 275
}

/// port: from 0.276 a save holds the units' tile searches in progress (EEPathManager::SaveSearches: the machine, its
/// goal and its storage as ee_astar's bytes): a load asked each of those units' path again (RequestPendingPaths), so
/// the path came later, through a graph search first, or another one
pub fn EESaveHasPathSearches(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 276
}

/// port: from 0.278 a save holds the graph searches in progress (EEPathManager::SaveGraphSearches: node, machine,
/// goal, modifier, request and the storage as ee_astar's bytes), and an attack sub group's running request waits for
/// its own (EEAwaitAutoPathRequest): a load asked each again at the first tick (the sub groups) or from the load (the
/// units, RequestPendingPaths), so the path came later or another one
pub fn EESaveHasGraphSearches(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 278
}

/// port: from 0.279 a save holds the players' active groups (EESaveActiveGroups, EEActiveGroup.cpp: units, formation,
/// speeds, reserved destinations, flags and path requests; not the goal), written before the graph searches: a load had
/// none (the units moved at their own speeds, the groups' requests and finishes were gone)
pub fn EESaveHasActiveGroups(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 279
}

/// port: from 0.280 a save holds each computer player's per-unit Lua interface state after its next engine's
/// (EEPPlayerHelper, ee/EECPNextUnits.h: a uint32 length, 0 for none, then the bytes). It was 0.254 on main until the
/// merge of main 79be8619, whose 0.254 here is EESaveHasLiveState
pub fn EESaveHasUnitsLuaState(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 280
}

/// port: from 0.282 a save holds each player's tech nodes that are not allowed (EETechTreeNode::mIsAllowed false: a
/// one-off technology queued or researched; EEPWorldHelper.cpp EESaveTechAllowed, after the graph searches): a load
/// allowed every node again, and a researched one-off technology could be researched a second time. Also from 0.282
/// each location goal holds its group path state (ee_units location.rs GROUP_PATH_STATE_MINOR; the original never
/// saved it)
pub fn EESaveHasTechAllowed(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 282
}

/// port: from 0.283 a save holds every map tile's terrain type (EEPWorldHelper.cpp EESaveTileTypes, after the tech
/// flags). EEMap::Load re-types each tile from the terrain table of its mesh vertex's texture, which is not the type the
/// random map's painting gave it (a painted vertex types the four tiles around it): a loaded map had about 1,000 tiles
/// of another type (grass, forest floor, cliff), and a unit that the continued game let onto a tile stopped at its edge
pub fn EESaveHasTileTypes(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 283
}

/// A loaded goal must exhaust its path retries on the same move as the
/// original. Through 0.283 the base goal record ended at creation time.
pub fn EESaveHasGoalPathAttempts(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 284
}

/// A dead animal's model scale affects the point where a gatherer meets it.
/// Through 0.284 complex ghost records stored only the placement transform.
pub fn EESaveHasGhostScale(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 285
}

/// port: from 0.286 a save holds each computer player's own difficulty after its other port blocks (a byte, 0xff for
/// none: the game's; crate::cp::difficulty)
pub fn EESaveHasComputerDifficulty(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 286
}

/// port: from 0.287 the game's options end with Lock Difficulty (a bool after the map name; EEGameOptions::Load, app
/// game_options.rs): an older save's game had none, off
pub fn EESaveHasLockDifficulty(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 287
}

/// From 0.288 a complex unit retains the deadline for its next collision push.
pub fn EESaveHasPushImmunity(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 288
}

/// From 0.289 the farm effect retains the crop pose used in projectile collision.
pub fn EESaveHasFarmSway(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 289
}

/// Automatic granary orders admitted before a save but still waiting for a tick.
pub fn EESaveHasPendingReplants(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 290
}

/// A moving unit can still use its last blocker when it next chooses a target.
pub fn EESaveHasBlockingUnit(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 291
}

/// The per-unit Lua block may include the last sampled danger layers.
pub fn EESaveHasDangerLayers(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 292
}

/// The ground and crop models can predate a change in terrain height.
pub fn EESaveHasFarmHeights(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 293
}

/// Version 294 holds the ids of the rows whose numbers the file uses (ee_data::saved_rows), after the header's checksum.
pub fn EESaveHasRows(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 294
}

/// A gather goal whose path ended away from its target is inactive, and its citizen goes idle at the next step.
pub fn EESaveHasInactiveGoals(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 295
}

/// Version 296 holds the units that a player's civilization has in the place of others.
pub fn EESaveHasReplacedUnits(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 296
}

/// A priest's or hospital's heal goal has its base record (its order flag, path attempts, inactive mark) and the point
/// it goes to. Through 0.296 a loaded one was a fresh order to (0, 0).
pub fn EESaveHasHealGoals(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 297
}

/// The roll a hit gave a spaceship, and whether a unit is packed or was given a build with Shift (its order then ends
/// without the search for more work).
pub fn EESaveHasUnitRoll(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 297
}

/// Each player's population bonus and gatherer limit, which scenario triggers set, its instant building cheat, and
/// which technologies and epochs it is allowed and has available. A load before gave each player the values of its
/// civilization and no cheat, unlocked an epoch under research, and gave out the next epoch's technologies early.
pub fn EESaveHasPlayerRules(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 298
}

/// The formations that several groups of a player hold together. A load before gave each group its own.
pub fn EESaveHasSharedFormations(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 299
}

/// Version 300 preserves the exact floating-point stats of improved unit classes.
pub fn EESaveHasImprovedStats(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 300
}

/// Version 301 has what the mods' handlers keep in the game and gave its players.
pub fn EESaveHasModState(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 301
}

/// Version 302 has the texture layers that the mods chose for a player.
pub fn EESaveHasTextureLayers(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 302
}

/// From 0.303 a remembered unit keeps how far its turrets, orbiting parts and wheels were turned.
pub fn EESaveHasRememberedParts(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 303
}

/// From 0.304 a save of a game with several people has the lengths of its scenario's voices, and who the queued
/// messages are for.
pub fn EESaveHasSharedMessages(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 304
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_predicate_starts_at_its_minor_version() {
        assert!(!EESaveHasLiveState(0, 253) && EESaveHasLiveState(0, 254) && EESaveHasLiveState(1, 0));
        assert!(!EESaveTextIsUtf8(0, 254) && EESaveTextIsUtf8(0, 255) && EESaveTextIsUtf8(1, 0));
        assert!(!EESaveHasRunningState(0, 255) && EESaveHasRunningState(0, 256) && EESaveHasRunningState(1, 0));
        assert!(!EESaveHasRegionOrder(0, 256) && EESaveHasRegionOrder(0, 257) && EESaveHasRegionOrder(1, 0));
        assert!(
            !EESaveHasExperimentTimers(0, 257) && EESaveHasExperimentTimers(0, 258) && EESaveHasExperimentTimers(1, 0)
        );
        assert!(!EESaveHasTowns(0, 259) && EESaveHasTowns(0, 260) && EESaveHasTowns(1, 0));
        assert!(!EESaveHasGhosts(0, 261) && EESaveHasGhosts(0, 262) && EESaveHasGhosts(1, 0));
        assert!(
            !EESaveHasContinentRegions(0, 262) && EESaveHasContinentRegions(0, 263) && EESaveHasContinentRegions(1, 0)
        );
        assert!(!EESaveHasResourceState(0, 264) && EESaveHasResourceState(0, 265) && EESaveHasResourceState(1, 0));
        assert!(!EESaveHasTownAreas(0, 267) && EESaveHasTownAreas(0, 268) && EESaveHasTownAreas(1, 0));
        assert!(
            !EESaveHasPlayerUnitOrder(0, 269) && EESaveHasPlayerUnitOrder(0, 270) && EESaveHasPlayerUnitOrder(1, 0)
        );
        assert!(!EESaveHasGhostResources(0, 271) && EESaveHasGhostResources(0, 272) && EESaveHasGhostResources(1, 0));
        assert!(
            !EESaveHasContagionCounter(0, 272) && EESaveHasContagionCounter(0, 273) && EESaveHasContagionCounter(1, 0)
        );
        assert!(!EESaveHasGoalGhosts(0, 274) && EESaveHasGoalGhosts(0, 275) && EESaveHasGoalGhosts(1, 0));
        assert!(!EESaveHasPathSearches(0, 275) && EESaveHasPathSearches(0, 276) && EESaveHasPathSearches(1, 0));
        assert!(!EESaveHasGraphSearches(0, 277) && EESaveHasGraphSearches(0, 278) && EESaveHasGraphSearches(1, 0));
        assert!(!EESaveHasActiveGroups(0, 278) && EESaveHasActiveGroups(0, 279) && EESaveHasActiveGroups(1, 0));
        assert!(!EESaveHasUnitsLuaState(0, 279) && EESaveHasUnitsLuaState(0, 280) && EESaveHasUnitsLuaState(1, 0));
        assert!(!EESaveHasTechAllowed(0, 281) && EESaveHasTechAllowed(0, 282) && EESaveHasTechAllowed(1, 0));
        assert!(!EESaveHasGoalPathAttempts(0, 283));
        assert!(EESaveHasGoalPathAttempts(0, 284));
        assert!(EESaveHasGoalPathAttempts(1, 0));
        assert!(!EESaveHasGhostScale(0, 284) && EESaveHasGhostScale(0, 285) && EESaveHasGhostScale(1, 0));
        assert!(!EESaveHasTileTypes(0, 282) && EESaveHasTileTypes(0, 283) && EESaveHasTileTypes(1, 0));
        assert!(
            !EESaveHasComputerDifficulty(0, 285)
                && EESaveHasComputerDifficulty(0, 286)
                && EESaveHasComputerDifficulty(1, 0)
        );
        assert!(!EESaveHasPushImmunity(0, 287) && EESaveHasPushImmunity(0, 288) && EESaveHasPushImmunity(1, 0));
        assert!(!EESaveHasFarmSway(0, 288) && EESaveHasFarmSway(0, 289) && EESaveHasFarmSway(1, 0));
        assert!(!EESaveHasDangerLayers(0, 291) && EESaveHasDangerLayers(0, 292) && EESaveHasDangerLayers(1, 0));
        assert!(!EESaveHasInactiveGoals(0, 294) && EESaveHasInactiveGoals(0, 295) && EESaveHasInactiveGoals(1, 0));
        assert!(!EESaveHasReplacedUnits(0, 295) && EESaveHasReplacedUnits(0, 296) && EESaveHasReplacedUnits(1, 0));
        assert!(!EESaveHasUnitRoll(0, 296) && EESaveHasUnitRoll(0, 297) && EESaveHasUnitRoll(1, 0));
        assert!(!EESaveHasPlayerRules(0, 297) && EESaveHasPlayerRules(0, 298) && EESaveHasPlayerRules(1, 0));
        assert!(
            !EESaveHasSharedFormations(0, 298) && EESaveHasSharedFormations(0, 299) && EESaveHasSharedFormations(1, 0)
        );
        assert!(!EESaveHasImprovedStats(0, 299) && EESaveHasImprovedStats(0, 300) && EESaveHasImprovedStats(1, 0));
        assert!(!EESaveHasModState(0, 300) && EESaveHasModState(0, 301) && EESaveHasModState(1, 0));
        assert!(
            !EESaveHasRememberedParts(0, 302) && EESaveHasRememberedParts(0, 303) && EESaveHasRememberedParts(1, 0)
        );
        assert!(!EESaveHasSharedMessages(0, 303) && EESaveHasSharedMessages(0, 304) && EESaveHasSharedMessages(1, 0));
        assert!(!EESaveHasTextureLayers(0, 301) && EESaveHasTextureLayers(0, 302) && EESaveHasTextureLayers(1, 0));
        assert!(!EESaveHasHealGoals(0, 296) && EESaveHasHealGoals(0, 297) && EESaveHasHealGoals(1, 0));
        assert!(!EESaveHasRows(0, 293) && EESaveHasRows(0, 294) && EESaveHasRows(1, 0));
        assert!(!EESaveHasFarmHeights(0, 292) && EESaveHasFarmHeights(0, 293) && EESaveHasFarmHeights(1, 0));
        assert!(!EESaveHasBlockingUnit(0, 290) && EESaveHasBlockingUnit(0, 291) && EESaveHasBlockingUnit(1, 0));
        assert!(
            !EESaveHasPendingReplants(0, 289) && EESaveHasPendingReplants(0, 290) && EESaveHasPendingReplants(1, 0)
        );
        assert!(!EESaveHasLockDifficulty(0, 286) && EESaveHasLockDifficulty(0, 287) && EESaveHasLockDifficulty(1, 0));
    }
}
