//! The unit host's plain reads and stores (the units' lane, round 13): the `EE_UNITS_CU_*` statements of
//! `ee_units_cu_host` (EEComplexUnit.cpp) that only read or write a member of the unit's, another unit's, a class's,
//! a class upgrade's or a player's Rust record (or a pointer member the world layout registers) are answered here,
//! before the game's host is asked ([`cu_view`], from cu_body.rs `Game::cu`). Each answer has the C++ statement's
//! type conversion: a `long` sign-extends, an `unsigned long`, a `uint32_t` or a float's bits zero-extend, a pointer
//! is its address, a `bool` 0 or 1.

use crate::units::atc;
use crate::units::cu_body::*;
use crate::units::cu_cargo::*;
use crate::units::cu_life::*;
use crate::units::cu_more::*;
use crate::units::cu_records::Query;
use crate::units::cu_small::*;
use crate::units::cu_world::*;
use crate::units::goals;
use crate::units::rec;
use crate::units::u12a_small::*;
use crate::units::uc_is::{EE_UNITS_UC_IS_AIR_BASE, EE_UNITS_UC_IS_TRANSPORT};

/// `kGoalBuildRepair` (an `EEUnitGoal`'s `mKind`)
const CU_VIEW_GOAL_BUILD_REPAIR: u8 = 4;

fn pm<T>(h: u64) -> *mut T {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

fn pc<T>(h: u64) -> *const T {
    std::ptr::with_exposed_provenance(h as usize)
}

/// `player->mAirTraffic[kind - 1]`
fn player_atc(player: u64, kind: i64) -> Option<crate::ids::AtcId> {
    crate::units::uc_view::player_atc(player, kind)
}

fn p(h: u64) -> *mut std::ffi::c_void {
    pm(h)
}

fn long(v: i32) -> i64 {
    v as i64
}

fn ulong(v: u32) -> i64 {
    v as u64 as i64
}

fn bits(v: f32) -> i64 {
    i64::from(v.to_bits())
}

/// The low 32 bits of an `unsigned long` (the C++ `(uint32_t)` cast; a no-op where `long` is 32-bit)
#[allow(clippy::unnecessary_cast)]
fn low32(v: u32) -> u32 {
    v as u32
}

/// Tile `tile`'s visibility count for `player` above `above` or the player's `mSeesAll` (`EETile::IsVisibleTo`: 0,
/// `IsSeenBy`: 1; false for no tile).
pub(crate) fn tile_seen(tile: u64, player: u64, above: u32) -> bool {
    crate::world::game_hooks::with_world(|w| {
        let p = w.player_by_handle(player);
        let t = w.map().and_then(|m| m.array_index_of_handle(tile).and_then(|idx| m.tile_by_array_index(idx as usize)));
        match (t, p) {
            (Some(tile), Some(p)) => tile.visibility(p.raw_id() as usize) > above || p.rts.mSeesAll,
            _ => false,
        }
    })
}

use crate::ids::{GoalId, PatrolGroupId};
use crate::units::rec::{with_unit, with_unit_mut};

/// A unit object's records, by its handle.
#[derive(Clone, Copy)]
struct U(u64);

impl U {
    /// `mPlayer` (an `EEPlayer*`)
    fn player(self) -> u64 {
        rec::unit_player_handle(self.0)
    }
    /// `mTile`
    fn tile(self) -> u64 {
        rec::unit_tile_handle(self.0)
    }
    /// `mTileNode`
    fn tile_node(self) -> u64 {
        with_unit(self.0, |u| crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode)).unwrap_or(0)
    }
    /// `mObjectKind`
    fn object_kind(self) -> u8 {
        with_unit(self.0, |u| u.rts.mObjectKind.mValue).unwrap_or(0)
    }
    /// `mPhysicalModel.frame`
    fn frame(self) -> u32 {
        with_unit(self.0, |u| u.physical_model.frame).unwrap_or(0)
    }
    /// `mComplexUnit`
    fn complex(self) -> U {
        U(rec::complex_handle(self.0))
    }
    /// `mCommand ? mCommand->mType : 0`
    fn command_type(self) -> i64 {
        crate::units::goal_obj::with_world_read(|t| {
            crate::units::rec::unit_view(t, self.0).map_or(0, |u| i64::from(u.command_type()))
        })
    }
    /// `mGoalState` (0: none) and its `mKind`
    fn goal_state(self) -> Option<(u64, u8)> {
        crate::world::game_hooks::with_world(|w| {
            let goal = rec::unit_in(w, self.0)?.complex.mGoalState?.to_raw();
            (goal != 0).then(|| (goal, crate::units::goal_obj::goal_kind_at_in(w, goal as usize)))
        })
    }
    fn goal_kind(self) -> Option<u8> {
        self.goal_state().map(|(_, kind)| kind)
    }
    /// `mPhysicalModel.GetLocation()`'s x, y, z (the transformation's last column)
    fn location(self, i: usize) -> f32 {
        with_unit(self.0, |u| u.physical_model.location.m[i][3]).unwrap_or(0.0)
    }
}

/// `mIsDisabled && !IsProtected()` of a complex unit (protected: disabled, by reason 0x1a or 0x1c)
fn disabled_unprotected(u: U) -> bool {
    with_unit(u.0, |unit| {
        let disabled = unit.complex.mIsDisabled;
        let reason = unit.complex.mDisabledReason;
        disabled && !(disabled && (reason == 0x1a || reason == 0x1c))
    })
    .unwrap_or(false)
}

/// `gWorld.mMap->GetTile(x, y)` (0 off the map or without a map; the arguments as the `unsigned long`s it takes)
pub(crate) fn map_tile(x: i64, y: i64) -> i64 {
    let ux = x as i32 as u32 as u64 as i64;
    let uy = y as i32 as u32 as u64 as i64;
    crate::units::rec::MapSource::Active(0)
        .read(|m| m.tile(ux, uy).map_or(0, |tile| tile.as_handle() as i64))
        .unwrap_or(0)
}

/// `gPhysics->mGameTime` (the physics' `long`)
pub(crate) fn game_time() -> i64 {
    crate::units::goal_obj::with_world_read(|t| crate::world::WorldView::global(t).map_or(0, |w| w.game_time()))
}

/// The answer of `ee_units_cu_host`'s statement `op` when it is a plain record read or store (None: the game's
/// host answers it).
///
/// # Safety
/// As the host's: `unit` is the live complex unit of the body (0 for the pool's statements), `a` the statement's
/// object, on the simulation thread inside the C++ member that handed over the unit.
pub(crate) unsafe fn cu_view(op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    // Decode before borrowing. Calls into goals, media or the host must remain
    // outside this branch so that a callback can freely re-enter the world.
    enum Read {
        NumPlayers,
        Player(usize),
        ComplexScale,
        ComplexCommand,
        ComplexLocation(usize),
        Projectile,
        BuildQueueIndex,
    }
    let read = match op {
        EE_UNITS_CU_NUM_PLAYERS => Some(Read::NumPlayers),
        EE_UNITS_CU_PLAYER_AT => Some(Read::Player(Some(usize::from(b as u16)).filter(|&i| i < 17)?)),
        EE_UNITS_CUM_SCALE_OF => Some(Read::ComplexScale),
        EE_UNITS_CU_COMMAND_OR_ZERO => Some(Read::ComplexCommand),
        EE_UNITS_CU_CHECKSUM_LOCATION => Some(Read::ComplexLocation(match b {
            0 => 0,
            1 => 1,
            _ => 2,
        })),
        EE_UNITS_CU_PROJECTILE_CLASS => Some(Read::Projectile),
        EE_UNITS_CU_BUILD_QUEUE_FIND => Some(Read::BuildQueueIndex),
        _ => None,
    };
    if let Some(read) = read {
        return Some(crate::world::game_hooks::with_world(|w| {
            let units = w.units();
            let complex = |handle| rec::unit_in(w, handle).and_then(|x| x.unit.mComplexUnit);
            match read {
                Read::NumPlayers => {
                    crate::world::WorldView::from_world(w).map_or(0, |v| ulong(v.rts().get().mNumPlayers))
                }
                Read::Player(index) => player_slot_handle(w, index) as i64,
                Read::ComplexScale => {
                    f[0] = complex(a).and_then(|id| units.get(id)).map_or(0.0, |x| x.physical_model.scale);
                    0
                }
                Read::ComplexCommand => complex(unit)
                    .and_then(|id| crate::world::UnitView::from_world_id(w, id))
                    .map_or(0, |x| i64::from(x.command_type())),
                Read::ComplexLocation(axis) => bits(
                    complex(unit).and_then(|id| units.get(id)).map_or(0.0, |x| x.physical_model.location.m[axis][3]),
                ),
                Read::Projectile => rec::unit_in(w, unit)
                    .and_then(|u| w.class(u.unit.mUnitClass?))
                    .and_then(|class| w.class(class.links.mProjectileClass?))
                    .map_or(0, |cls| cls.as_handle() as i64),
                Read::BuildQueueIndex => {
                    let target = units.id_of_handle(a);
                    units
                        .get_by_handle(unit)
                        .and_then(|u| u.complex.mCitizenBuildQueue.iter().position(|&t| t == target))
                        .map_or(-1, |i| i as i64)
                }
            }
        }));
    }
    let v = match op {
        EE_UNITS_CUM_QUEUE_UNCAPTURED => {
            crate::units::cu_cargo::queue_research(
                &mut crate::units::cu_body::game::Game::default(),
                unit,
                b as i32 as i64,
                c != 0,
            );
            0
        }
        EE_UNITS_CUM_STATS_SCALE => {
            f[0] = rec::with_unit_stats(unit, |s| s.mScale).unwrap_or(0.0);
            0
        }
        EE_UNITS_CU_TRANSFORMATION_COPY => {
            // SAFETY: Init passes its placement and a writable matrix for this call.
            unsafe { *pm::<[[f32; 4]; 4]>(b as u64) = *pc::<[[f32; 4]; 4]>(a) };
            0
        }
        _ => return None,
    };
    Some(v)
}

