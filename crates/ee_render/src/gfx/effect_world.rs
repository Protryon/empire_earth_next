//! What the effects read of the simulation's World: the map's tiles and what the player sees of them, the walls and
//! gates an energy wall spans, the farm under a farm's crops, the goal a confirmation shows, a unit's damage. Every read
//! borrows the world that issued the operation, also while a game loads; none keeps a borrow.

use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;
use ee_sim::ids::{PlayerHandle, StatsHandle, UnitHandle, UnitId};
use ee_sim::units::dm_body;
use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_sim::units::uu_body::{foundation_graphic, unit_graphic};
use ee_sim::units::uu_cloak::Appearance;
use ee_sim::units::uu_ffi::{can_stand_on_in, farm_drop_sites_in, units_on_tile_in};
use ee_sim::world::unit::Units;
use ee_sim::world::{TileView, Unit, UnitView, WorldView};

use crate::gfx::effect_confirm::EeGfxConfirmGoal;
use crate::gfx::effect_glow::EeGfxGlowArea;
use crate::gfx::effect_obj::{EeGfxEffectAsk, EeGfxEffectTick, EffectRegionsId};
use crate::gfx::effect_reads::{terrain, EffectScope, Gobj, GraphicEffectId, TagKind};
use crate::gfx::effect_sprite::EeGfx2DPoint;
use crate::gfx::effect_state::EeGfxDamagedTick;

/// `kTerrainDeepWater`, `kTerrainShallowWater`.
const TERRAIN_DEEP_WATER: i64 = 1;
const TERRAIN_SHALLOW_WATER: i64 = 10;
/// `kUnitCategoryGate`.
const CATEGORY_GATE: u32 = 0x19;
/// `kUnitTypeWallSpace`, `kUnitTypeGateSpace`.
const TYPE_WALL_SPACE: u32 = ee_data::known::unit::B_WALL_SPACE as u32;
const TYPE_GATE_SPACE: u32 = ee_data::known::unit::B_GATE_SPACE as u32;
/// `kGoalLocation`, `kGoalUnloadTransport`.
const GOAL_LOCATION: i64 = 1;
const GOAL_UNLOAD_TRANSPORT: i64 = 8;

// ---- the clock

/// The clock, the viewer and the wind as they are now: for a new effect or a new queue pass (an update already has the
/// tick it was admitted with). An effect manager reads the clock of its own session's World, also while a staged game
/// loads; one that outlives its session has no time left.
pub(crate) fn tick(scope: EffectScope<'_>, world: &ee_sim::World) -> EeGfxEffectTick {
    if std::ptr::eq(&**world.shared.effect_resources(), scope.session) {
        shown(world.effect_tick(), world)
    } else {
        Default::default()
    }
}

/// `timing` with the World's viewer, wind and speed. The admitted timing and any projectile deadlines stay as they
/// are, also when a presentation callback changes the speed or advances another frame.
pub fn shown(timing: EeGfxEffectTick, world: &ee_sim::World) -> EeGfxEffectTick {
    let wind = world.world_record.mWindDirection;
    EeGfxEffectTick {
        viewer: world.world_record.mCurrentPlayer,
        world_speed: world.rts_record.mGameSpeed,
        wind: Ge3DPoint { x: wind.x, y: wind.y, z: wind.z },
        ..timing
    }
}

// ---- the map

/// The map's effect regions (none without a map).
pub(crate) fn regions(world: &ee_sim::World) -> Option<EffectRegionsId> {
    WorldView::from_world(world)?.map()?.as_map().effect_regions()
}

fn tile(world: &ee_sim::World, x: i32, y: i32) -> Option<TileView<'_>> {
    WorldView::from_world(world)?.map()?.tile(i64::from(x as u32), i64::from(y as u32))
}

/// Whether the tile is deep or shallow water (not off the map).
pub(crate) fn is_water(world: &ee_sim::World, x: i32, y: i32) -> bool {
    tile(world, x, y).is_some_and(|tile| matches!(tile.terrain_type(), TERRAIN_DEEP_WATER | TERRAIN_SHALLOW_WATER))
}

/// Whether a ripple stops at the tile: it lies below the water's level.
pub(crate) fn tile_blocked(world: &ee_sim::World, x: i32, y: i32) -> bool {
    tile(world, x, y).is_some_and(|tile| tile.height() < 0.0)
}

/// The ground under `at` when its tile is on the map.
pub(crate) fn ground_at(world: &ee_sim::World, at: &Ge3DPoint) -> Option<Ge3DPoint> {
    tile(world, um::floor(at.x) as i32, um::floor(at.y) as i32)?;
    Some(ground(world, at))
}

