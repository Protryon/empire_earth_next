//! Calls from the unit, sight, doppelganger and ghost hosts into the simulation.
//! These operations cover area effects, activation, physics, world tables, civilization powers and combat.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
#![deny(unreachable_patterns, non_snake_case)]

use crate::units::audio::{self, Playback};
use std::os::raw::c_void;
use std::ptr::null_mut;

use crate::app::minimap::live::{move_unit, Movement};
use crate::units::cu_body::*;
use crate::units::goal_obj::invoke;
use crate::units::rec::{with_unit, with_unit_mut};
use crate::units::uc_body::UnitEdit;

/// `unit->mStats->mModel` (`EEModel*`).
pub(crate) fn unit_stats_model(unit: u64) -> *mut c_void {
    with_world_read(|t| {
        crate::units::rec::unit_view(t, unit)
            .and_then(|u| u.stats())
            .map_or(null_mut(), |s| s.links().mModel.as_ptr().cast())
    })
}

/// Player handles also cover players still under construction or destruction.
pub(crate) fn player_view<'t>(
    t: &'t crate::world::WorldRead,
    player: u64,
) -> Option<crate::world::view::PlayerView<'t>> {
    crate::units::rec::player_view(t, player)
}

/// Runs `f` with a scoped [`crate::world::WorldRead`] token on the simulation thread.
#[inline]
pub(crate) fn with_world_read<R>(f: impl FnOnce(&crate::world::WorldRead) -> R) -> R {
    crate::units::goal_obj::with_world_read(f)
}

pub(super) use crate::units::rec::with_world_unit;

pub(crate) use crate::units::rec::with_class_ref as with_class;
pub(crate) use crate::units::rec::{with_complex_unit, with_unit_and_class};

/// Copies the [`crate::world::unit_class_fields::EeUnitsUnitClassFields`] of `class`, if present.
pub(crate) fn class_fields_opt(class: u64) -> Option<crate::world::unit_class_fields::EeUnitsUnitClassFields> {
    with_class(class, |c| c.fields)
}

pub(crate) use crate::units::player::with_player;

/// Runs `f` on the [`crate::world::map::Tile`] identified by `tile`, if present.
pub(crate) fn with_tile<R>(tile: u64, f: impl FnOnce(&crate::world::map::Tile) -> R) -> Option<R> {
    crate::units::rec::MapSource::Active(0)
        .read(|m| m.array_index_of_handle(tile).and_then(|idx| m.tile_by_array_index(idx as usize)).map(f))
        .flatten()
}

/// Copies the [`crate::world::stats_fields::EeUnitsUnitClassUpgradeFields`] of `unit`'s stats.
pub(crate) fn unit_stats_fields(unit: u64) -> crate::world::stats_fields::EeUnitsUnitClassUpgradeFields {
    with_world_read(|t| {
        crate::units::rec::unit_view(t, unit)
            .and_then(|u| u.stats())
            .map_or_else(Default::default, |s| s.upgrade().fields)
    })
}

/// `player->mTechnologies->mCurrentEpoch`.
pub(crate) fn player_epoch(player: u64) -> i32 {
    with_world_read(|t| player_view(t, player).and_then(|p| p.tech_tree()).map_or(0, |tt| tt.current_epoch() as i32))
}

/// `EEGetRules().Epoch(epoch).mHighTechTools`
pub(crate) fn epoch_high_tech_tools(epoch: i32) -> bool {
    let rules = ee_data::ffi::game_rules();
    if rules.epochs.is_empty() {
        return false;
    }
    let idx = (epoch.max(0) as usize).min(rules.epochs.len() - 1);
    rules.epochs[idx].high_tech_tools
}

/// `EESoundObject::Get(EEGetRules().Epoch(epoch).mRemovalSound)` (`thunder == false`)
/// or `mRemovalThunder` (`thunder == true`).
pub(crate) fn epoch_sound(epoch: i32, thunder: bool) -> u64 {
    let rules = ee_data::ffi::game_rules();
    let id = if rules.epochs.is_empty() {
        let none = ee_data::rules::epoch_none();
        if thunder {
            none.mRemovalThunder
        } else {
            none.mRemovalSound
        }
    } else {
        let idx = (epoch.max(0) as usize).min(rules.epochs.len() - 1);
        let e = &rules.epochs[idx];
        (if thunder { e.removal_thunder } else { e.removal_sound }) as i32
    };
    crate::world::game_hooks::shared().sounds.handle(id as u32) as u64
}

/// `EEPlayer::SetUnitClassMedia` / `UnloadUnitClassMedia` / `LoadUnitClassButtons` / `UnloadUnitClassButtons`:
/// looks up `player->mUnitClassUpgrades[unit_type]` (if in bounds) and calls `EEUnitClassUpgrade::Media`.
pub fn player_class_media(player: u64, unit_type: i32, media_op: crate::units::upgrade_media::Request) {
    let idx = unit_type as u32 as usize;
    let upg = crate::units::player_upgrades::at(player, idx);
    if upg != 0 {
        crate::units::upgrade_media::game::player_media(upg, player, media_op);
    }
}

/// Resolve the player, class and corresponding upgrade before calling the media host.
fn unit_class_media(unit: u64, media_op: crate::units::upgrade_media::Request) {
    let Some((player, upgrade)) = with_unit_and_class(unit, |w, u, cls| {
        let player = crate::units::rec::player_handle_in(w, u.rts.mPlayer);
        let ty = cls.map_or(0, |c| c.fields.mUnitType as usize);
        let upgrade = w.player_by_handle(player)?.objects.upgrades.get(ty).copied()?;
        Some((player, upgrade))
    })
    .flatten() else {
        return;
    };
    if upgrade != 0 {
        crate::units::upgrade_media::game::player_media(upgrade, player, media_op);
    }
}

/// `gWorld.mMap->mTerrainMesh->GetIsSpaceMap()`
pub(crate) fn is_space_map() -> bool {
    crate::units::rec::MapSource::terrain(0).read(|m| m.terrain.is_space_map()).unwrap_or(false)
}

/// `ee_gamecpp_player_add_event(&player->mEvents, player, x, y, from, kind, text, false)`
pub(crate) fn add_event(player: u64, x: i32, y: i32, from: (i32, i32), kind: i32, text: i32) {
    crate::units::player_events::player_add_from(player, (x, y), from, kind, text);
}

/// No source location (`AddEvent`'s -10000, -10000)
pub(crate) const NO_SOURCE: (i32, i32) = (-10000, -10000);