pub(super) use crate::units::eu_more::record::UnitEdit;
/// Resolve a player slot before invoking any game callback.
fn player_slot_handle(w: &crate::World, index: usize) -> u64 {
    crate::ids::PlayerId::from_index(index).and_then(|id| w.player(id)).map_or(0, |p| p.as_handle())
}

/// Unit helper reads and writes over unit IDs and object handles.
pub(crate) fn uh_view(op: i32, a: u64, b: u64, _c: i64, _d: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::goal_spec::resolve;
    use crate::units::uh_body::*;
    // `ComplexOf(a)` / `UnitOf(a)` (the registry's unit of the id a), the object b
    let id_h = || resolve(a as u32);
    let o = U(b);
    let v = match op {
        EE_UNITS_UH_MAP_TILE => map_tile(_c, _d),
        EE_UNITS_UH_TILE_HEIGHT => {
            f[0] = rec::with_tile_mut(b, |t| t.height()).unwrap_or(0.0);
            0
        }
        EE_UNITS_UH_TILE_X => rec::with_unit(id_h(), |u| long(u.rts.mTileX)).unwrap_or(0),
        EE_UNITS_UH_TILE_Y => rec::with_unit(id_h(), |u| long(u.rts.mTileY)).unwrap_or(0),
        EE_UNITS_UH_OBJECT_ID => rec::with_unit(b, |u| i64::from(low32(u.rts.mUnitID))).unwrap_or(0),
        EE_UNITS_UH_SET_SHIFT_QUEUED => {
            UnitEdit::QueueShiftBuild.apply(id_h());
            0
        }
        EE_UNITS_UH_PLAYER_ID => rec::with_player(a, |p| ulong(p.rts().get().mPlayerID)).unwrap_or(0),
        EE_UNITS_UH_UNIT_TYPE_OF => rec::with_unit_class(b, |_, c| ulong(c.fields.mUnitType)).unwrap_or(0),
        EE_UNITS_UH_COMPLEX_OF_UNIT => rec::complex_handle(b) as i64,
        EE_UNITS_UH_COMPLEX => id_h() as i64,
        EE_UNITS_UH_MAX_VELOCITY => {
            f[0] = rec::with_read(|t| Some(rec::unit_view(t, id_h())?.stats()?.fields().get().mMaxVelocity))
                .unwrap_or(0.0);
            0
        }
        EE_UNITS_UH_GOAL_STATE => {
            rec::with_unit(id_h(), |u| u.complex.mGoalState.map_or(0, GoalId::to_raw) as i64).unwrap_or(0)
        }
        EE_UNITS_UH_GOAL_KIND => i64::from(crate::units::goal_obj::goal_kind_at(b as usize)),
        EE_UNITS_UH_HAS_TILE_NODE => i64::from(o.tile_node() != 0),
        EE_UNITS_UH_STATS_CREATION_SOUND => {
            rec::with_read(|t| Some(rec::unit_view(t, b)?.stats()?.links().mCreationSound.raw() as i64)).unwrap_or(0)
        }
        EE_UNITS_UH_CAN_GARRISON => rec::with_unit_class(id_h(), |_, c| i64::from(c.fields.mCanGarrison)).unwrap_or(0),
        // units round 22 (was the C++ host's, with its sUhPower): the Bundeswehr power's technology is node b's
        // first prerequisite
        EE_UNITS_UH_NODE_BUNDESWEHR => {
            let bundeswehr = crate::tech_consts::EECivPowerID::kCivPowerBundeswehr as i32;
            let t = crate::world::WorldRead::begin();
            let first =
                crate::world::tech_view::NodeView::of(&t, b).and_then(|n| n.data()).map(|d| d.mPrerequisite1 as i64);
            i64::from(crate::tech::civ::with_tables(|t| {
                t.power(bundeswehr).is_some_and(|p| first == Some(i64::from(p.mTechnology)))
            }))
        }
        EE_UNITS_UH_CURRENT_PLAYER_ID => rec::with_read(|t| {
            crate::world::WorldView::global(t)?.current_player().map(|p| ulong(p.rts().get().mPlayerID))
        })?,
        _ => return None,
    };
    Some(v)
}

/// `gWorld.GetCurrentPlayer()` (None for an index outside the 17 slots, which the C++ read past)
pub(crate) fn current_player() -> Option<u64> {
    crate::units::goal_obj::with_world_read(|t| {
        crate::world::WorldView::global(t).and_then(|w| w.current_player()).map(|p| p.handle())
    })
}

/// The answer of the AI step's statement `op` (ai.rs's statements; the calls: EEUnitAI.cpp) when it is a plain
/// record read or store (None: the game's host answers it).
pub(crate) fn ai_view(op: i32, unit: u64, a: u64, b: i64) -> Option<i64> {
    use crate::units::ai::*;
    let u = U(unit);
    let v = match op {
        // units round 15 (fork D): the statements that were one Rust call
        EE_UNITS_AI_H_DROP_FINISHED_GOALS => {
            goals::ee_units_unit_drop_finished_goals(unit, false);
            0
        }
        EE_UNITS_AI_H_UPDATE_CAMOUFLAGE => {
            crate::units::cu_misc::update_camouflage(
                &mut crate::units::cu_body::game::Game::default(),
                unit,
                b as i32 as i64,
            );
            0
        }
        EE_UNITS_AI_H_COMMAND_TYPE => u.command_type(),
        EE_UNITS_AI_H_NEXT_TRIGGER_TIME => ulong(with_unit(unit, |x| x.complex.mNextTriggerTime).unwrap_or(0)),
        EE_UNITS_AI_H_GOAL_KIND => u.goal_kind().map_or(-1, i64::from),
        EE_UNITS_AI_H_COMMAND => {
            with_unit(unit, |x| crate::ids::ActionHandle::opt_raw(x.complex.mCommand) as i64).unwrap_or(0)
        }
        EE_UNITS_AI_H_HAS_GOAL => i64::from(with_unit(unit, |x| x.complex.mGoalState.is_some()).unwrap_or(false)),
        EE_UNITS_AI_H_ACTION_TYPE => i64::from(crate::units::script::action_kind(a).unwrap_or(0)),
        EE_UNITS_AI_H_SET_COMMAND => {
            UnitEdit::Command(a).apply(unit);
            0
        }
        EE_UNITS_AI_H_SET_NEXT_TRIGGER_TIME => {
            UnitEdit::NextTriggerTime(b as u32).apply(unit);
            0
        }
        EE_UNITS_AI_H_UNIT_ID => ulong(with_unit(unit, |x| x.rts.mUnitID).unwrap_or(0)),
        EE_UNITS_AI_H_IS_CITIZEN => i64::from(with_unit(unit, |x| x.complex.mIsCitizen).unwrap_or(false)),
        EE_UNITS_AI_H_GAME_TIME => game_time(),
        _ => return None,
    };
    Some(v)
}

