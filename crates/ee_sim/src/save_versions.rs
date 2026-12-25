//! Versions of saved games and scenario files. A field is available from
//! its first version onward, including in a later major version.

/// The archive being restored determines how to interpret pending effects
/// and unit scale, independently of the destination world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadSource {
    SavedGame,
    Scenario,
}

/// File version written by both the game and scenario capture serializers.
/// The original wrote 0.250 (.rdata 0x4420ac/0x4420b0). The port added
/// the engine for each computer slot in 0.251, its state and script memory
/// in 0.252, and its AI identifier and revised lobby choices in 0.253.
/// See [`SaveFeature`] for changes from 0.254 onward.
pub const CURRENT: (u32, u32) = (0, 304);

/// The two unsigned words in a save header, ordered by major and then minor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SaveVersion {
    pub major: u32,
    pub minor: u32,
}

impl SaveVersion {
    /// The default for newly created files. Readers always use the header.
    pub const CURRENT: Self = Self::new(CURRENT.0, CURRENT.1);

    pub const fn new(major: u32, minor: u32) -> SaveVersion {
        SaveVersion { major, minor }
    }

    /// Version 0.`minor`.
    pub const fn minor(minor: u32) -> SaveVersion {
        SaveVersion { major: 0, minor }
    }
}

impl From<(u32, u32)> for SaveVersion {
    fn from((major, minor): (u32, u32)) -> Self {
        Self::new(major, minor)
    }
}

impl SaveVersion {
    pub fn has(self, feature: SaveFeature) -> bool {
        self >= feature.introduced()
    }
}