pub(crate) fn p(h: u64) -> *mut c_void {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

/// The game's free camera switch.
pub(crate) fn free_camera() -> bool {
    crate::world::game_hooks::shared().camera.free()
}
/// `EERustGoalCast(goal, kind)`: the goal when it is of the kind, else 0
fn goal_cast(goal: u64, kind: crate::unit_ids::EEUnitGoalKind) -> u64 {
    if goal != 0 && crate::units::goal_obj::goal_kind_at(goal as usize) == kind as u8 {
        goal
    } else {
        0
    }
}

/// `EEUnitClassOfKind<kind>(class)`: returns `class` if its category has bit `kind`, else 0.
pub(crate) fn class_of_kind(class: u64, kind: u64) -> u64 {
    if class == 0 {
        return 0;
    }
    let Some(cat) = with_class(class, |c| c.fields.mCategory as usize) else {
        return 0;
    };
    if cat < crate::units::kinds::EE_UNIT_CLASS_KINDS.len() && crate::units::kinds::EE_UNIT_CLASS_KINDS[cat] & kind != 0
    {
        class
    } else {
        0
    }
}

/// `gUnitClassTable[index]` (0 for none).
pub(crate) fn class_at(index: usize) -> u64 {
    crate::world::unit_class::class_handle_at(index).unwrap_or(0)
}

/// `EEComplexUnit::mPhysicalModel.GetLocation()` as a 4x4 matrix.
pub(crate) fn unit_transform(unit: u64) -> [[f32; 4]; 4] {
    with_unit(unit, |u| u.physical_model.location.m).unwrap_or([[0.0; 4]; 4])
}

/// Set the physical model and mirror its translation before releasing the world.
pub(crate) fn set_unit_transform(unit: u64, m: [[f32; 4]; 4]) {
    crate::units::uc_body::apply_unit_edit(unit, UnitEdit::Transform(m));
}

/// `unit->mPhysicalModel.GetModel()`.
pub(crate) fn unit_pm_model(unit: u64) -> Option<crate::geom::model_handle::ModelHandle> {
    with_unit(unit, |u| u.physical_model.model).flatten()
}

/// `unit->mPhysicalModel.GetModel() != NULL`: a GE model or a built model's bounds (the farm's ground).
pub(crate) fn unit_has_model(unit: u64) -> bool {
    with_unit(unit, |u| u.physical_model.model.is_some() || u.physical_model.built_volumes.is_some()).unwrap_or(false)
}

/// `unit->mPhysicalModel.GetScale()` / `SetScale(s)`.
pub(crate) fn unit_scale(unit: u64) -> f32 {
    with_unit(unit, |u| u.physical_model.scale).unwrap_or(1.0)
}
/// `unit->mPhysicalModel.GetFrame()` / `SetFrame(frame)`.
pub(crate) fn unit_frame(unit: u64) -> u32 {
    with_unit(unit, |u| u.physical_model.frame).unwrap_or(0)
}
/// The model and its current animation are consumed together by sound and tag queries.
#[derive(Default)]
pub(super) struct UnitModel {
    pub handle: u64,
    pub animation: usize,
    pub weapon_tag: usize,
}

impl UnitModel {
    fn from_unit(u: &crate::world::Unit, handle: u64) -> Self {
        Self { handle, animation: u.complex.mAnimation as usize, weapon_tag: u.complex.mWeaponTagPoint as usize }
    }
}

/// The clock tests the object itself. Sound and model attachment instead
/// follow the unit's complex link, which can be another arena entry.
pub(super) enum ModelLookup {
    Clock,
    BeforeProjection,
    AfterProjection,
}

impl ModelLookup {
    pub(super) fn read(self, unit: u64) -> Option<UnitModel> {
        let (mut model, foundation) = with_world_unit(unit, |w, u| {
            let foundation = match self {
                Self::Clock => {
                    crate::world::view::UnitView::from_world_handle(w, unit)?.is_complex() && u.complex.mIsFoundation
                }
                _ => u.unit.mComplexUnit.and_then(|id| w.units().get(id)).is_some_and(|cx| cx.complex.mIsFoundation),
            };
            if foundation {
                let owner = crate::units::rec::player_handle_in(w, u.rts.mPlayer);
                let class = u.unit.mUnitClass.and_then(|cid| w.class(cid)).map_or(0, |c| c.as_handle());
                return Some((UnitModel::from_unit(u, 0), Some((owner, class))));
            }
            let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
            if matches!(self, Self::Clock) && stats.is_none() {
                return None;
            }
            Some((UnitModel::from_unit(u, stats.map_or(0, |s| s.links.mModel.raw() as u64)), None))
        })??;
        if let Some((owner, class)) = foundation {
            // Player-specific graphic selection may re-enter simulation. Sound
            // and tag queries consume the post-callback animation, while model
            // attachment uses the animation that requested the change.
            let handle =
                crate::units::uu_body::player_class_graphic(&mut crate::units::uu_body::game::host(), owner, class);
            if matches!(self, Self::AfterProjection) {
                model = with_unit(unit, |u| UnitModel::from_unit(u, handle)).unwrap_or_default();
            }
            model.handle = handle;
        }
        Some(model)
    }
}

pub(super) fn unit_model_state(unit: u64) -> UnitModel {
    ModelLookup::AfterProjection.read(unit).unwrap_or_default()
}

pub(crate) fn unit_model(unit: u64) -> u64 {
    ModelLookup::BeforeProjection.read(unit).map_or(0, |model| model.handle)
}

/// `EEComplexUnit::mPhysicalModel.GetLocation()` position `[x, y, z]`.
pub(crate) fn unit_location(unit: u64) -> [f32; 3] {
    with_unit(unit, |u| {
        let m = &u.physical_model.location.m;
        [m[0][3], m[1][3], m[2][3]]
    })
    .unwrap_or([0.0; 3])
}

/// `EEUnit::GetPosition`: a complex unit's physical location, else tile center at tile height.
pub(crate) fn unit_position(unit: u64) -> [f32; 3] {
    with_world_unit(unit, unit_position_in).unwrap_or_default()
}

fn unit_position_in(w: &crate::World, u: &crate::world::Unit) -> [f32; 3] {
    if let Some(cid) = u.unit.mComplexUnit {
        w.units().get(cid).map_or([0.0; 3], |cu| {
            let m = &cu.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        })
    } else {
        let h = u.rts.mTile.and_then(|pos| w.map()?.tile_at_pos(pos)).map_or(0.0, |tile| tile.height());
        [u.rts.mTileX as f32 + 0.5, u.rts.mTileY as f32 + 0.5, h]
    }
}

/// `RTSDummyHead(link) != NULL`: whether `link` is `&gWorld.mUnits`.
pub(crate) fn is_dummy_head(link: u64) -> bool {
    crate::world::game_hooks::is_world_units_head(link)
}

/// `EEComplexUnit::IsProtected()`.
pub(crate) fn is_protected(unit: u64) -> bool {
    with_unit(unit, |u| {
        u.complex.mIsDisabled && (u.complex.mDisabledReason == 0x1a || u.complex.mDisabledReason == 0x1c)
    })
    .unwrap_or(false)
}

/// `EEComplexUnit::CanAttackClass(class)`.
pub(crate) fn can_attack_class(unit: u64, class: u64) -> bool {
    crate::units::ag_host::can_attack_class(unit, class)
}

/// `EEGameVariant::GetGameVariant(gWorld.mGameOptions.mVariant)`.
pub(crate) fn game_variant_fields() -> ee_data::tables::EeDataGameVariantFields {
    let variant = crate::world::view::world_options(false).mVariant as usize;
    ee_data::tables::game_variant(variant).unwrap_or_default()
}

/// `player->GetPlayerID()`.
pub(crate) fn player_id_of(player: u64) -> u32 {
    with_player(player, |pl| pl.raw_id()).unwrap_or(0)
}

/// `player->GetTechTree()->Get(id)` (0 for none).
pub(crate) fn tech_node_ptr(player: u64, id: i64) -> u64 {
    with_world_read(|t| {
        player_view(t, player).and_then(|pl| pl.tech_tree()).and_then(|tt| tt.node(id)).map_or(0, |n| n.handle())
    })
}

/// Charge the player for the class technology (shared by the UB and world statements).
pub(super) fn pay_class(player: u64, class: u64) {
    let tech_id = i64::from(crate::units::uu_body::ClassSummary::lookup(class).technology);
    let node = tech_node_ptr(player, tech_id);
    crate::units::player_kind::ee_units_player_pay(p(player), p(node), 0x20, 1.);
}

/// Resolve the unit's tile and the observer under the same borrow.
pub(super) struct Visibility(pub u64);
impl crate::units::player::PlayerQuery for Visibility {
    type Output = u32;
    fn read(self, w: &crate::World, player: u64) -> u32 {
        let pid = w.player_id_of_addr(player as usize).and_then(|id| w.player(id)).map_or(0, |pl| pl.raw_id() as usize);
        w.units()
            .get_by_handle(self.0)
            .and_then(|u| w.map()?.tile_at_pos(u.rts.mTile?))
            .map_or(0, |tile| tile.visibility(pid))
    }
}

/// Preserve the manager's status and handle separately: a caller may use either one.
pub(crate) fn create_unit_effect(unit: u64, effect: u64, keeps_unit: bool) -> crate::world::effects::EffectCreated {
    use crate::world::effects::{effects, EffectPlace, EffectRequest};
    effects().create(&EffectRequest {
        graphic_effect: effect,
        place: EffectPlace::Unit { unit, keeps_unit, tag_point: 0, goal_index: 0 },
    })
}

/// `EEGraphicEffect::Get(index)`.
pub(crate) fn graphic_effect(index: u32) -> u64 {
    crate::world::game_hooks::shared().graphic_effects.get(index) as u64
}

/// `uc_rest::last_linked` only follows next-part links. A stale id resolves
/// to a null handle and ends the walk just like a missing link.
pub(super) fn linked_tail_in<'a>(world: &'a crate::World, mut part: &'a crate::world::Unit) -> &'a crate::world::Unit {
    while let Some(next) = part.complex.mNextPart.and_then(|id| world.units().get(id)) {
        part = next;
    }
    part
}

/// Spot 13 is the carrier of the last part, spot 14 the last part itself.
pub(super) fn gate_position_in(world: &crate::World, unit: &crate::world::Unit, carrier: bool) -> [f32; 3] {
    let mut head = unit;
    while let Some(id) = head.complex.mPreviousPart {
        let Some(previous) = world.units().get(id) else {
            // OutermostCarrier returns its original unit on a stale link.
            head = unit;
            break;
        };
        head = previous;
    }
    let last = linked_tail_in(world, head);
    if carrier {
        last.complex.mPreviousPart.and_then(|id| world.units().get(id)).map_or([0.; 3], |u| unit_position_in(world, u))
    } else {
        unit_position_in(world, last)
    }
}

/// `kCivPowerInsurance`, `kCivPowerCamouflage`, `kCivPowerParatroopers` (rust/sim/tech_consts.h)
const POWER_INSURANCE: i32 = 45;
const POWER_CAMOUFLAGE: i32 = 49;
const POWER_PARATROOPERS: i32 = 52;

/// `gCivPowersManager.HasPower(unit's player, id)`
pub(crate) fn has_power(unit: u64, id: i32) -> bool {
    let player = crate::units::rec::unit_player_handle(unit) as usize;
    crate::units::player_civ::has_power(player, id)
}

/// `gUnitSetManager.GetSet(GetPowerRecord(kCivPowerCamouflage)->mUnitSet)`
fn camouflage_set(missing: usize) -> u64 {
    crate::units::uu_cases::power_set(POWER_CAMOUFLAGE, missing)
}

/// Camouflage can outlast a cloak aura. Visibility is sampled before
/// restoring the class default, but the tile is resolved after the chain.
fn restore_cloak(unit: u64) {
    if has_power(unit, POWER_CAMOUFLAGE)
        && crate::units::rec::with_unit_and_class(unit, |world, unit, class| {
            let Some(power) = world.civ_tables.power(POWER_CAMOUFLAGE) else { return false };
            let index = power.mUnitSet as u32 as usize;
            let cx = &unit.complex;
            crate::tech::area_effect::camouflage_active(
                crate::units::script::command_kind(world, cx.mCommand) == 5000,
                cx.mCamouflageTimer,
                cx.mU32C > 0,
            ) && crate::app::unit_sets::contains_in(world, index, class.map_or(0, |c| c.fields.mUnitType))
        })
        .unwrap_or(false)
    {
        return;
    }
    let current = crate::units::cu_view::current_player().unwrap_or(0);
    let visible = crate::units::uu_ffi::ee_units_uu_cloaked_enemy(unit, current) != 0;
    let cloakable = crate::units::rec::with_unit_class(unit, |_, c| c.fields.mIsCloakable).unwrap_or(false);
    crate::units::player_rest::game::CloakChange::Cloakable(cloakable).apply(unit);
    if visible {
        move_unit(unit, Movement::Show);
    }
}

/// the world table's row: `GetLongValue`, `GetLongValue2` (`unsigned long`s), `GetFloatValue`, `GetFloatValue2`
pub(crate) fn world_long(row: u32) -> u32 {
    ee_data::tables::ee_data_world_entry(row).mLongValue as u32
}
fn world_long2(row: u32) -> u32 {
    ee_data::tables::ee_data_world_entry(row).mLongValue2 as u32
}
pub(crate) fn world_float(row: u32) -> f32 {
    ee_data::tables::ee_data_world_entry(row).mFloatValue
}
use ee_data::world_constants::EEWorldConstant as W;

/// `gPhysics`.
pub(super) fn physics() -> u64 {
    crate::world::game_hooks::physics_ptr()
}

/// `gWorld.mEffectManager->DestroyEffect(handle)` (world effects.rs: the game's registered effects)
pub(crate) fn destroy_effect(handle: u32) {
    use crate::world::effects::{effects, EffectHandle};
    effects().destroy(EffectHandle(handle));
}

/// `&gContinentManager.mRecord` (astar world_view.rs: its registered record)
pub(crate) fn cm() -> &'static crate::astar::cm::EeAStarCmRecord {
    crate::astar::world_view::registered()
}