/// The answer of the cloaking utilities' statement `op` (uu_cloak.rs's statements) when it is a plain record read or
/// store (None: a world call, the sight host's: EEComplexUnit.cpp). Units round 14: EECloakingUtilities.cpp is gone.
pub(crate) fn ck_view(op: i32, a: u64, c: i64, d: i64) -> Option<i64> {
    use crate::units::uu_cloak::*;
    let o = U(a);
    let v = match op {
        EE_UNITS_CK_COMMAND_TYPE => o.command_type(),
        EE_UNITS_CK_TERRAIN
        | EE_UNITS_CK_IS_EDGE
        | EE_UNITS_CK_ROT_FRACTION
        | EE_UNITS_CK_HAS_ROTTING_TIME
        | EE_UNITS_CK_CURRENT_PLAYER
        | EE_UNITS_CK_ENEMY_OF_VIEWER
        | EE_UNITS_CK_OBSERVER => {
            return crate::world::game_hooks::with_world(|w| {
                if op == EE_UNITS_CK_TERRAIN {
                    let tile = w.map().and_then(|m| m.tile(i64::from(c as u32), i64::from(d as u32)));
                    return Some(tile.map_or(-1, |t| i64::from(t.terrain_type())));
                }
                if op == EE_UNITS_CK_IS_EDGE {
                    let r = &w.map()?.rts;
                    let (x, y) = (c as i32, d as i32);
                    return Some(i64::from(
                        x.wrapping_add(y) == r.mL195608
                            || y.wrapping_sub(x) == r.mL195610
                            || x.wrapping_add(y) == r.mL19560C
                            || x.wrapping_sub(y) == r.mL195610,
                    ));
                }
                if matches!(op, EE_UNITS_CK_ROT_FRACTION | EE_UNITS_CK_HAS_ROTTING_TIME) {
                    let Some(u) = rec::unit_in(w, a) else { return Some(0) };
                    let Some(cls) = u.unit.mUnitClass.and_then(|id| w.class(id)) else { return Some(0) };
                    let time = cls.fields.mRottingTime;
                    if op == EE_UNITS_CK_HAS_ROTTING_TIME {
                        return Some(i64::from(time != 0));
                    }
                    return Some(
                        u.unit
                            .mComplexUnit
                            .and_then(|id| w.units().get(id))
                            .map_or(0, |cx| bits(cx.complex.mRottingAwayTime as f32 / time as f32)),
                    );
                }
                let viewer = crate::world::WorldView::from_world(w)?.current_player()?.handle();
                Some(match op {
                    EE_UNITS_CK_CURRENT_PLAYER => viewer as i64,
                    EE_UNITS_CK_ENEMY_OF_VIEWER => Query::StanceToward(viewer).get(w, a),
                    _ => w
                        .player_id_of_addr(viewer as usize)
                        .and_then(|id| w.player(id))
                        .map_or(0, |p| i64::from(p.rts.mObserverMode)),
                })
            });
        }
        EE_UNITS_CK_IS_CLOAKABLE => with_unit(a, |u| i64::from(u.complex.mIsCloakable)).unwrap_or(0),
        EE_UNITS_CK_IS_CLOAKED => with_unit(a, |u| i64::from(u.complex.mIsCloaked)).unwrap_or(0),
        EE_UNITS_CK_OPACITY => with_unit(a, |u| bits(u.complex.mOpacity)).unwrap_or(0),
        EE_UNITS_CK_PLAYER => o.player() as i64,
        EE_UNITS_CK_CLOAKED => with_unit(a, |u| long(u.complex.mCloaked as i32)).unwrap_or(0),
        EE_UNITS_CK_CLEAR_CLOAKED | EE_UNITS_CK_KEEP_CLOAK | EE_UNITS_CK_SET_PLANET => {
            with_unit_mut(a, |u| match op {
                EE_UNITS_CK_CLEAR_CLOAKED => u.complex.mCloaked = 0,
                EE_UNITS_CK_KEEP_CLOAK => u.complex.mCloaked = c as u32,
                _ => u.complex.mPlanetID = c as u16,
            });
            0
        }
        EE_UNITS_CK_IS_LAND => i64::from(crate::astar::continent_grid::is_land(c as i32)),
        EE_UNITS_CK_FIRST_UNIT => crate::world::game_hooks::world_units_first() as i64,
        EE_UNITS_CK_NEXT_UNIT => rec::tile_node_links(o.tile_node()).0 as i64,
        EE_UNITS_CK_TILE_X => with_unit(a, |u| long(u.rts.mTileX)).unwrap_or(0),
        EE_UNITS_CK_TILE_Y => with_unit(a, |u| long(u.rts.mTileY)).unwrap_or(0),
        EE_UNITS_CK_COMPLEX_OF => o.complex().0 as i64,
        EE_UNITS_CK_DOMAINS => rec::with_unit_class(a, |_, cls| i64::from(cls.fields.mDomains)).unwrap_or(0),
        EE_UNITS_CK_UNIT_TYPE => rec::with_unit_class(a, |_, cls| ulong(cls.fields.mUnitType)).unwrap_or(0),
        _ => return None,
    };
    Some(v)
}