/// The ground under `at` (`gWorld.mMap->GetGroundPoint`).
pub(crate) fn ground(world: &ee_sim::World, at: &Ge3DPoint) -> Ge3DPoint {
    ee_sim::terrain::ground::ground_point(terrain(world), at)
}

/// [`ground_at`] as the 2D kinds take it.
pub(crate) fn sprite_ground(world: &ee_sim::World, at: Ge3DPoint) -> EeGfx2DPoint {
    ground_at(world, &at).map_or_else(EeGfx2DPoint::default, |point| EeGfx2DPoint { point, has: true })
}

/// Whether the current player sees the tile (none off the map, which even a free camera does not show).
pub(crate) fn tile_seen([x, y]: [i64; 2], world: &ee_sim::World) -> Option<bool> {
    let view = WorldView::from_world(world)?;
    let tile = view.map()?.tile(i64::from(x as u32), i64::from(y as u32))?;
    let viewer = view.current_player()?;
    Some(viewer.sees_all() || tile.visibility(viewer.id() as usize) > 1)
}

/// Which retained unit supplies the remembered silhouette on a hidden tile.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Silhouette {
    Unit(UnitHandle),
    ComplexUnit(UnitHandle),
}

/// Whether the current player remembers the unit on the tile.
pub(crate) fn doppelganger([x, y]: [i64; 2], source: Silhouette, world: &ee_sim::World) -> bool {
    let Some(view) = WorldView::from_world(world) else { return false };
    let Some(tile) = view.map().and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32))) else { return false };
    let source = match source {
        Silhouette::ComplexUnit(unit) => UnitView::from_world_handle(world, unit.raw_u64())
            .and_then(|u| u.complex_key_in(world))
            .map_or(0, UnitHandle::raw_u64),
        Silhouette::Unit(unit) => unit.raw_u64(),
    };
    dm_body::has_doppelganger_of(world, tile.handle(), source, view.current_player_index())
}

/// The glow's area: the visible terrain's bottom left and size, the unit's tile.
pub(crate) fn glow_area(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> EeGfxGlowArea {
    let window = terrain(world).visible_window();
    let (x, y) = window.origin;
    let (width, height) = window.size;
    let unit = unit_of(ask, world).expect("live unit");
    EeGfxGlowArea {
        x,
        y,
        width,
        height,
        rows: window.rows,
        tile_x: unit.rts.mTileX as i32,
        tile_y: unit.rts.mTileY as i32,
    }
}

// ---- the effect's unit

/// The effect's unit, by its handle.
fn unit_of<'w>(ask: &EeGfxEffectAsk, world: &'w ee_sim::World) -> Option<&'w Unit> {
    world.units().get_by_handle(ask.head().unit.handle()?.raw_u64())
}

/// The effect's unit, by the id it was retained under.
fn retained_unit<'w>(ask: &EeGfxEffectAsk, world: &'w ee_sim::World) -> Option<&'w Unit> {
    world.units().get(ask.head().unit.id()?)
}