use crate::astar::cm_unit::PATH_NON_SPACE;
use crate::world::preload::MediaPost;

/// `gDataPreLoading->Post*(player->mPlayerID, value)`: 0x404 `PostLoadUnitClass`, 0x409 `PostUnloadUnitClass`, 0x40a
/// `PostLoadTechnology`, 0x40b `PostUnloadTechnology`.
pub(crate) fn preload_post(message: MediaPost, player: u64, value: i32) {
    let id = player_id_of(player) as i32;
    crate::world::game_hooks::shared().preload.post_media(message, id, value);
}

/// `gUserInterface->PostIconBarOnce()` (the 0x424 post)
pub(super) fn post_424() {
    if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
        ui.icon_bar_once();
    }
}

/// `gContinentManager.GetContinentByID(id)` (the continents' records, astar cm_io.rs)
fn continent_by_id(id: u16) -> u64 {
    crate::astar::world_view::cm().map_or(0, |r| {
        r.tables().tables[crate::astar::cm::EeAStarCmTable::Continents as usize].get(id as usize).copied().unwrap_or(0)
    })
}

/// `gWorld.GetResourceUsers(unit)` creates a zero count on first access.
pub(crate) fn resource_users(unit: u64) -> i32 {
    crate::units::rec::with_units_mut(|units| units.resource_users(unit) as i32)
}