/// The answer of the store host's statement `op` (us_check.rs's and us_fill.rs's statements; units round 14: every
/// statement, the C++ host EEUnitStore.cpp deleted; None: an unknown op, 0).
pub(crate) fn us_view(
    op: i32,
    a: u64,
    b: i64,
    c: u64,
    out: Option<&mut crate::units::store::EeUnitRecord>,
) -> Option<i64> {
    use crate::units::us_check::*;
    use crate::units::us_fill::*;
    let o = U(a);
    let v = match op {
        EE_UNITS_US_FILL => {
            crate::units::us_fill::game::ee_units_store_fill(out.expect("EE_UNITS_US_FILL record"), a, b as u32, c);
            0
        }
        EE_UNITS_US_CHAIN_FIRST => crate::world::game_hooks::world_units_first() as i64,
        // `mTileNode->mNext` (an `RTSUnitLink`: `mNext`, then `mPrev`)
        EE_UNITS_US_CHAIN_NEXT
        | EE_UNITS_US_NEXT_UNIT
        | EE_UNITS_US_F_ON_MAP
        | EE_UNITS_US_TICK
        | EE_UNITS_US_PLAYER
        | EE_UNITS_US_UNIT_PLAYER
        | EE_UNITS_US_B_RAW_PLAYER => {
            return crate::world::game_hooks::with_world(|w| {
                if op == EE_UNITS_US_TICK {
                    return Some(
                        crate::world::WorldView::from_world(w)
                            .and_then(|v| v.physics())
                            .map_or(0, |p| ulong(p.get().mNumTicksDone)),
                    );
                }
                if op == EE_UNITS_US_PLAYER {
                    let index = usize::try_from(b).ok().filter(|&i| i < 17)?;
                    return Some(player_slot_handle(w, index) as i64);
                }
                let units = w.units();
                let Some(u) = units.get_by_handle(a) else { return Some(0) };
                Some(match op {
                    EE_UNITS_US_NEXT_UNIT => units.handle_of_opt(u.rts.mNext) as i64,
                    EE_UNITS_US_UNIT_PLAYER if u.rts.mObjectKind.mValue < crate::units::kinds::EE_OBJECT_UNIT => 0,
                    EE_UNITS_US_B_RAW_PLAYER | EE_UNITS_US_UNIT_PLAYER => {
                        rec::player_handle_in(w, u.rts.mPlayer) as i64
                    }
                    _ => {
                        let node = crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode);
                        let link = crate::ids::UnitId::from_raw(node).and_then(|id| units.get(id)?.tile_node);
                        if op == EE_UNITS_US_CHAIN_NEXT {
                            link.map_or(0, |l| l.next as i64)
                        } else {
                            i64::from(link.is_some_and(|l| l.prev != 0))
                        }
                    }
                })
            });
        }
        EE_UNITS_US_CHECKSUM => {
            // the virtual `GetChecksum`: `EEUnit`'s returns 0, `EEComplexUnit`'s is the cu body's
            if o.object_kind() >= crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
                i64::from(crate::units::cu_life::get_checksum(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    b as u32,
                ) as i32 as u32)
            } else {
                0
            }
        }
        EE_UNITS_US_ORDER_COUNT => crate::app::active_ffi::ee_app_active_list(0, &mut []) as i64,
        EE_UNITS_US_ORDER_ID => i64::from(crate::app::active_ffi::ee_app_active_at(0, b as usize)),
        EE_UNITS_US_EXIT => std::process::exit(3),
        EE_UNITS_US_B_IN_STORE => i64::from(with_unit(a, |u| u.rts.mInUnitStore).unwrap_or(false)),
        EE_UNITS_US_B_SET_IN_STORE | EE_UNITS_US_F_FIELDS => with_unit_mut(a, |u| match op {
            EE_UNITS_US_B_SET_IN_STORE => {
                u.rts.mInUnitStore = b != 0;
                0
            }
            _ => match b {
                0 => std::ptr::addr_of_mut!(u.rts) as i64,
                1 => std::ptr::addr_of_mut!(u.unit) as i64,
                _ => std::ptr::addr_of_mut!(u.complex) as i64,
            },
        })
        .unwrap_or(0),
        EE_UNITS_US_PLAYER_ID => crate::units::player::with_player(a, |pl| ulong(pl.rts.mPlayerID)).unwrap_or(0),
        EE_UNITS_US_PLAYER_RTS => a as i64,
        EE_UNITS_US_FIRST_UNIT => {
            crate::units::player::with_player(a, |pl| pl.objects.mFirstUnit.raw() as i64).unwrap_or(0)
        }
        EE_UNITS_US_UNIT_ID => with_unit(a, |u| i64::from(low32(u.rts.mUnitID))).unwrap_or(0),
        EE_UNITS_US_F_OBJECT_KIND => i64::from(o.object_kind()),
        EE_UNITS_US_F_STATS => with_unit(a, |u| crate::ids::StatsHandle::opt_raw(u.unit.mStats) as i64).unwrap_or(0),
        EE_UNITS_US_F_LOCATION => bits(o.location(match b {
            0 => 0,
            1 => 1,
            _ => 2,
        })),
        EE_UNITS_US_B_ENEMY => {
            crate::units::player::with_player(a, |pl| pl.saved.mEnemies.get(b as usize).map(|&v| i64::from(low32(v))))
                .flatten()?
        }
        _ => return None,
    };
    Some(v)
}

/// `mGoalQueues[queue].mGoals[index]` of a unit (None past the queues; 0 past the goals)
fn goal_at(unit: u64, queue: i64, index: usize) -> Option<u64> {
    goals::with_queue(unit, queue as usize, |q| q.goal(index).unwrap_or(0))
}

/// The answer of `ee_units_wp_host`'s statement `op` (EEComplexUnit.cpp; waypoints.rs's and the path manager's
/// statements on the unit's goals) when the goal queues answer it (None: the game's host answers it).
pub(crate) fn wp_view(op: i32, unit: u64) -> Option<i64> {
    use crate::units::waypoints::*;
    Some(match op {
        EE_UNITS_WP_QUEUE_LENGTH => goals::queue_len(unit, 0)? as i64,
        EE_UNITS_WP_QUEUE_BACK => goals::with_queue(unit, 0, |q| q.goal(q.len().wrapping_sub(1)).unwrap_or(0))? as i64,
        EE_UNITS_WP_REFRESH_GOALS => {
            goals::refresh_goals(unit);
            0
        }
        EE_UNITS_WP_REFRESH_ACTIVE_GOAL => {
            goals::refresh_active_goal(unit);
            0
        }
        // units round 18: the bounded path tiles are a Rust-owned array of the unit's record
        EE_UNITS_WP_CLEAR_BOUNDED => {
            UnitEdit::ClearBoundedPath.apply(unit);
            0
        }
        _ => return None,
    })
}

fn traffic_for(unit: u64) -> Option<crate::ids::AtcId> {
    let kind = rec::with_unit_class(unit, |_, cls| long(cls.fields.mAirTrafficType)).unwrap_or(0);
    player_atc(U(unit).player(), kind)
}
impl crate::units::uai_cond::UaiHost for crate::units::cls_host::ClsGame {
    fn behavior(&mut self, unit: u64) -> ee_data::tables::EeDataUnitBehaviorFields {
        let id = crate::units::rec::with_unit(unit, |u| u.complex.mBehavior).flatten();
        crate::world::unit_fields::behavior_fields(id).unwrap_or_default()
    }
    fn conversion(&mut self, priest: u64, target: u64) -> (bool, Option<bool>) {
        crate::units::ucp_people::game::conversion(priest, target)
    }