/// The energy wall's posts on a gate: its two end parts (EEE3DEnergyWall::Place, 0xed784).
pub(crate) fn wall_gate_posts(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> Option<(Ge3DPoint, Ge3DPoint)> {
    gate_posts(unit_of(ask, world)?, world)
}

fn gate_posts(unit: &Unit, world: &ee_sim::World) -> Option<(Ge3DPoint, Ge3DPoint)> {
    let gate = world.units().get(unit.unit.mComplexUnit?)?;
    let class = world.class(gate.unit.mUnitClass?)?;
    if class.fields.mCategory != CATEGORY_GATE {
        return None;
    }
    let [left, right] = ee_sim::units::ucn_noted::gate_posts(world, class, gate).map(|post| {
        let [x, y, z] = ee_sim::units::unit_geom::position_of_in(world, post);
        Ge3DPoint { x, y, z }
    });
    Some((left, right))
}

/// The height of the last living, finished wall piece or gate side part of the wall's owner on a tile (0xee00c).
pub(crate) fn wall_piece(ask: &EeGfxEffectAsk, x: i32, y: i32, world: &ee_sim::World) -> Option<f32> {
    let units = world.units();
    let owner_of = |unit: &Unit| unit.rts.mPlayer.and_then(|id| world.player(id)).map(|p| p.raw_id());
    let wall = unit_of(ask, world).and_then(|u| u.unit.mComplexUnit).and_then(|id| units.get(id));
    let owner = wall.and_then(owner_of);
    let mut height = None;
    for handle in units_on_tile_in(world, [x, y]) {
        let Some(other) = units.get_by_handle(handle) else { continue };
        if other.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT
            || owner_of(other) != owner
            || other.unit.mHitPoints <= 0
            || other.complex.mIsFoundation
        {
            continue;
        }
        let Some(class) = other.unit.mUnitClass.and_then(|id| world.class(id)) else { continue };
        let kind = class.fields.mUnitType;
        if kind == TYPE_WALL_SPACE || (kind == TYPE_GATE_SPACE && is_gate_side_part(world, other)) {
            height = Some(other.physical_model.location.z());
        }
    }
    height
}

/// Whether the unit is a side part of its gate: the last part with one before it, or its middle part (second to last
/// with one before it).
fn is_gate_side_part(world: &ee_sim::World, gate: &Unit) -> bool {
    let part = &gate.complex;
    part.mPreviousPart.is_some()
        && part
            .mNextPart
            .is_none_or(|next| world.units().get(next).expect("live gate next").complex.mNextPart.is_none())
}

// ---- the farm

/// The tile of the farm's first drop site (none without one).
pub(crate) fn farm_drop_site(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> Option<(i32, i32)> {
    let units = world.units();
    let farm = units.handle_of(unit_of(ask, world)?.unit.mComplexUnit?)?;
    let sites = farm_drop_sites_in(world, UnitHandle::from_u64(farm));
    let first = units.get_by_handle(*sites.first()?)?;
    let site = units.get(first.unit.mComplexUnit?)?;
    Some((site.rts.mTileX, site.rts.mTileY))
}

/// The farm unit's crop variant stored (`mCloaked`).
pub(crate) fn farm_set_variant(ask: &EeGfxEffectAsk, variant: i32, world: &mut ee_sim::World) {
    let complex = retained_unit(ask, world).and_then(|unit| unit.unit.mComplexUnit).expect("live farm");
    world.units_mut().get_mut(complex).expect("live complex unit").complex.mCloaked = variant as u32;
}

/// Whether any player remembers the farm on its tile.
pub(crate) fn farm_doppelganger_any(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> bool {
    let Some(unit) = retained_unit(ask, world) else { return false };
    let Some(tile) = unit.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos)) else { return false };
    dm_body::has_doppelganger(world, tile.as_handle(), unit.as_handle())
}

/// Whether the farm as the current player remembers it is built (none without such a memory: the free camera, or a
/// player who sees everything).
pub(crate) fn farm_doppelganger(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> Option<bool> {
    dm_body::remembered_built(world, retained_unit(ask, world)?)
}

/// The farm's draw opacity from `opacity` (Fn23CEE2).
pub(crate) fn farm_opacity(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    mut opacity: f32,
    world: &ee_sim::World,
) -> f32 {
    let appearance = retained_unit(ask, world)
        .and_then(|unit| UnitView::from_world_id(world, unit.unit.mComplexUnit?))
        .map(|complex| Appearance::read(world, complex, false))
        .unwrap_or_default();
    appearance.apply(false, &mut opacity, || token.session.camera.free());
    opacity
}

// ---- a command's confirmation

/// The goal a state-0 confirmation shows: the last goal of the unit's goal queue as a location goal (on the tile at
/// the effect: blocked when the unit cannot stand there and its player sees it; forced; a move), else whether its
/// active goal unloads a transport (EEE3DCommandConfirmation::SetUp).
pub(crate) fn confirm_goal(
    ask: &EeGfxEffectAsk,
    queue: u32,
    [tx, ty]: [i32; 2],
    world: &ee_sim::World,
) -> EeGfxConfirmGoal {
    let Some(unit) = unit_of(ask, world) else { return EeGfxConfirmGoal::NoUnit };
    let Some(complex) = unit.unit.mComplexUnit.and_then(|id| world.units().get(id)) else {
        return EeGfxConfirmGoal::NoUnit;
    };
    let kind_of = |goal| world.goals().get(goal).map(|g| i64::from(g.kind));
    let last = complex.owned_goal_queue(queue as usize).expect("live unit goal queue").goals.last().copied().flatten();
    if kind_of(last) == Some(GOAL_LOCATION) {
        let seen = || {
            tile(world, tx, ty).is_some_and(|tile| {
                UnitView::from_world_handle(world, unit.as_handle())
                    .and_then(|u| u.player_in(world))
                    .is_some_and(|owner| owner.sees_all() || tile.visibility(owner.id() as usize) > 0)
            })
        };
        if !can_stand_on_in(ask.owner, [tx, ty], UnitHandle::from_u64(complex.as_handle()), world) && seen() {
            return EeGfxConfirmGoal::Blocked;
        }
        return if ee_sim::units::goal_calls::location_goal_of_in(world, last).forced_move {
            EeGfxConfirmGoal::Forced
        } else {
            EeGfxConfirmGoal::Move
        };
    }
    if kind_of(complex.complex.mActiveGoal) == Some(GOAL_UNLOAD_TRANSPORT) {
        EeGfxConfirmGoal::Unloading
    } else {
        EeGfxConfirmGoal::Other
    }
}

// ---- a damaged unit

/// The damage controller's facts for its step (EEEDamagedEffect::Step, 0x10225c): its graphic effect's, then its
/// unit's (the outer part on the map): the damage tag points of linked effect 1's kind, its health, hidden when cloaked
/// to the current player's enemy.
pub(crate) fn damaged_tick(
    token: EffectScope<'_>,
    graphic: Option<GraphicEffectId>,
    unit: Option<UnitId>,
    finished: bool,
    world: &ee_sim::World,
) -> EeGfxDamagedTick {
    let mut tick = EeGfxDamagedTick {
        has_linked2: token.graphic(graphic).linked(1).is_some(),
        param2: token.graphic(graphic).fields().mParam2,
        ..Default::default()
    };
    let Some(unit) = unit.filter(|_| !finished) else { return tick };
    tick.has_unit = true;
    let units = world.units();
    // a placed part's damage is its carrier's
    let placed = units.get(unit).expect("live damaged unit").rts.mTileNode.is_some();
    let damaged = units.get(if placed { outer_part(units, unit) } else { unit }).expect("live damaged unit");
    tick.hit_points = damaged.unit.mHitPoints;
    let stats = world.upgrade(StatsHandle::opt_u64(damaged.unit.mStats)).expect("live damaged unit");
    tick.max_hit_points = stats.fields.mMaxHitPoints;
    let is_foundation = damaged.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT && damaged.complex.mIsFoundation;
    let model = if is_foundation {
        let class = damaged.unit.mUnitClass.and_then(|id| world.class(id));
        foundation_graphic(world, damaged.rts.mPlayer, class)
    } else {
        stats.links.mModel
    };
    let mut animation = 0;
    let mut cloaked_owner = None;
    if damaged.rts.mTileNode.is_some() {
        let complex = damaged.unit.mComplexUnit.and_then(|id| units.get(id)).expect("live damaged unit");
        animation = complex.complex.mAnimation;
        if complex.complex.mIsCloakable && complex.complex.mIsCloaked {
            cloaked_owner = Some(complex.rts.mPlayer.map_or(0, |id| world.player_handle(id)));
        }
    }
    let kind = TagKind(token.graphic(token.graphic(graphic).linked(0)).fields().mTagPointKind);
    tick.tag_count = Gobj::of(token.session.graphics.active(), model)
        .and_then(|g| g.tag_points(animation as usize, kind))
        .map_or(1, |list| list.len() as u32);
    tick.hidden = cloaked_owner.is_some_and(|owner| !is_viewers_ally(world, owner));
    tick
}

/// Whether the current player counts the player as no enemy.
fn is_viewers_ally(world: &ee_sim::World, player: u64) -> bool {
    let slot = usize::try_from(world.world_record.mCurrentPlayer).ok();
    let viewer = slot.and_then(|i| world.rts_record.mPlayers.get(i)).map_or(0, |&handle| handle as u64);
    if viewer == player {
        return true;
    }
    let find = |handle: u64| world.player_by_handle(PlayerHandle::from_u64(handle)?);
    let Some(other) = find(player) else { return false };
    find(viewer).is_some_and(|viewer| viewer.saved.mEnemies.get(other.rts.mPlayerID as usize) == Some(&0))
}

/// The outermost carrier of the unit: the first part of its complex unit's chain (itself without a complex unit).
pub(super) fn outer_part(units: &Units, unit: UnitId) -> UnitId {
    let Some(mut part) = units.get(unit).and_then(|u| u.unit.mComplexUnit) else { return unit };
    while let Some(previous) = units.get(part).expect("live carrier").complex.mPreviousPart {
        part = previous;
    }
    part
}

/// The unit's graphic object as the player's upgrades and its state choose it, as loaded for the scope.
pub(crate) fn unit_object(token: EffectScope<'_>, unit: Option<UnitHandle>, world: &ee_sim::World) -> Option<Gobj> {
    Gobj::of(token.session.graphics.active(), unit_graphic(world, unit))
}

#[cfg(test)]
#[path = "effect_world_tests.rs"]
mod tests;