/// Unit `unit`'s `GetTechTreeNode()`'s `mData->mKind`, -1 without a node (its owner's tree's node of its class's
/// technology: tech tree_objects.rs, as cp town_world.rs reads it)
pub(super) fn node_kind(unit: u64) -> i32 {
    with_world_read(|t| {
        let u = crate::units::rec::unit_view(t, unit)?;
        let technology = u.class()?.technology() as i64;
        let node = u.player()?.tech_tree()?.node(technology)?;
        Some(node.data()?.mKind)
    })
    .unwrap_or(-1)
}

/// `GetGoal()`: the unit's `mGoalState`
fn state(unit: u64) -> u64 {
    with_unit(unit, |u| u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw)).unwrap_or(0)
}

pub(super) fn calamity_goal(unit: u64) -> u64 {
    goal_cast(state(unit), K::kGoalCastCalamity)
}

use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::goal_calls;

/// `gMapWidth` (`inB` 0) or `gMapHeight`: the continent manager's record's
pub(crate) fn map_size(b: i64) -> u32 {
    crate::astar::world_view::cm().map_or(0, |r| if b == 0 { r.width } else { r.height })
}

fn set_unit_pm_model(unit: u64, model: Option<crate::geom::model_handle::ModelHandle>) {
    let Some(mut cur) = with_unit(unit, |u| u.physical_model.model) else {
        return;
    };
    // Run outside `with_unit_mut` because dereferencing the old model may destroy it and remove its
    // collision entry from `World::collision_mut()`.
    let collision_id = crate::world::game_hooks::shared().models.set_placed_model(&mut cur, model);
    with_unit_mut(unit, |u| {
        u.physical_model.model = cur;
        u.physical_model.collision_model = collision_id;
        u.physical_model.built_volumes = None;
    });
}
fn unit_sound(unit: u64) -> Option<crate::ids::SoundInstanceHandle> {
    with_unit(unit, |u| u.complex.mSound).flatten()
}
fn area_item(unit: u64, index: usize) -> crate::ids::AreaEffectHandle {
    with_unit(unit, |u| u.complex.mAreaEffects.items()[index]).expect("live effect owner")
}
fn affecting_item(unit: u64, index: usize) -> crate::ids::AreaEffectHandle {
    with_unit(unit, |u| u.complex.mAffectingAreaEffects.items()[index]).expect("live effect owner")
}