    fn uai_location(&mut self, unit: u64) -> [f32; 3] {
        crate::units::cls_condition::CondHost::location(self, unit)
    }
    fn goal_kind(&mut self, goal: u64) -> i64 {
        i64::from(crate::units::goal_obj::goal_kind_at(goal as usize))
    }
    fn goal_forced_move(&mut self, goal: u64) -> bool {
        crate::units::goal_calls::ee_units_location_goal_of(goal).forced_move
    }
    fn goal_b1c(&mut self, goal: u64) -> bool {
        crate::units::goal_obj::goal_b1c(goal)
    }
    fn search_timer(&mut self, unit: u64) -> i64 {
        long(with_unit(unit, |u| u.complex.mTargetSearchTimer).unwrap_or(0))
    }
    fn contact_heading(&mut self, unit: u64) -> f32 {
        with_unit(unit, |u| u.complex.mInitialContactHeading).unwrap_or(0.0)
    }
    fn contact_location(&mut self, unit: u64) -> [f32; 3] {
        let loc = with_unit(unit, |u| u.complex.mInitialContactLocation).unwrap_or_default();
        [loc.x, loc.y, loc.z]
    }
    fn find_target_near(&mut self, unit: u64, x: i64, y: i64, radius: f32) -> u64 {
        crate::units::uu_body::find_target_near(&mut crate::units::uu_body::game::host(), unit, x, y, radius) as u64
    }
    fn find_nearby_target(&mut self, unit: u64) -> u64 {
        crate::units::uu_body::find_nearby_target(&mut crate::units::uu_body::game::host(), unit) as u64
    }
    fn goal_state(&mut self, unit: u64) -> u64 {
        with_unit(unit, |u| u.complex.mGoalState.map_or(0, GoalId::to_raw)).unwrap_or(0)
    }
    fn obstacle_state(&mut self, unit: u64) -> crate::units::uai_cond::ObstacleState {
        use crate::units::uai_cond::ObstacleState;
        with_unit(unit, |u| {
            if u.complex.mBlockingUnit.is_some() {
                ObstacleState::Blocked
            } else {
                ObstacleState::Waiting { goal: u.complex.mActiveGoal.map_or(0, GoalId::to_raw) }
            }
        })
        .unwrap_or(ObstacleState::Waiting { goal: 0 })
    }
    fn is_land_building(&mut self, target: u64) -> i64 {
        crate::units::cu_fwd_view::class_test(
            crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING,
            crate::units::uai_fwd_view::class_of(target),
        )
    }
    fn attack_of(&mut self, target: u64) -> f32 {
        rec::with_unit_stats(target, |s| s.mAttack).unwrap_or(0.0)
    }
    fn category(&mut self, unit: u64) -> i64 {
        ulong(rec::with_unit_class(unit, |_, cls| cls.fields.mCategory).unwrap_or(0))
    }
    fn as_complex(&mut self, target: u64) -> u64 {
        if target != 0 && U(target).object_kind() == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
            target
        } else {
            0
        }
    }
    fn new_attack(&mut self, unit: u64, target: u64) -> u64 {
        crate::units::uai_fwd_view::new_attack(unit, target, false) as u64
    }
    fn set_goal(&mut self, unit: u64, goal: u64, keep: bool) {
        crate::units::goals::ee_units_unit_set_goal(unit, goal, keep, 0);
    }
    fn notice_foreign(&mut self, unit: u64, target: u64) {
        crate::units::uai_fwd_view::notice_foreign(crate::units::cu_fwd_view::owner(unit), target);
    }
    fn restart_search(&mut self, unit: u64) {
        crate::world::game_hooks::with_world_mut(|w| {
            let interval = rec::unit_in(w, unit)
                .and_then(|u| w.class(u.unit.mUnitClass?))
                .map_or(0, |cls| cls.fields.mTargetSearchInterval);
            if let Some(u) = rec::unit_mut_in(w, unit) {
                u.complex.mTargetSearchTimer = interval;
            }
        });
    }
    fn find_drop(&mut self, unit: u64, point: &mut [f32; 3]) -> i64 {
        crate::combat::cg_query::ee_units_cgq_find_drop_location(unit, 0, point) as i64
    }
    fn has_computer(&mut self, unit: u64) -> bool {
        Query::HasComputer.live(unit) != 0
    }
    fn has_human(&mut self, unit: u64) -> bool {
        Query::HasHuman.live(unit) != 0
    }
    fn disabled(&mut self, target: u64) -> bool {
        Query::ComplexDisabled.live(target) != 0
    }
    fn protected(&mut self, target: u64) -> bool {
        Query::ComplexProtected.live(target) != 0
    }
    fn same_player(&mut self, unit: u64, target: u64) -> bool {
        Query::SamePlayer(target).live(unit) != 0
    }
    fn stance(&mut self, unit: u64, target: u64) -> i64 {
        Query::Stance(target).live(unit)
    }
    fn cp_response_range(&mut self, unit: u64) -> Option<f32> {
        crate::units::host_fwd::with_world_unit(unit, |world, u| {
            let owner = world.player_handle(u.rts.mPlayer?);
            Some(world.player_by_handle(owner)?.computer()?.fields.mMaxAttackResponseRange)
        })
        .flatten()
    }
    fn default_response_range(&mut self) -> f32 {
        ee_data::tables::cp_behavior(48).mFloatValue
    }
    fn valid_tile(&mut self, x: i64, y: i64) -> bool {
        rec::MapSource::terrain(0).read(|m| m.terrain.is_valid_tile(x as u32, y as u32)).unwrap_or(false)
    }
    fn space_tile(&mut self, x: i64, y: i64) -> i64 {
        i64::from(
            rec::with_published_map(|m| {
                m.tile(x as i32 as i64, y as i32 as i64).is_some_and(|t| t.terrain_type() == 12)
            })
            .unwrap_or(false),
        )
    }
    fn stray(&mut self, unit: u64) -> i64 {
        let Some((m, tx, ty, height)) =
            with_unit(unit, |u| (u.physical_model.location.m, u.rts.mTileX, u.rts.mTileY, u.complex.mHeight))
        else {
            return 0;
        };
        let pt = ee_base::math::types::Ge3DPoint { x: tx as f32 + 0.5, y: ty as f32 + 0.5, z: height };
        let dist = ee_base::math::types::GeTransformation { m }.distance_to_point(pt);
        let max = f32::from_bits(crate::units::host_fwd::world_float(
            ee_data::world_constants::EEWorldConstant::kWorldTileStrayDistance as u32,
            false,
        ) as u32);
        i64::from(dist > max)
    }
    fn random(&mut self, low: f32, high: f32) -> f32 {
        crate::units::uc_view::physics_generate() * (high - low) + low
    }
    fn motion(&mut self, unit: u64) -> crate::units::uai_cond::Motion {
        rec::with_unit_and_class(unit, |_, u, cls| crate::units::uai_cond::Motion {
            melee: cls.is_some_and(|c| c.fields.mIsMelee),
            category: cls.map_or(0, |c| ulong(c.fields.mCategory)),
            velocity: u.complex.mVelocity,
            collisions: u.complex.mCollisionResolutionCount,
        })
        .unwrap_or_default()
    }
    fn clear_collision_count(&mut self, unit: u64) {
        UnitEdit::ClearCollisionCount.apply(unit);
    }
    fn herd(&mut self, unit: u64) -> u64 {
        with_unit(unit, |u| crate::ids::HerdHandle::opt_raw(u.complex.mHerd) as u64).unwrap_or(0)
    }
    fn herd_group_attack(&mut self, herd: u64) -> bool {
        crate::units::uai_fwd_view::herd_animal_fields(herd).mHasGroupAttack
    }
    fn herd_parental(&mut self, herd: u64) -> bool {
        crate::units::uai_fwd_view::herd_animal_fields(herd).mHasParentalVengeance
    }
    fn herd_group_flee(&mut self, herd: u64) -> bool {
        crate::units::uai_fwd_view::herd_animal_fields(herd).mHasGroupFlee
    }
    fn ground_point(&mut self, point: [f32; 3]) -> f32 {
        crate::terrain::ground::project(0, point)[2]
    }
    fn citizen_queue_size(&mut self, unit: u64) -> i64 {
        with_unit(unit, |u| u.complex.mCitizenBuildQueue.len() as i64).unwrap_or(0)
    }
    fn pop_build_target(&mut self, unit: u64) -> u64 {
        crate::units::cu_world::pop_build_target(&mut crate::units::cu_body::game::Game::default(), unit) as u64
    }
    fn new_build_repair(&mut self, unit: u64, site: u64) -> u64 {
        crate::units::goal_calls::build(true, crate::units::cu_fwd_view::owner(unit), site)
    }
    fn start_action(&mut self, unit: u64, action: i64) {
        crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), unit, action);
    }
    fn attack_goal(&mut self, unit: u64) -> u64 {
        U(unit)
            .goal_state()
            .filter(|(_, kind)| *kind == crate::combat::goal_dispatch::GOAL_ATTACK_UNIT)
            .map_or(0, |(goal, _)| goal)
    }
    fn attack_target(&mut self, goal: u64) -> u64 {
        crate::combat::goal_attack::ee_combat_attack_of(goal).target
    }
    fn on_map(&mut self, target: u64) -> bool {
        U(target).tile_node() != 0
    }
    fn convert_attack(&mut self, goal: u64) -> bool {
        crate::combat::goal_attack::ee_combat_attack_of(goal).convert != 0
    }
    fn select_to_release(&mut self, unit: u64, class: u64) -> i64 {
        i64::from(crate::units::ucn_noted::ee_units_ucn_select_to_release(class, unit))
    }
    fn erupt_volcano(&mut self, unit: u64, class: u64) -> i64 {
        i64::from(i64::from(crate::units::uc_rest::game::erupt_volcano(class, unit)) != 0)
    }
    fn has_sunk(&mut self, unit: u64, class: u64) -> i64 {
        i64::from(
            crate::units::uck_dispatch::game::run_dispatch(
                crate::units::cls_dispatch::EE_UNITS_BODY_HAS_SUNK,
                (class, unit),
                (0, 0, 0),
                None,
            ) != 0,
        )
    }
    fn enemies_near(&mut self, unit: u64, class: u64) -> i64 {
        i64::from(crate::units::ucn_noted::ee_units_ucn_gate_near(class, unit, false))
    }
    fn passer_near(&mut self, unit: u64, class: u64) -> i64 {
        i64::from(crate::units::ucn_noted::ee_units_ucn_gate_near(class, unit, true))
    }
    fn traffic_queue_length(&mut self, unit: u64) -> i64 {
        traffic_for(unit).map_or(0, |c| atc::host_queue_length(c, p(unit)) as i64)
    }
    fn exiting_id(&mut self, unit: u64) -> i64 {
        long(with_unit(unit, |u| u.complex.mExitingUnitID).unwrap_or(0))
    }
    fn find_passenger(&mut self, unit: u64, id: i64) -> u64 {
        crate::units::uai_fwd_view::find_passenger(unit, id as u32) as u64
    }
    fn clearance(&mut self, cargo: u64) -> i64 {
        i64::from(with_unit(cargo, |u| u.complex.mIsClearanceGranted).unwrap_or(false))
    }
    fn set_exiting(&mut self, unit: u64, id: i64) {
        UnitEdit::ExitingUnit(id as i32).apply(unit);
    }
    fn world_unit(&mut self, id: i64) -> u64 {
        crate::world::game_hooks::world_unit(id as u32)
    }
    fn complex_of(&mut self, target: u64) -> u64 {
        U(target).complex().0
    }
    fn remove_plane(&mut self, unit: u64, plane: u64) {
        if let Some(c) = traffic_for(unit) {
            atc::host_remove_plane(c, p(unit), p(plane));
        }
    }
}