/// A change to the contents of a save. Several changes may share one version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFeature {
    /// From 0.254 a save holds the running game's own values where the original wrote others or nothing, so a game
    /// loaded from it plays on as the game that was saved ("load equals continue", docs/RUST_PLAN.md R5a.2). It was 0.253
    /// on the rust branch until the merge of main ce3df9e4, whose 0.253 is the next engine's AI id (EEPPlayerHelper)
    LiveState,
    /// From 0.255, text uses UTF-8. Older saves decode the header body and
    /// every chunk as Windows-1252 using the version from the save header.
    Utf8Text,
    /// From 0.256 a save holds more of the running state ("load equals continue", second round): the computer
    /// players' round-robin schedule (EEArtificialIntelligence's next player and next update time, EEPWorldHelper; an older
    /// save's loaded game updated its first computer player at its first tick), each computer player's own timers and
    /// flags (EEComputerPlayer: pop cap, enable-time flag, regroup flag, population and damage times), and per unit the
    /// contacts, the animation frame, the exact flight time, rotting time, research, last hit points, garrison and power
    /// (EEComplexUnit; the original saved fractions or rebuilt them at load); the resource manager's timers and the
    /// research manager's flags, the path manager's history, regions and timers, the area effects' locations and lists,
    /// the units' order on each tile (EEPWorldHelper) and each attack sub group's targets, timers and path request
    /// (EECPAttackSubGroup). 0.255 is the UTF-8 text (Utf8Text): a 0.255 save loads without these fields
    RunningState,
    /// From 0.257 a save holds the order of the units in each map region (EEMap::mUnitRegions, EEPWorldHelper): a
    /// load added them in its own order, and the projectiles' impact test and the target searches take the first match
    RegionOrder,
    /// From 0.258 a save holds the computer players' experiment timers (ee/EECPExperimentTimers.h, EEPWorldHelper):
    /// they were function statics, 0 in a loaded game's new process
    ExperimentTimers,
    /// From 0.260 a save holds the towns' ids, order and counters (EESaveTowns): a load rebuilt the towns with new
    /// ids in its own order
    Towns,
    /// From 0.262 a save holds the dead units the units' last attackers still reference (EEPWorldHelper): a load
    /// read NULL where the running game kept the dead attacker
    Ghosts,
    /// From 0.263 a save holds the continent manager as it is (EEAIContinentSave.cpp): its areas with their serials,
    /// the sectors and sub sectors, the grids and counters, and the serials of the herds and towns. A load rebuilt it from
    /// the map as it then was, numbering the herds and towns before the regions: other path areas, sub sectors and choke
    /// points under other serials than the running game's, which the computer players' tasks name
    ContinentRegions,
    /// From 0.265 a save holds the computer players' claim ranges and danger zones after the continent manager
    /// (EECPSaveResourceState, ee/EECPExperimentTimers.h): FindResourceTarget reads them, a load started them empty
    ResourceState,
    /// From 0.268 the towns' block holds each town's area as it is (its tiles, hull, bounds and continent): a load
    /// rebuilt the towns from their buildings in its own order, and a building the saved town's hull had taken could start
    /// a town of its own (seed 6's 2100 s save: two towns and an extra patrol group where the saved game had one)
    TownAreas,
    /// From 0.270 a save holds the order of each player's unit list (EEPWorldHelper): the load inserted the units by
    /// hash bucket index, where the running list holds the buckets in the order they last filled
    PlayerUnitOrder,
    /// From 0.272 each ghost (Ghosts) also holds its resource type and amount, and the ghosts include the
    /// resources and drop sites the gather goals still hold out of the world (a hunted animal's carcass gone, its gatherer
    /// still walking to it): a load read NULL there, and the gatherer was counted with no resource (GetGatherCapacity)
    GhostResources,
    /// From 0.273 a save holds the contagion manager's last helper id after its helpers (EEContagionManager): a load
    /// went on from the highest saved helper's id (0 with none), so a calamity cast after it kept another helper id in its
    /// placeholder than the running game's (the calamity's out-of-synch checksum differed from the next cast on)
    ContagionCounter,
    /// From 0.275 an attack goal writes its target while it holds one, dying or dead (the original wrote -1 for a
    /// target with no hit points left, and the loaded unit lost the goal: RepairPointers failed and cleared the queue), and
    /// the ghosts (Ghosts) include the attack goals' targets and the gather goals' simple resources (a tree or a
    /// mine used up while its gatherer still holds it) out of the world, each record with a complex flag
    GoalGhosts,
    /// From 0.276 a save holds the units' tile searches in progress (EEPathManager::SaveSearches: the machine, its
    /// goal and its storage as ee_astar's bytes): a load asked each of those units' path again (RequestPendingPaths), so
    /// the path came later, through a graph search first, or another one
    PathSearches,
    /// From 0.278 a save holds the graph searches in progress (EEPathManager::SaveGraphSearches: node, machine,
    /// goal, modifier, request and the storage as ee_astar's bytes), and an attack sub group's running request waits for
    /// its own (EEAwaitAutoPathRequest): a load asked each again at the first tick (the sub groups) or from the load (the
    /// units, RequestPendingPaths), so the path came later or another one
    GraphSearches,
    /// From 0.279 a save holds the players' active groups (EESaveActiveGroups, EEActiveGroup.cpp: units, formation,
    /// speeds, reserved destinations, flags and path requests; not the goal), written before the graph searches: a load had
    /// none (the units moved at their own speeds, the groups' requests and finishes were gone)
    ActiveGroups,
    /// From 0.280 a save holds each computer player's per-unit Lua interface state after its next engine's
    /// (EEPPlayerHelper, ee/EECPNextUnits.h: a uint32 length, 0 for none, then the bytes). It was 0.254 on main until the
    /// merge of main 79be8619, whose 0.254 here is LiveState
    UnitsLuaState,
    /// From 0.282 a save holds each player's tech nodes that are not allowed (EETechTreeNode::mIsAllowed false: a
    /// one-off technology queued or researched; EEPWorldHelper.cpp EESaveTechAllowed, after the graph searches): a load
    /// allowed every node again, and a researched one-off technology could be researched a second time.
    TechAllowed,
    /// A location goal waiting on its group path must keep waiting. Resetting
    /// this field made it request an individual route after loading.
    GroupPathState,
    /// From 0.283 a save holds every map tile's terrain type (EEPWorldHelper.cpp EESaveTileTypes, after the tech
    /// flags). EEMap::Load re-types each tile from the terrain table of its mesh vertex's texture, which is not the type the
    /// random map's painting gave it (a painted vertex types the four tiles around it): a loaded map had about 1,000 tiles
    /// of another type (grass, forest floor, cliff), and a unit that the continued game let onto a tile stopped at its edge
    TileTypes,
    /// A loaded goal must exhaust its path retries on the same move as the
    /// original. Through 0.283 the base goal record ended at creation time.
    GoalPathAttempts,
    /// A dead animal's model scale affects the point where a gatherer meets it.
    /// Through 0.284 complex ghost records stored only the placement transform.
    GhostScale,
    /// From 0.286 a save holds each computer player's own difficulty after its other port blocks (a byte, 0xff for
    /// none: the game's; crate::cp::difficulty)
    ComputerDifficulty,
    /// From 0.287 the game's options end with Lock Difficulty (a bool after the map name; EEGameOptions::Load, app
    /// game_options.rs): an older save's game had none, off
    LockDifficulty,
    /// From 0.288 a complex unit retains the deadline for its next collision push.
    PushImmunity,
    /// From 0.289 the farm effect retains the crop pose used in projectile collision.
    FarmSway,
    /// Automatic granary orders admitted before a save but still waiting for a tick.
    PendingReplants,
    /// A moving unit can still use its last blocker when it next chooses a target.
    BlockingUnit,
    /// The per-unit Lua block may include the last sampled danger layers.
    DangerLayers,
    /// The ground and crop models can predate a change in terrain height.
    FarmHeights,
    /// Version 294 holds the ids of the rows whose numbers the file uses (ee_data::saved_rows), after the header's checksum.
    Rows,
    /// A gather goal whose path ended away from its target is inactive, and its citizen goes idle at the next step.
    InactiveGoals,
    /// Version 296 holds the units that a player's civilization has in the place of others.
    ReplacedUnits,
    /// A priest's or hospital's heal goal has its base record (its order flag, path attempts, inactive mark) and the point
    /// it goes to. Through 0.296 a loaded one was a fresh order to (0, 0).
    HealGoals,
    /// The roll a hit gave a spaceship, and whether a unit is packed or was given a build with Shift (its order then ends
    /// without the search for more work).
    UnitRoll,
    /// Each player's population bonus and gatherer limit, which scenario triggers set, its instant building cheat, and
    /// which technologies and epochs it is allowed and has available. A load before gave each player the values of its
    /// civilization and no cheat, unlocked an epoch under research, and gave out the next epoch's technologies early.
    PlayerRules,
    /// The formations that several groups of a player hold together. A load before gave each group its own.
    SharedFormations,
    /// Version 300 preserves the exact floating-point stats of improved unit classes.
    ImprovedStats,
    /// Version 301 has what the mods' handlers keep in the game and gave its players.
    Mods,
    /// Version 302 has the texture layers that the mods chose for a player.
    TextureLayers,
    /// From 0.303 a remembered unit keeps how far its turrets, orbiting parts and wheels were turned.
    RememberedParts,
    /// From 0.304 a save of a game with several people has the lengths of its scenario's voices, and who the queued
    /// messages are for.
    SharedMessages,
}