/// Place or remove one unit in the active influence table. The table belongs
/// to the simulation thread and no World borrow spans the influence lookup.
pub(super) fn update_influence(unit: u64, position: Option<(i32, i32)>) {
    use crate::world::unit_arrays::mut_at;
    let pending = crate::world::game_hooks::try_with_world(|world| {
        let (table, _) = crate::world::WorldView::from_world(world)?.influence_table()?;
        let tile = position.unwrap_or_else(|| {
            crate::units::rec::unit_in(world, unit).map(|u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or_default()
        });
        Some((std::ptr::from_ref(table) as usize, tile))
    });
    if let Some((table, (x, y))) = pending.flatten() {
        // SAFETY: the loaded world's influence table is exclusively updated by the simulation thread.
        crate::cp::ffi::ee_cp_influence_unit(unsafe { mut_at(table) }, position.is_some(), unit, x, y);
    }
}

/// Only queue media after releasing the owner and class records.
pub(super) fn unit_media(unit: u64, load: bool, background: bool) {
    if background {
        let (owner, ty) = with_unit_and_class(unit, |w, u, cls| {
            (crate::units::rec::player_handle_in(w, u.rts.mPlayer), cls.map_or(0, |c| c.fields.mUnitType as i32))
        })
        .unwrap_or_default();
        preload_post(MediaPost::class(load), owner, ty);
    } else {
        use crate::units::upgrade_media::{EE_UNITS_UPGRADE_MEDIA_LOAD, EE_UNITS_UPGRADE_MEDIA_UNLOAD};
        unit_class_media(unit, if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { EE_UNITS_UPGRADE_MEDIA_UNLOAD });
    }
}

/// `EEFindLoadedGhost(id)`: the unit made for the ghost, when it is a complex unit (0: none).
pub(crate) fn find_loaded_ghost(id: u32) -> u64 {
    let u = crate::units::world_save::loaded_ghost(id);
    let kinds = &crate::units::kinds::EE_UNIT_OBJECT_KINDS;
    let ok = with_unit(u, |unit| {
        kinds[unit.rts.mObjectKind.mValue as u8 as usize] & crate::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0
    })
    .unwrap_or(false);
    if ok {
        u
    } else {
        0
    }
}

/// `EEMap::IsEdgeTile(x, y)` of the world's map (the record's edge sums)
pub(crate) fn is_edge_tile(x: i32, y: i32) -> bool {
    let Some(m) = crate::units::rec::MapSource::Active(0).read(|m| m.rts) else {
        return false;
    };
    crate::terrain::ground::is_edge_tile(&m, x, y)
}

/// Placement reads the player's upgrade for the class's actual unit type.
/// Missing classes fall back to sound slot zero but never supply a scale.
#[derive(Default)]
pub(super) struct PlacementUpgrade {
    pub(super) scale: f32,
    creation_sound: u64,
}

pub(super) fn placement_upgrade(player: i64, source: crate::units::uh_body::Creation) -> Option<PlacementUpgrade> {
    use crate::units::uh_body::Creation;
    crate::world::game_hooks::with_world(|world| {
        let view = crate::world::WorldView::from_world(world);
        let current = i64::from(view.as_ref().and_then(|v| v.current_player()).map_or(0, |p| p.rts().get().mPlayerID));
        let (class, upgrade) = match source {
            Creation::Unit(unit_type) => {
                let handle = view?.player(player as usize)?.handle();
                let class = world.unit_classes().at(unit_type as usize);
                let slot = class.map_or(0, |k| k.fields.mUnitType as usize);
                let upgrade = world
                    .player_by_handle(handle)
                    .and_then(|p| p.objects.upgrades.get(slot))
                    .and_then(|&id| world.upgrade(id));
                (class, upgrade)
            }
            Creation::Building(unit) => {
                if player != current {
                    return None;
                }
                let stats = crate::units::rec::unit_in(world, unit)?.unit.mStats;
                (None, world.upgrade(crate::ids::StatsHandle::opt_u64(stats)))
            }
        };
        Some(upgrade.map_or_else(PlacementUpgrade::default, |u| PlacementUpgrade {
            scale: if class.is_some() { u.fields.mScale } else { 0.0 },
            creation_sound: if player == current { u.links.mCreationSound.raw() as u64 } else { 0 },
        }))
    })
}

impl crate::units::uh_body::PlacementServices for crate::units::uh_body::game::UhGame {
    fn local_creation_sound(&mut self, source: crate::units::uh_body::Creation, player: i64) -> u64 {
        let placement = placement_upgrade(player, source);
        match source {
            crate::units::uh_body::Creation::Unit(_) => placement.expect("live player").creation_sound,
            crate::units::uh_body::Creation::Building(_) => placement.map_or(0, |p| p.creation_sound),
        }
    }
    fn play_sound(&mut self, sound: u64) {
        audio::play(sound, Playback::DefaultVolume);
    }
    fn can_cast_at(&mut self, unit: u32, class: u64, point: [i32; 2], target: u32) -> i32 {
        let target = if target == u32::MAX { 0 } else { crate::units::goal_spec::resolve(target) };
        crate::tech::calamity_cast_world::check(
            [class, crate::units::goal_spec::resolve(unit), target],
            &[0.; 3],
            point.map(|v| v as u32),
            true,
        )
    }
}

/// Gather goals count only on the pursuer walk, which also excludes launchers.
pub(crate) fn pursuing(candidate: u64, target: u64, include_gather: bool) -> bool {
    let Some(goal) = with_unit(candidate, |u| {
        if include_gather && u.complex.mLauncherClass.is_some() {
            return None;
        }
        u.complex.mGoalState.map(crate::ids::GoalId::to_raw)
    })
    .flatten() else {
        return false;
    };
    if goal_cast(goal, K::kGoalAttackUnit) != 0 {
        return crate::units::rec::complex_handle(crate::combat::goal_attack::ee_combat_attack_of(goal).target)
            == target;
    }
    include_gather
        && goal_cast(goal, K::kGoalGather) != 0
        && invoke(goal, crate::units::rust_goal::GoalAction::GatherFields, (0, 0)) as u64 == target
}

pub(crate) fn search_attack_factor(unit: u64, a: u64) -> f32 {
    let (ammo, target_class, source_player, target_player) = crate::world::game_hooks::with_world(|w| {
        let source = w.units().get_by_handle(unit);
        let target = w.units().get_by_handle(a);
        let player = |u: &crate::world::Unit| {
            let h = crate::units::rec::player_handle_in(w, u.rts.mPlayer);
            w.player_by_handle(h).map_or(0, |p| p.raw_id())
        };
        let ammo = source.and_then(|u| w.class(u.unit.mUnitClass?)).map_or(0, |k| k.fields.mAmmoType);
        let class = target.and_then(|u| w.class(u.unit.mUnitClass?)).map_or(0, |k| k.as_handle());
        (ammo, class, source.map_or(0, player), target.map_or(0, player))
    });
    crate::combat::captured::ee_combat_attack_factor_of(ammo, target_class, source_player, target_player)
}

pub(super) fn deposit_resource(container: u64, carrier: u64, amount: i32, carried: i32, near: bool, bonus: f32) {
    crate::units::uu_note::ee_units_uu_note_event(amount, i32::from(near), 3);
    let player = crate::units::rec::unit_player_handle(container);
    let res_type = with_unit(carrier, |u| u.unit.mResourceType).unwrap_or(0);
    crate::units::player_kind::ee_units_player_add_resource(p(player), res_type as i32, amount);
    let traced = crate::units::player::with_player(player, |pl| {
        (pl.is_computer() && crate::ai::personality::trace_on(pl.ai_session())).then(|| pl.raw_id())
    })
    .flatten();
    if let Some(pid) = traced {
        if crate::ai::personality::experiment(u64::from(pid), "deposits") {
            let b_id = with_unit(carrier, |u| u.rts.mUnitID).unwrap_or(0);
            let b_cls = crate::units::rec::with_unit_class(carrier, |_, cls| cls.fields.mUnitType).unwrap_or(0);
            let a_id = with_unit(container, |u| u.rts.mUnitID).unwrap_or(0);
            let msg = format!(
                "unit={} cls={} res={} carried={} amount={} bonus={:.3} store={} t={}",
                b_id,
                b_cls,
                res_type,
                carried,
                amount,
                f64::from(bonus),
                a_id,
                crate::units::cu_view::game_time(),
            );
            crate::ai::trace_line::trace_out(
                crate::ai::CpHandle::from_ptr(p(player)),
                None,
                b"deposit",
                msg.as_bytes(),
            );
        }
    }
}

impl crate::units::cu_body::UnitActions for crate::units::cu_body::game::Game {
    fn set_placed_model(&mut self, unit: u64, model: u64) {
        set_unit_pm_model(unit, crate::geom::model_handle::ModelHandle::from_raw(model));
    }
    fn dereference_sound(&mut self, unit: u64) {
        if let Some(id) = unit_sound(unit) {
            crate::world::game_hooks::shared().sounds.release(id);
        }
    }
    fn reference_sound(&mut self, unit: u64) {
        if let Some(id) = unit_sound(unit) {
            crate::world::game_hooks::shared().sounds.retain(id);
        }
    }
    fn stop_sound(&mut self, unit: u64, unless_looping: bool) {
        if let Some(node) = unit_sound(unit).and_then(|id| crate::world::game_hooks::shared().sounds.voice(id)) {
            node.stop(unless_looping && !node.looping());
        }
    }
    fn play_frame_sound(&mut self, unit: u64, sound: u64, parameters: &mut [f32; 4]) {
        let node = audio::referenced(sound, [parameters[0], parameters[1], parameters[2]]);
        crate::units::cu_small::set_sound(&mut crate::units::cu_body::game::Game::default(), unit, node);
    }
    fn clear_model(&mut self, unit: u64) {
        set_unit_pm_model(unit, None);
    }
    fn area_effect_radius(&mut self, unit: u64, index: usize) -> f32 {
        crate::world::game_hooks::area_records().radius(area_item(unit, index).raw())
    }
    fn affecting_removed_from(&mut self, unit: u64, index: usize) {
        let e = crate::world::game_hooks::area_records().fields(affecting_item(unit, index).raw());
        if crate::tech::area_effect::affects_cloak(&e) {
            restore_cloak(unit);
        }
    }
    fn affecting_checksum(&mut self, unit: u64, index: usize) -> i32 {
        crate::world::game_hooks::area_records().checksum(affecting_item(unit, index))
    }
    fn area_effect_checksum(&mut self, unit: u64, index: usize) -> i32 {
        crate::world::game_hooks::area_records().checksum(area_item(unit, index))
    }
    fn destroy_heal_effect(&mut self, unit: u64) {
        let effect = with_unit(unit, |u| u.complex.mHealEffect.mValue).unwrap_or(0);
        destroy_effect(effect);
    }
    fn destroy_fire_effect(&mut self, unit: u64) {
        let effect = with_unit(unit, |u| u.complex.mFireEffect.mValue).unwrap_or(0);
        destroy_effect(effect);
    }
    fn destroy_conversion_effect(&mut self, unit: u64) {
        let effect = with_unit(unit, |u| u.complex.mConversionEffect.mValue).unwrap_or(0);
        destroy_effect(effect);
    }
    fn unit_stats_reset(&mut self, other: u64, series: i64) {
        crate::units::player_stats::series(crate::units::rec::unit_player_handle(other), series as i32).raise(1);
    }
    fn unit_stats_lower(&mut self, other: u64, series: i32) {
        crate::units::player_stats::series(crate::units::rec::unit_player_handle(other), series).lower(1);
    }
    fn take_over_load(&mut self, unit: u64, other: u64) {
        crate::units::uu_body::game::take_over_load(unit, other);
    }
    fn random_between(&mut self, min: f32, max: f32) -> f32 {
        crate::units::uc_view::physics_generate() * (max - min) + min
    }
    fn create_remains_unit(&mut self, unit: u64) {
        crate::units::uc_create::create_remains_unit(
            &mut crate::units::uc_body::game::Game::default(),
            crate::units::rec::unit_class_handle(unit),
            unit,
        );
    }
    fn ignore_target(&mut self, unit: u64, target: u64) {
        crate::combat::cg_context::with_stored_query(unit, 0, |h| crate::combat::world::ignore_target(h, unit, target));
    }
    fn target_ignored(&mut self, unit: u64, target: u64, check_location: bool) -> bool {
        crate::combat::cg_context::with_stored_query(unit, 0, |h| {
            crate::combat::world::is_target_ignored(h, unit, target, check_location)
        })
    }
    fn capture_ignored(&mut self, unit: u64, target: u64, ignored: bool, check_location: bool) {
        use crate::combat::cg_query::{cgq_capture_ignored, EE_COMBAT_XR_IS_IGNORED};
        cgq_capture_ignored(EE_COMBAT_XR_IS_IGNORED, unit, target, i32::from(ignored), u32::from(check_location));
    }
    fn can_get_to(&mut self, unit: u64, tile: (i64, i64)) -> bool {
        let (x, y) = tile;
        crate::astar::cm_unit::ee_astar_cm_can_get_to(unit, x as i32, y as i32)
    }
    fn tile_continent_non_space(&mut self, x: i64, y: i64) -> u16 {
        cm().region_id(x as i32, y as i32, PATH_NON_SPACE)
    }
    fn continent_id(&mut self, x: i64, y: i64) -> u16 {
        cm().continent_id_at(x as i32, y as i32)
    }
    fn waiting_gatherer(&mut self, unit: u64) -> u64 {
        let gathered = with_unit(unit, |u| u.complex.mGatheredResource).flatten();
        crate::units::uu_body::waiting_gatherer(
            &mut crate::units::uu_body::game::host(),
            crate::units::rec::unit_handle(gathered),
        )
    }
    fn queue_push_goal(&mut self, unit: u64, entry: (u64, usize)) {
        let (goal, queue) = entry;
        crate::units::goals::with_queue(unit, queue, |q| q.goals.push(goal));
    }
    fn goal_set_queue_owner(&mut self, unit: u64, entry: (u64, usize)) {
        let (goal, queue) = entry;
        let owner = crate::units::goals::with_queue(unit, queue, |q| q.unit).unwrap_or(0);
        invoke(goal, crate::units::rust_goal::GoalAction::SetOwner, (owner, 0));
    }
    fn queue_goal(&mut self, unit: u64, entry: (u64, i64)) {
        let (goal, queue) = entry;
        crate::units::goals::ee_units_unit_queue_goal(unit, goal, queue as u32);
    }
    fn next_waypoint_point(&mut self, unit: u64, point: &mut [f32; 4]) {
        point[..3].fill(0.0);
        if let Some((start, _)) = crate::units::waypoints::with_list(unit, |w| w.path_start()).flatten() {
            point[..3].copy_from_slice(&start);
        }
    }
    fn set_goal(&mut self, unit: u64, goal: u64, options: (bool, i64)) {
        let (keep, queue) = options;
        crate::units::goals::ee_units_unit_set_goal(unit, goal, keep, queue as i32);
    }
    fn flee_goal(&mut self, unit: u64, point: &mut [f32; 4]) {
        let goal = goal_calls::ee_units_goal_new_location(true, point[0], point[1], 0.0, true, false, 0.0, false, 0);
        crate::units::goals::ee_units_unit_set_goal(unit, goal, false, 0);
    }
    fn new_location_goal(&mut self, point: [f32; 2]) -> u64 {
        goal_calls::ee_units_goal_new_location(false, point[0], point[1], 0.0, true, false, 0.0, false, 0) as u64
    }
    fn ground_target(&mut self, target: u64, vertical: bool) -> f32 {
        let t = crate::combat::goal_objects::ee_combat_ground_target_point(target);
        if vertical {
            t.y
        } else {
            t.x
        }
    }
    fn goal_replace(&mut self, unit: u64, goal: u64, replacement: (u64, u64)) {
        let (old, new) = replacement;
        goal_calls::ee_units_goal_call3(
            crate::units::rust_goal::GoalAction::ReplaceUnit,
            goal,
            (old, new),
            [unit as i64, 0, 0],
        );
    }
    fn goal_checksum(&mut self, unit: u64, slot: (usize, usize)) -> i32 {
        let (queue, index) = slot;
        let g = crate::units::goals::with_queue(unit, queue, |q| q.goal(index)).flatten().unwrap_or(0);
        invoke(g, crate::units::rust_goal::GoalAction::Checksum, (0, 0)) as i32
    }
    fn move_sight_circle(&mut self, unit: u64, path: &mut [f32; 4]) {
        use crate::units::unit_geom::{line_of_sight, with_unit};
        let radius = with_unit(unit, line_of_sight).unwrap_or(0.0);
        let player = crate::units::rec::unit_player_handle(unit);
        use crate::units::tile_sight_host as ts;
        ts::with_game(|game| {
            ts::circle(
                game,
                crate::app::sight_capture::Sight::CircleMove,
                player,
                [path[0], path[1], path[2], path[3], radius],
            )
        });
    }
    fn show_on_minimap(&mut self, unit: u64) {
        move_unit(unit, Movement::Show);
    }
    fn set_gathering(&mut self, unit: u64, active: bool) {
        crate::units::rec::with_units_mut(|units| units.set_gathering(unit, active));
    }
    fn unload_buttons(&mut self, unit: u64) {
        unit_class_media(unit, crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS);
    }
    fn load_buttons(&mut self, unit: u64) {
        unit_class_media(unit, crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS);
    }
    fn part_load_buttons(&mut self, part: u64) {
        unit_class_media(part, crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS);
    }
    fn set_animation_model(&mut self, unit: u64) {
        let model = ModelLookup::BeforeProjection.read(unit).unwrap_or_default();
        let m = crate::world::game_hooks::shared().graphics.model(model.handle, model.animation);
        set_unit_pm_model(unit, m);
    }
    fn set_part_model(&mut self, unit: u64, graphic_part: (u64, i64)) {
        let (graphic, part) = graphic_part;
        set_unit_pm_model(unit, crate::world::game_hooks::shared().graphics.model(graphic, part as usize));
    }
    fn model_sound1(&mut self, graphic: u64, part: i64) -> u64 {
        crate::world::game_hooks::shared()
            .graphics
            .part(graphic, part as usize, crate::geom::graphic::Tags::Count)
            .sounds[0] as u64
    }
    fn model_sound2(&mut self, graphic: u64, part: i64) -> u64 {
        crate::world::game_hooks::shared()
            .graphics
            .part(graphic, part as usize, crate::geom::graphic::Tags::Count)
            .sounds[1] as u64
    }
    fn set_foundation_model(&mut self, unit: u64) {
        let g = crate::units::uu_body::player_class_graphic(
            &mut crate::units::uu_body::game::host(),
            crate::units::rec::unit_player_handle(unit),
            crate::units::rec::unit_class_handle(unit),
        );
        set_unit_pm_model(unit, crate::world::game_hooks::shared().graphics.main(g));
    }
    fn set_graphic_model(&mut self, unit: u64, graphic: u64) {
        let anim = with_unit(unit, |u| u.complex.mAnimation as usize).unwrap_or(0);
        set_unit_pm_model(unit, crate::world::game_hooks::shared().graphics.model(graphic, anim));
    }

    fn clear_effects(&mut self, unit: u64, list: crate::tech::area_effect::UnitEffectList) {
        crate::tech::area_records::release_list(unit, list);
        self.edit_unit(unit, UnitEdit::ClearReleasedEffects(list));
    }
    fn add_generated_effect(&mut self, unit: u64, effect: u64) {
        let effect = crate::ids::AreaEffectHandle::from_raw(effect as usize).expect("live area effect");
        crate::world::game_hooks::area_records().effects.retain(effect.raw());
        self.edit_unit(unit, UnitEdit::AddGeneratedEffect(effect));
    }
    fn set_tile_scale(&mut self, unit: u64) {
        let scale = crate::units::rec::with_unit_class(unit, |_, class| class.fields.mTileSize as f32).unwrap_or(0.0);
        self.edit_unit(unit, UnitEdit::ModelScale(scale));
    }
    fn set_height_at_point(&mut self, unit: u64, point: [f32; 3]) {
        let height = crate::units::ucn_noted::ee_units_ucn_height_at(
            crate::units::rec::unit_class_handle(unit),
            unit,
            point[0],
            point[1],
            point[2],
        );
        self.edit_unit(unit, UnitEdit::Height(height));
    }
    fn start_fanaticism(&mut self, unit: u64) {
        let time = crate::units::cu_view::game_time() as u32;
        let until = time.wrapping_add(world_long(W::kWorldFanaticism as u32));
        self.edit_unit(unit, UnitEdit::Cloaked(until));
    }
    fn initialize_collision(&mut self, unit: u64, class: u64) {
        use crate::unit_ids::{EEUnitFamily, EEUnitMovementFlag, EEUnitTypeID};
        let class = if class != 0 { class } else { crate::units::rec::unit_class_handle(unit) };
        let Some(k) = class_fields_opt(class) else { return };
        let air = k.mDomains & EEUnitMovementFlag::kMovementAir as u8 != 0;
        let collidable = k.mIsCollidable
            && (!air || crate::units::cls_dispatch::flies_over(k.mCategory as usize, k.mDomains))
            && !k.mIsProjectile
            && k.mUnitType != EEUnitTypeID::kUnitTypeWaypoint as u32;
        let hideable = (!air && !k.mIsObstacle && !k.mIsProjectile && k.mMaxVelocity > 0.0)
            || k.mFamily == EEUnitFamily::kUnitFamilyAABuilding as u32;
        self.edit_unit(unit, UnitEdit::Collidable(collidable));
        self.edit_unit(unit, UnitEdit::Hideable(hideable));
    }

    fn world_can_reach(&mut self, unit: u64, target: u64) -> bool {
        crate::combat::cg_context::with_stored_query(unit, 0, |h| crate::combat::world::can_reach_unit(h, unit, target))
    }
    fn world_bordering(&mut self, unit: u64, target: u64) -> bool {
        crate::combat::cg_context::with_stored_query(unit, 0, |h| {
            crate::combat::world::on_tile_bordering(h, unit, target)
        })
    }

    fn has_camouflage(&mut self, unit: u64) -> bool {
        has_power(unit, POWER_CAMOUFLAGE)
    }
    fn camouflage_set(&mut self, _unit: u64) -> u64 {
        camouflage_set(0)
    }

    fn insurance_sound(&mut self, _unit: u64) -> u64 {
        crate::world::game_hooks::shared().sounds.handle(crate::game_ids::EESoundID::kSoundInsuranceCollected as u32)
            as u64
    }
    fn play_at_volume(&mut self, _unit: u64, sound: u64) {
        let vol = audio::volume(sound);
        audio::one_shot(sound as usize, [vol, 0.0, 1.0]);
    }
    fn model(&mut self, unit: u64) -> u64 {
        unit_model(unit)
    }
    fn effect_dereference(&mut self, _unit: u64, effect: u64) {
        if let Some(effect) = crate::ids::AreaEffectHandle::from_raw(effect as usize) {
            crate::world::game_hooks::area_records().release(effect);
        }
    }
    fn activate(&mut self, unit: u64) {
        crate::app::active_ffi::queue_unit(unit, true);
    }
    fn activate_unit(&mut self, _unit: u64, cargo: u64) {
        crate::app::active_ffi::queue_unit(cargo, true);
    }
    fn deactivate_unit(&mut self, _unit: u64, cargo: u64) {
        crate::app::active_ffi::queue_unit(cargo, false);
    }
    fn deactivate_this(&mut self, unit: u64) {
        crate::app::active_ffi::queue_unit(unit, false);
    }
    fn swap_kind(&mut self, unit: u64) -> i32 {
        crate::app::active::swap_kind(unit)
    }
    fn has_insurance(&mut self, unit: u64) -> bool {
        has_power(unit, POWER_INSURANCE)
    }
    fn has_paratroopers(&mut self, unit: u64) -> bool {
        has_power(unit, POWER_PARATROOPERS)
    }
    fn camouflage_timing2(&mut self, _unit: u64) -> u32 {
        world_long2(W::kWorldCamouflageTiming as u32)
    }
    fn camouflage_timing(&mut self, _unit: u64) -> u32 {
        world_long(W::kWorldCamouflageTiming as u32)
    }
    fn reset_statistics(&mut self, unit: u64, series: i64) {
        crate::units::player_stats::series(crate::units::rec::unit_player_handle(unit), series as i32).raise(1);
    }
    fn lower_statistics(&mut self, unit: u64, series: i32) {
        crate::units::player_stats::series(crate::units::rec::unit_player_handle(unit), series).lower(1);
    }
    fn post_production_update(&mut self, _unit: u64) {
        post_424();
    }
    fn post_unload_technology(&mut self, unit: u64) {
        let res = with_unit(unit, |u| u.complex.mCurrentResearch).unwrap_or(0);
        preload_post(MediaPost::UnloadTechnology, crate::units::rec::unit_player_handle(unit), res);
    }
    fn post_load_technology(&mut self, unit: u64, technology: i64) {
        preload_post(MediaPost::LoadTechnology, crate::units::rec::unit_player_handle(unit), technology as i32);
    }
    fn continent_category(&mut self, _unit: u64, continent: u64) -> u8 {
        crate::astar::objects::with_continent(continent, |c| c.category).unwrap_or(0)
    }
    fn continent_by_id(&mut self, _unit: u64, continent: u16) -> u64 {
        continent_by_id(continent)
    }
    fn fanaticism_cost(&mut self, _unit: u64) -> f32 {
        ee_data::tables::ee_data_world_entry(W::kWorldFanaticism as u32).mFloatValue
    }
    fn reload_range(&mut self, _unit: u64) -> (f32, f32) {
        let row = ee_data::tables::ee_data_world_entry(W::kWorldReloadTimeRandomRange as u32);
        (row.mFloatValue, row.mFloatValue2)
    }
    fn unload_failed_text(&mut self, unit: u64) -> i32 {
        crate::units::cls_dispatch::unload_failed_text(crate::units::cu_fwd_view::transport_class(unit))
    }
    fn capture_ignore(&mut self, unit: u64, target: u64) {
        crate::combat::cg_query::cgq_capture_ignored(crate::combat::cg_query::EE_COMBAT_XR_IGNORE, unit, target, 0, 0);
    }
    fn continent_non_space(&mut self, unit: u64) -> u16 {
        cm().unit_region_id(unit, PATH_NON_SPACE)
    }
    fn continent_at(&mut self, _unit: u64, other: u64) -> u64 {
        cm().unit_continent_at(other)
    }
    fn map_size(&mut self, _unit: u64, axis: i64) -> u32 {
        map_size(axis)
    }
    fn is_space_map(&mut self, _unit: u64) -> bool {
        is_space_map()
    }
    fn add_event(&mut self, unit: u64, event: i32) {
        let (player, tx, ty) = with_world_unit(unit, |w, u| {
            (crate::units::rec::player_handle_in(w, u.rts.mPlayer), u.rts.mTileX, u.rts.mTileY)
        })
        .unwrap_or_default();
        add_event(player, tx, ty, NO_SOURCE, 2, event);
    }
    fn goal_queue_clear(&mut self, unit: u64, index: usize) {
        crate::units::goals::clear_queue(unit, index);
    }
    fn queue_pop_front_goal(&mut self, unit: u64, index: usize) {
        crate::units::goals::pop_delete_queue(unit, index, true);
    }
    fn waypoint_count(&mut self, unit: u64) -> usize {
        crate::units::waypoints::with_list(unit, |w| w.len()).unwrap_or(0)
    }
    fn copy_waypoints(&mut self, unit: u64, other: u64) {
        if unit != other {
            crate::units::rec::with_units_mut(|units| {
                let Some(src) = units.get_by_handle(other).and_then(|u| u.waypoints.clone()) else { return };
                if let Some(dest) = units.get_by_handle_mut(unit) {
                    dest.waypoints = Some(src);
                }
            });
        }
    }
    fn attack_goal_of(&mut self, _unit: u64, other: u64) -> u64 {
        goal_cast(state(other), K::kGoalAttackUnit)
    }
    fn attack_target_is_this(&mut self, unit: u64, attack: u64) -> bool {
        crate::combat::goal_attack::ee_combat_attack_of(attack).target == unit
    }
    fn ground_goal_of(&mut self, _unit: u64, other: u64) -> u64 {
        goal_cast(state(other), K::kGoalAttackGround)
    }
    fn gather_goal(&mut self, unit: u64) -> u64 {
        goal_cast(state(unit), K::kGoalGather)
    }
    fn find_gather_spot(&mut self, unit: u64, goal: u64) -> bool {
        invoke(goal, crate::units::rust_goal::GoalAction::GatherFindSpot, (unit, 0)) != 0
    }
    fn set_unload_transport(&mut self, unit: u64, goal: u64) {
        invoke(
            goal_cast(goal, K::kGoalUnloadTransport),
            crate::units::rust_goal::GoalAction::UnloadSetTransport,
            (unit, 0),
        );
    }
    fn goal_clone(&mut self, _unit: u64, goal: u64) -> u64 {
        let b1c = crate::units::goal_obj::goal_b1c(goal);
        invoke(goal, crate::units::rust_goal::GoalAction::Clone, (0, u64::from(b1c))) as u64
    }
    fn goal_suits(&mut self, unit: u64, goal: u64) -> bool {
        invoke(goal, crate::units::rust_goal::GoalAction::Suits, (unit, 0)) != 0
    }
    fn goal_start(&mut self, unit: u64, goal: u64) {
        invoke(goal, crate::units::rust_goal::GoalAction::Start, (unit, 0));
    }
    fn abandon_goal(&mut self, unit: u64, index: usize) {
        let g = crate::units::goals::with_queue(unit, 0, |q| q.goal(index)).flatten().unwrap_or(0);
        invoke(g, crate::units::rust_goal::GoalAction::Abandon, (unit, 0));
    }
    fn queue_abandon_front(&mut self, unit: u64, index: usize) {
        let g = crate::units::goals::with_queue(unit, index, |q| q.goal(0)).flatten().unwrap_or(0);
        invoke(g, crate::units::rust_goal::GoalAction::Abandon, (unit, 0));
    }
    fn sight_ready(&mut self, unit: u64) -> bool {
        crate::units::uu_cases::sight_ready(unit) != 0
    }
    fn gate_is_side_part(&mut self, unit: u64) -> bool {
        super::uu_cases::gate_side_part(unit) != 0
    }
    fn free_camera(&mut self, _unit: u64) -> bool {
        free_camera()
    }
    fn create_area_effect(&mut self, unit: u64, template: i64) -> u64 {
        crate::ids::AreaEffectHandle::opt_raw(
            crate::world::game_hooks::area_records()
                .create(template as u32, crate::ids::AreaOwnerHandle::from_raw(unit as usize)),
        ) as u64
    }
    fn unit_model_parts(&mut self, _unit: u64, other: u64) -> usize {
        crate::world::game_hooks::shared().graphics.turret_count(unit_model(other))
    }
    fn graphic_num_parts(&mut self, _unit: u64, other: u64) -> usize {
        crate::world::game_hooks::shared().graphics.turret_count(other)
    }
}