pub(crate) fn cond_host_view(op: i32, a: u64, b: u64) -> Option<i64> {
    use crate::units::cls_condition::*;
    Some(match op {
        EE_UNITS_COND_CONDITION_TARGET => {
            crate::units::cu_world::condition_target(&mut crate::units::cu_body::game::Game::default(), a) as i64
        }
        EE_UNITS_COND_IN_REACH => {
            let r = crate::units::u12a_small::game::ee_units_cu_tiny(
                EE_UNITS_CU_T_DO_IS_IN_REACH,
                a as usize as _,
                b as usize as _,
                0,
                0,
                0.0,
                0.0,
                0.0,
            );
            i64::from(r != 0)
        }
        EE_UNITS_COND_CAN_REACH => {
            let r = crate::units::cu_small::game::ee_units_cu_small(
                EE_UNITS_CU_S_DO_CAN_REACH_UNIT,
                a as usize as _,
                b as usize as _,
                0,
            );
            i64::from(r != 0)
        }
        _ => return None,
    })
}

/// The answer of `EEUnitSaveOperation`'s statement `op` (EEComplexDoppelganger.cpp; dop_save.rs's and dop_load.rs's
/// statements on the complex unit `unit`) when it is a plain record read or store or one Rust call (None: the game's
/// callback answers it).
pub(crate) fn save_view(
    unit: u64,
    op: i32,
    index: u32,
    io: &mut crate::units::unit_save::EeUnitsUnitSaveIo,
) -> Option<i32> {
    use crate::units::dop_records::SaveQuery;
    use crate::units::dop_save::*;
    let i = index as usize;
    let query = match op {
        EE_UNITS_DOPS_TURRET_ANGLE => SaveQuery::TurretAngle(i),
        EE_UNITS_DOPS_GOAL_QUEUE_COUNT => SaveQuery::GoalQueueCount,
        EE_UNITS_DOPS_HAS_HERD => SaveQuery::Herd,
        EE_UNITS_DOPS_CITIZEN_QUEUE_SIZE => SaveQuery::CitizenCount,
        EE_UNITS_DOPS_CITIZEN_VALID => SaveQuery::CitizenValid(i),
        EE_UNITS_DOPS_CITIZEN_ID => SaveQuery::CitizenId(i),
        EE_UNITS_DOPS_IGNORED_COUNT => SaveQuery::IgnoredCount,
        EE_UNITS_DOPS_IGNORED_TILE_X => SaveQuery::IgnoredTileX(i),
        EE_UNITS_DOPS_IGNORED_TILE_Y => SaveQuery::IgnoredTileY(i),
        EE_UNITS_DOPS_IGNORED_FROM_X => SaveQuery::IgnoredFromX(i),
        EE_UNITS_DOPS_IGNORED_FROM_Y => SaveQuery::IgnoredFromY(i),
        EE_UNITS_DOPS_IGNORED_UNIT_ID => SaveQuery::IgnoredUnitId(i),
        EE_UNITS_DOPS_IGNORED_TIME => SaveQuery::IgnoredTime(i),
        _ => return None,
    };
    crate::world::game_hooks::with_world(|world| query.read(world, unit, io));
    Some(0)
}