impl SaveFeature {
    pub const fn introduced(self) -> SaveVersion {
        let minor = match self {
            Self::LiveState => 254,
            Self::Utf8Text => 255,
            Self::RunningState => 256,
            Self::RegionOrder => 257,
            Self::ExperimentTimers => 258,
            Self::Towns => 260,
            Self::Ghosts => 262,
            Self::ContinentRegions => 263,
            Self::ResourceState => 265,
            Self::TownAreas => 268,
            Self::PlayerUnitOrder => 270,
            Self::GhostResources => 272,
            Self::ContagionCounter => 273,
            Self::GoalGhosts => 275,
            Self::PathSearches => 276,
            Self::GraphSearches => 278,
            Self::ActiveGroups => 279,
            Self::UnitsLuaState => 280,
            Self::TechAllowed | Self::GroupPathState => 282,
            Self::TileTypes => 283,
            Self::GoalPathAttempts => 284,
            Self::GhostScale => 285,
            Self::ComputerDifficulty => 286,
            Self::LockDifficulty => 287,
            Self::PushImmunity => 288,
            Self::FarmSway => 289,
            Self::PendingReplants => 290,
            Self::BlockingUnit => 291,
            Self::DangerLayers => 292,
            Self::FarmHeights => 293,
            Self::Rows => 294,
            Self::InactiveGoals => 295,
            Self::ReplacedUnits => 296,
            Self::HealGoals => 297,
            Self::UnitRoll => 297,
            Self::PlayerRules => 298,
            Self::SharedFormations => 299,
            Self::ImprovedStats => 300,
            Self::Mods => 301,
            Self::TextureLayers => 302,
            Self::RememberedParts => 303,
            Self::SharedMessages => 304,
        };
        SaveVersion::minor(minor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_predicate_starts_at_its_minor_version() {
        use SaveFeature::*;
        for (feature, first) in [
            (LiveState, 254),
            (Utf8Text, 255),
            (RunningState, 256),
            (RegionOrder, 257),
            (ExperimentTimers, 258),
            (Towns, 260),
            (Ghosts, 262),
            (ContinentRegions, 263),
            (ResourceState, 265),
            (TownAreas, 268),
            (PlayerUnitOrder, 270),
            (GhostResources, 272),
            (ContagionCounter, 273),
            (GoalGhosts, 275),
            (PathSearches, 276),
            (GraphSearches, 278),
            (ActiveGroups, 279),
            (UnitsLuaState, 280),
            (TechAllowed, 282),
            (GroupPathState, 282),
            (TileTypes, 283),
            (GoalPathAttempts, 284),
            (GhostScale, 285),
            (ComputerDifficulty, 286),
            (LockDifficulty, 287),
            (PushImmunity, 288),
            (FarmSway, 289),
            (PendingReplants, 290),
            (BlockingUnit, 291),
            (DangerLayers, 292),
            (FarmHeights, 293),
            (Rows, 294),
            (InactiveGoals, 295),
            (ReplacedUnits, 296),
            (HealGoals, 297),
            (UnitRoll, 297),
            (PlayerRules, 298),
            (SharedFormations, 299),
            (ImprovedStats, 300),
            (Mods, 301),
            (TextureLayers, 302),
            (RememberedParts, 303),
            (SharedMessages, 304),
        ] {
            assert!(!SaveVersion::minor(first - 1).has(feature), "{feature:?}");
            assert!(SaveVersion::minor(first).has(feature), "{feature:?}");
            assert!(SaveVersion::new(1, 0).has(feature), "{feature:?}");
        }
    }

    #[test]
    fn features_can_share_a_version_and_major_takes_precedence() {
        use SaveFeature::{HealGoals, SharedMessages, UnitRoll};
        assert_eq!(HealGoals.introduced(), UnitRoll.introduced());
        assert!(SaveVersion::from(CURRENT).has(SharedMessages));
        assert!(SaveVersion::new(1, 0) > SaveVersion::minor(u32::MAX));
    }
}