impl crate::units::cu_body::UnitProperties for crate::units::cu_body::game::Game {
    fn keep_strongest(&mut self, unit: u64) {
        use crate::units::cu_records::{Change, Field};
        let kept = crate::world::game_hooks::area_records().replace_affecting(unit);
        Change::Field(Field::ReplaceAffecting(kept)).commit(unit);
    }
    fn release_container(&mut self, unit: u64) {
        let target = crate::units::cu_records::Query::Container.live(unit) as u64;
        crate::units::cu_cargo::release_cargo(&mut crate::units::cu_body::game::Game::default(), target, unit);
    }
    fn held_clear_holder(&mut self, unit: u64, index: i64) {
        let target = crate::units::cu_records::Query::Held(index as usize).live(unit) as u64;
        crate::units::u12a_small::clear_holder(&mut crate::units::cu_body::game::Game::default(), target);
    }
    fn held_dereference(&mut self, unit: u64, index: i64) {
        let target = crate::units::cu_records::Query::Held(index as usize).live(unit) as u64;
        crate::units::cu_fwd_view::unit_dereference(target);
    }
    fn build_target_dereference(&mut self, unit: u64, index: i64) {
        let target = crate::units::cu_records::Query::BuildTarget(index as usize).live(unit) as u64;
        crate::units::cu_fwd_view::unit_dereference(target);
    }
    fn citizen_front_dereference(&mut self, unit: u64) {
        let target = crate::units::cu_records::Query::BuildTarget(0).live(unit) as u64;
        crate::units::cu_fwd_view::unit_dereference(target);
    }
    fn cargo_dereference_at(&mut self, unit: u64, index: i64) {
        let target = crate::units::cu_records::Query::Cargo(index as usize).live(unit) as u64;
        crate::units::cu_fwd_view::unit_dereference(target);
    }
    fn first_queue_len(&mut self, unit: u64) -> i64 {
        goals::queue_len(unit, 0).unwrap_or(0) as i64
    }
    fn queue_front_goal(&mut self, unit: u64, queue: i64) -> u64 {
        goal_at(unit, queue, 0).unwrap_or(0)
    }
    fn queue_goal_count(&mut self, unit: u64, queue: i64) -> i64 {
        goals::queue_len(unit, queue as usize).unwrap_or(0) as i64
    }
    fn unit_goal_count(&mut self, other: u64, queue: i64) -> i64 {
        goals::queue_len(other, queue as usize).unwrap_or(0) as i64
    }
    fn queue_goal_at(&mut self, unit: u64, slot: (i64, i64)) -> u64 {
        let (queue, index) = slot;
        goal_at(unit, queue, index as usize).unwrap_or(0)
    }
    fn unit_goal_at(&mut self, other: u64, slot: (i64, i64)) -> u64 {
        let (queue, index) = slot;
        goal_at(other, queue, index as usize).unwrap_or(0)
    }
    fn goal_changed(&mut self, unit: u64, goal: u64, slot: (i64, i64)) -> bool {
        let (queue, index) = slot;
        goals::with_queue(unit, queue as usize, |q| q.goal(index as usize) != Some(goal)).unwrap_or(false)
    }
    fn stats_area_template(&mut self, unit: u64, index: i64) -> i64 {
        rec::with_unit_stats(unit, |s| s.mAreaEffectTemplates.get(index as usize).copied())
            .flatten()
            .map(long)
            .unwrap_or(0)
    }
    fn model_start_frame(&mut self, graphic: u64, part: i64) -> i64 {
        rec::with_graphic_fields(graphic, |g| long(g.mStartFrames[part as usize] as i32)).unwrap_or(0)
    }
    fn model_last_frame(&mut self, graphic: u64, part: i64) -> i64 {
        rec::with_graphic_fields(graphic, |g| long(g.mLastFrames[part as usize] as i32)).unwrap_or(0)
    }
    fn model_sound1_frame(&mut self, graphic: u64, part: i64) -> i64 {
        rec::with_graphic_fields(graphic, |g| long(g.mSound1Frames[part as usize] as i32)).unwrap_or(0)
    }
    fn model_sound2_frame(&mut self, graphic: u64, part: i64) -> i64 {
        rec::with_graphic_fields(graphic, |g| long(g.mSound2Frames[part as usize] as i32)).unwrap_or(0)
    }
    fn graphic_start_frame(&mut self, graphic: u64, part: i64) -> i64 {
        rec::with_graphic_fields(graphic, |g| ulong(g.mStartFrames[part as usize])).unwrap_or(0)
    }
    fn graphic_frame_count(&mut self, graphic: u64, part: i64) -> i64 {
        rec::with_graphic_fields(graphic, |g| ulong(g.mFrameCounts[part as usize])).unwrap_or(0)
    }
    fn graphic_last_frame(&mut self, graphic: u64, part: i64) -> i64 {
        rec::with_graphic_fields(graphic, |g| ulong(g.mLastFrames[part as usize])).unwrap_or(0)
    }
    fn refund_total(&mut self, player: u64, index: i64) -> i64 {
        rec::with_player_ref(player, |p| p.saved.mInsuranceRefunds.get(index as usize).copied())
            .flatten()
            .map(long)
            .unwrap_or(0)
    }
    fn resource(&mut self, player: u64, index: i64) -> i64 {
        rec::with_player_ref(player, |p| p.saved.mResourceCaps.get(index as usize).copied())
            .flatten()
            .map(long)
            .unwrap_or(0)
    }
    fn set_refund_total(&mut self, player: u64, refund: (i64, i64)) {
        let (index, total) = refund;
        rec::with_player_mut(player, |p| {
            if let Some(slot) = p.saved.mInsuranceRefunds.get_mut(index as usize) {
                *slot = total as i32;
            }
        });
    }
    fn add_contact(&mut self, owner: u64, other: u64) {
        crate::units::cu_cargo::add_contact(&mut crate::units::cu_body::game::Game::default(), owner, other);
    }
    fn replace_cargo_with_this(&mut self, unit: u64, replacement: (u64, u64)) {
        let (container, other) = replacement;
        crate::units::cu_cargo::replace_cargo(
            &mut crate::units::cu_body::game::Game::default(),
            container,
            other,
            unit,
        );
    }
    fn unit_start_action(&mut self, other: u64, action: i64) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::default(),
            other,
            action as i32 as i64,
        );
    }
    fn part_atc_add_airport(&mut self, part: u64, controller: (i64, i64)) {
        let (player, traffic) = controller;
        if let Some(control) = player_atc(player as u64, traffic) {
            atc::host_add_airport(control, p(part));
        }
    }
    fn cargo_added(&mut self, unit: u64, cargo: u64, flag: bool) {
        crate::units::uck_dispatch::game::run_dispatch(
            crate::units::cls_dispatch::EE_UNITS_BODY_CARGO_ADDED,
            (rec::unit_class_handle(unit), unit),
            (cargo, i64::from(flag), 0),
            None,
        );
    }
    fn cargo_removed(&mut self, unit: u64, cargo: u64) {
        crate::units::uck_dispatch::game::run_dispatch(
            crate::units::cls_dispatch::EE_UNITS_BODY_CARGO_REMOVED,
            (rec::unit_class_handle(unit), unit),
            (cargo, 0, 0),
            None,
        );
    }
    fn cargo_unloaded(&mut self, unit: u64, cargo: u64) {
        crate::units::uck_dispatch::game::run_dispatch(
            crate::units::cls_dispatch::EE_UNITS_BODY_CARGO_UNLOADED,
            (rec::unit_class_handle(unit), unit),
            (cargo, 0, 0),
            None,
        );
    }
    fn map_tile(&mut self, x: i64, y: i64) -> u64 {
        map_tile(x, y) as u64
    }
    fn can_stand_on(&mut self, unit: u64, tile: (i64, i64)) -> bool {
        let (x, y) = tile;
        crate::units::uu_ffi::ee_units_uu_can_stand_on(x as i32, y as i32, unit) != 0
    }
    fn move_to_tile(&mut self, unit: u64, tile: (i64, i64)) {
        let (x, y) = tile;
        crate::units::eu_body::game::move_to(unit, (x as i32 as i64, y as i32 as i64), false);
    }
    fn move_to_update(&mut self, unit: u64, update: bool, tile: (i64, i64)) {
        let (x, y) = tile;
        crate::units::eu_body::game::move_to(unit, (x as i32 as i64, y as i32 as i64), update);
    }
    fn tile_destination(&mut self, x: i64, y: i64, dest: &mut [f32; 4]) {
        let tile = map_tile(x, y);
        if tile != 0 {
            dest[0] = x as i32 as f32;
            dest[1] = y as i32 as f32;
            dest[2] = rec::with_tile_mut(tile as u64, |t| t.height()).unwrap_or(0.0);
        }
    }
    fn move_to_location(&mut self, unit: u64, update: bool, point: [f32; 2]) {
        crate::units::cu_world::move_to_location(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            point[0],
            point[1],
            update,
        );
    }

    fn command_type(&mut self, unit: u64) -> i64 {
        U(unit).command_type()
    }
    fn unit_tile(&mut self, unit: u64) -> i64 {
        U(unit).tile() as i64
    }
    fn goal_queue_count(&mut self, unit: u64) -> i64 {
        goals::unit_queues(unit).len() as i64
    }
    fn hold_peer(&mut self, unit: u64, other: u64) {
        crate::units::cu_world::set_holder(&mut crate::units::cu_body::game::Game::default(), other, unit);
    }
    fn create_death_unit(&mut self, unit: u64) {
        crate::units::uc_body::create_death_unit(
            &mut crate::units::uc_body::game::Game::default(),
            rec::unit_class_handle(unit),
            unit,
        );
    }
    fn start_action(&mut self, unit: u64, action: i64) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            action as i32 as i64,
        );
    }
    fn play_effect(&mut self, unit: u64, technology: i64) {
        crate::units::cu_misc::play_effect(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            technology as i32 as i64,
        );
    }
    fn clear_goals(&mut self, unit: u64) {
        crate::units::cu_life::clear_goals(&mut crate::units::cu_body::game::Game::default(), unit, 0);
    }
    fn update_jit(&mut self, unit: u64) {
        crate::units::cu_cargo::update_jit(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn kill_cargo(&mut self, unit: u64) {
        crate::units::cu_cargo::kill_cargo(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn cancel_queued_production(&mut self, unit: u64) {
        crate::units::cu_cargo::cancel_queued_production(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn release_fire_effect(&mut self, unit: u64) {
        crate::units::cu_misc::release_fire_effect(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn release_conversion_effect(&mut self, unit: u64) {
        crate::units::cu_world::release_conversion_effect(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn update_camouflage(&mut self, unit: u64, action: i64) {
        crate::units::cu_misc::update_camouflage(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            action as i32 as i64,
        );
    }
    fn update_camouflage_command(&mut self, unit: u64) {
        crate::units::cu_misc::update_camouflage(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            U(unit).command_type() as i32 as i64,
        );
    }
    fn link_part_to(&mut self, unit: u64, part: u64) {
        crate::units::cu_misc::link_part(&mut crate::units::cu_body::game::Game::default(), unit, part);
    }
    fn add_build_target_unit(&mut self, unit: u64, target: u64) {
        crate::units::cu_cargo::add_build_target(&mut crate::units::cu_body::game::Game::default(), unit, target);
    }
    fn release_cargo(&mut self, unit: u64, cargo: u64) {
        crate::units::cu_cargo::release_cargo(&mut crate::units::cu_body::game::Game::default(), unit, cargo);
    }
    fn take_off_map(&mut self, _unit: u64, other: u64) {
        crate::units::cu_misc::take_off_map(&mut crate::units::cu_body::game::Game::default(), other);
    }
    fn set_animation_state(&mut self, unit: u64, animation: i64) {
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            animation as i32 as i64,
            -1,
            false,
        );
    }
    fn update_water_state_off(&mut self, unit: u64) {
        crate::units::cu_misc::update_water_state(&mut crate::units::cu_body::game::Game::default(), unit, false);
    }
    fn set_hit_points(&mut self, unit: u64, hit_points: i64) {
        crate::units::eu_body::game::set_hit_points(unit, hit_points as i32 as i64);
    }
    fn clear_gathered_resource(&mut self, unit: u64) {
        crate::units::cu_misc::set_gathered_resource(&mut crate::units::cu_body::game::Game::default(), unit, 0);
    }
    fn clear_goal_queue(&mut self, unit: u64, index: i64) {
        crate::units::cu_misc::clear_goal_queue(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            index as u32 as i64,
        );
    }
    fn pay_insurance(&mut self, unit: u64, amount: f32) {
        crate::units::cu_body::pay_insurance(&mut crate::units::cu_body::game::Game::default(), unit, amount);
    }
    fn copy_animation(&mut self, unit: u64, other: u64) {
        let anim = with_unit(other, |x| x.complex.mAnimation as i32 as i64).unwrap_or(0);
        crate::units::cu_body::set_animation(&mut crate::units::cu_body::game::Game::default(), unit, anim, -1, false);
    }
    fn clear_holder(&mut self, unit: u64) {
        crate::units::u12a_small::clear_holder(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn set_owner(&mut self, unit: u64, owner: u64) {
        crate::units::u12a_small::set_owner(&mut crate::units::cu_body::game::Game::default(), unit, owner);
    }
    fn release_heal_effect(&mut self, unit: u64) {
        crate::units::cu_small::release_heal_effect(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn release_sound(&mut self, unit: u64) {
        crate::units::cu_small::release_sound(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn copy_sound(&mut self, unit: u64, other: u64) {
        let sound = with_unit(other, |u| crate::ids::SoundInstanceHandle::opt_raw(u.complex.mSound)).unwrap_or(0);
        crate::units::cu_small::set_sound(&mut crate::units::cu_body::game::Game::default(), unit, sound as u64);
    }
    fn set_animation_frame(&mut self, unit: u64, frame: i64) {
        crate::units::cu_small::set_animation_frame(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            frame as u32 as i64,
        );
    }
    fn copy_animation_frame(&mut self, unit: u64, other: u64) {
        crate::units::cu_small::set_animation_frame(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            ulong(U(other).frame()),
        );
    }
    fn patrol_remove(&mut self, unit: u64) {
        let pg = with_unit(unit, |x| x.complex.mPatrolGroup.map_or(0, PatrolGroupId::to_raw)).unwrap_or(0);
        crate::units::patrol_group::game_remove(pg, unit);
    }
    fn patrol_dereference(&mut self, unit: u64) {
        let pg = with_unit(unit, |x| x.complex.mPatrolGroup.map_or(0, PatrolGroupId::to_raw)).unwrap_or(0);
        crate::units::patrol_group::game_dereference(pg);
    }

    fn atc_remove_airport(&mut self, unit: u64, traffic_type: i64) {
        if let Some(c) = player_atc(U(unit).player(), traffic_type) {
            atc::ee_units_atc_remove_airport(c, p(unit));
        }
    }
    fn atc_remove_cargo(&mut self, unit: u64, traffic_type: i64) {
        if let Some(c) = player_atc(U(unit).player(), traffic_type) {
            atc::host_remove_cargo_weight(c, p(unit));
        }
    }
    fn atc_add_airport(&mut self, unit: u64, traffic_type: i64) {
        if let Some(c) = player_atc(U(unit).player(), traffic_type) {
            atc::host_add_airport(c, p(unit));
        }
    }
    fn atc_clear_airport_queue(&mut self, unit: u64, queue: i64) {
        let kind = rec::with_unit_class(unit, |_, cls| long(cls.fields.mAirTrafficType)).unwrap_or(0);
        if let Some(c) = player_atc(U(unit).player(), kind) {
            atc::host_clear_airport_queue(c, p(unit), queue as u32 as i32);
        }
    }
    fn approach_attach(&mut self, unit: u64) {
        crate::units::uu_fill::game::ee_units_lf_attach_point(unit, &mut [0.0; 3]);
    }
    fn model_frame(&mut self, unit: u64) -> i64 {
        long(U(unit).frame() as i32)
    }
    fn unit_player(&mut self, unit: u64) -> u64 {
        U(unit).player()
    }
    fn has_player(&mut self, unit: u64) -> bool {
        U(unit).player() != 0
    }
    fn location_x(&mut self, unit: u64) -> f32 {
        U(unit).location(0)
    }
    fn location_y(&mut self, unit: u64) -> f32 {
        U(unit).location(1)
    }
    fn goal_kind_of(&mut self, _unit: u64, goal: u64) -> i64 {
        i64::from(crate::units::goal_obj::goal_kind_at(goal as usize))
    }
    fn goal_is_build(&mut self, unit: u64) -> bool {
        U(unit).goal_kind() == Some(CU_VIEW_GOAL_BUILD_REPAIR)
    }
    fn goal_kind(&mut self, unit: u64) -> i64 {
        i64::from(U(unit).goal_kind().unwrap_or(0))
    }
    fn behavior(&mut self, unit: u64) -> i64 {
        with_unit(unit, |x| crate::world::unit_fields::behavior_handle(x.complex.mBehavior) as i64).unwrap_or(0)
    }
    fn set_behavior(&mut self, unit: u64, behavior: u64) {
        let beh = crate::world::unit_fields::behavior_id_from_handle(behavior);
        with_unit_mut(unit, |x| x.complex.mBehavior = beh);
    }
    fn in_reach(&mut self, unit: u64, target: u64) -> bool {
        crate::combat::cg_query::cgq_in_reach(unit, target)
    }
    fn patrol_reference(&mut self, _unit: u64, group: u64) {
        crate::units::patrol_group::reference(group);
    }
    fn cloaked_enemy(&mut self, unit: u64) -> bool {
        let Some(player) = current_player() else { return false };
        crate::units::uu_ffi::ee_units_uu_cloaked_enemy(unit, player) != 0
    }
    fn not_current_player(&mut self, unit: u64) -> bool {
        let Some(player) = current_player() else { return false };
        player != U(unit).player()
    }
    fn current_player_handle(&mut self, _unit: u64) -> u64 {
        current_player().unwrap_or(0)
    }
    fn drop_path(&mut self, unit: u64) {
        crate::units::waypoints::ee_units_waypoints_drop(unit);
    }
    fn drop_finished_goals(&mut self, unit: u64) {
        goals::ee_units_unit_drop_finished_goals(unit, false);
    }
    fn unit_disabled_unprotected(&mut self, _unit: u64, carrier: u64) -> bool {
        disabled_unprotected(U(carrier))
    }
    fn is_transport(&mut self, unit: u64) -> bool {
        crate::units::uc_is::ee_units_uc_is(rec::unit_class_handle(unit), EE_UNITS_UC_IS_TRANSPORT)
    }
    fn is_air_base(&mut self, unit: u64) -> bool {
        crate::units::uc_is::ee_units_uc_is(rec::unit_class_handle(unit), EE_UNITS_UC_IS_AIR_BASE)
    }
    fn held_sort(&mut self, unit: u64) {
        rec::with_units_mut(|units| {
            let Some(id) = units.id_of_handle(unit) else { return };
            let Some(mut held) = units.get_mut(id).map(|x| std::mem::take(&mut x.complex.mHeldUnits)) else {
                return;
            };
            crate::units::msvc_sort::sort_by(&mut held, |x, y| {
                let gx = x.and_then(|i| units.get(i)).map_or(0.0, |u| u.complex.mGrowth);
                let gy = y.and_then(|i| units.get(i)).map_or(0.0, |u| u.complex.mGrowth);
                gx < gy
            });
            if let Some(x) = units.get_mut(id) {
                x.complex.mHeldUnits = held;
            }
        });
    }
    fn tile_terrain(&mut self, _unit: u64, tile: u64) -> i64 {
        rec::with_tile_mut(tile, |t| i64::from(t.terrain_type())).unwrap_or(0)
    }
    fn tile_level(&mut self, _unit: u64, tile: u64) -> i64 {
        rec::with_tile_mut(tile, |t| i64::from(t.ai_value())).unwrap_or(0)
    }
    fn complex_unit(&mut self, _unit: u64, other: u64) -> u64 {
        U(other).complex().0
    }
    fn game_time(&mut self, _unit: u64) -> i64 {
        game_time()
    }
    fn unit_goal_queue_count(&mut self, _unit: u64, other: u64) -> i64 {
        goals::unit_queues(other).len() as i64
    }
    fn queued_goal(&mut self, unit: u64, index: i64) -> i64 {
        goals::queued_goal(unit, index as u32 as usize) as i64
    }
    fn refresh_goals(&mut self, unit: u64) {
        goals::refresh_goals(unit);
    }
    fn refresh_active_goal(&mut self, unit: u64) {
        goals::refresh_active_goal(unit);
    }
}
