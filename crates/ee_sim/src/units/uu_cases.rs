//! Unit utility record queries, edits and typed world operations.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![cfg_attr(test, allow(dead_code))] // the hooks are the game hosts' (not(test))
// an arm's constant that is not in scope would bind everything: refuse it
#![deny(non_snake_case, unreachable_patterns)]

use crate::ids::{PlayerHandle, SavedUnitId, UnitHandle};
use crate::units::rec::{player_handle_in, unit_in};
use crate::units::step::UnitStep;
use crate::world::WorldView;
use crate::World;

use super::uu_world_ops::Records;

pub(super) struct View<'w>(pub(super) &'w World);
pub(super) fn read_records_in<R>(
    _owner: &dyn crate::world::game_hooks::GameWorld,
    read: impl FnOnce(&mut View<'_>) -> R,
    sim_world: &crate::World,
) -> R {
    read(&mut View(sim_world))
}

/// Whether visibility updates are permitted during the current phase.
#[cfg(test)]
pub fn sight_updates_enabled_in(owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &crate::World) -> bool {
    read_records_in(owner, |v| v.0.sight_updates_enabled, sim_world)
}

/// Suspend updates during load or editing without changing player visibility.
pub fn set_sight_updates_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    enabled: bool,
    sim_world: &mut crate::World,
) {
    super::eu_more::Game::for_owner(owner).enable_sight(enabled, sim_world);
}

/// Restoring a save writes the same records as normal play. Only the
/// resulting gameplay work (rescaling units or searching a region) differs.
/// Test the published world after the edit, before releasing the borrow.
fn playing(published: Option<WorldView<'_>>, native_restore: bool) -> bool {
    !published.map_or(native_restore, |view| view.loading_saved_game())
}

pub(super) trait Updates: super::eu_more::UnitRecords {
    fn enable_sight(&mut self, enabled: bool, sim_world: &mut crate::World) {
        self.records(|world| world.sight_updates_enabled = enabled, sim_world);
    }
}

impl crate::World {
    pub(super) fn change_footprint(
        &mut self,
        [x, y]: [i32; 2],
        size: i32,
        complex: Option<UnitHandle>,
        add: bool,
    ) -> bool {
        {
            let world = self;
            if let Some(regions) = world.map_mut().and_then(|map| map.unit_regions_mut()) {
                regions.footprint(x, y, size, complex, add);
            }
            add && playing(WorldView::header_of(world), world.native_restore)
        }
    }

    pub(super) fn upgrade_max_hp(&mut self, upgrade: u64, factor: f32) -> Option<f32> {
        if upgrade == 0 {
            return None;
        }
        {
            let world = self;
            let (up, classes) = world.upgrade_and_class_table_mut(upgrade)?;
            let base = classes.get(up.class_id()?)?.fields.mHitPoints;
            let ratio = super::uu_body::raise_max_hp(base, &mut up.fields.mMaxHitPoints, factor)?;
            playing(WorldView::header_of(world), world.native_restore).then_some(ratio)
        }
    }
}

impl<T: super::eu_more::UnitRecords> Updates for T {}

/// Scenario callbacks can replace a unit between each edit. Follow the
/// current player bucket, including when only installed seats exist.
pub(crate) fn scenario_unit_in(world: &World, id: u32) -> Option<UnitHandle> {
    match crate::world::WorldView::header_of(world) {
        Some(view) => crate::units::uu_cases::world_unit_in_view(world, view, id),
        None => {
            let id = crate::ids::SavedUnitId::new(id);
            id.player()
                .and_then(|slot| world.player(slot))
                .and_then(|p| crate::units::player_units::player_unit_in(world, p.handle(), id.raw()))
                .and_then(crate::world::Unit::key)
        }
    }
}

/// Saved path walkers and ordered groups use the same player bucket.
/// A staged live map is not enough to admit a headerless player lookup.
pub(crate) fn saved_order_unit(world: &World, id: u32) -> Option<UnitHandle> {
    if super::rec::standalone_orders(world) {
        scenario_unit_in(world, id)
    } else {
        world_unit_in(world, id)
    }
}

/// Resolve the RTS id via its owning player's hash bucket. During reload the
/// header may point at a staged player, so use the actual slot in mPlayers.
pub fn world_unit_in(w: &World, id: u32) -> Option<UnitHandle> {
    let view = crate::world::WorldView::header_of(w)?;
    world_unit_in_view(w, view, id)
}

pub(crate) fn world_unit_in_view(w: &World, view: crate::world::WorldView<'_>, id: u32) -> Option<UnitHandle> {
    let index = (id >> 24) as usize;
    if index as u64 >= view.num_players() {
        return None;
    }
    let player = view.in_arena(w).player(index)?;
    let bucket = player.player().buckets[id as usize & 0x7f];
    crate::units::player_units::find_bucket_unit(w.units(), bucket, id)
}

impl View<'_> {
    pub(super) fn sight_source(&self, handle: Option<UnitHandle>) -> Option<(Option<PlayerHandle>, f32)> {
        if !self.0.sight_updates_enabled {
            return None;
        }
        let unit = crate::world::UnitView::from_world_handle(self.0, handle)?;
        let player = unit.player_in(self.0)?;
        if !player.save_vis_map() {
            return None;
        }
        let radius = crate::units::unit_geom::line_of_sight(&unit);
        (radius > 0.).then_some((PlayerHandle::from_u64(player.handle()), radius))
    }
    pub(super) fn gate_side_part(&self, a: Option<UnitHandle>) -> bool {
        unit_in(self.0, a).is_some_and(|u| {
            u.complex.mPreviousPart.is_some()
                && u.complex
                    .mNextPart
                    .is_none_or(|id| self.0.units().get(id).is_some_and(|next| next.complex.mNextPart.is_none()))
        })
    }
    fn class(&self, unit: Option<UnitHandle>) -> Option<&crate::world::unit_class::UnitClass> {
        self.0.class(unit_in(self.0, unit)?.unit.mUnitClass?)
    }
    fn stats(&self, unit: Option<UnitHandle>) -> Option<&crate::world::unit_class_upgrade::UnitClassUpgrade> {
        self.0.upgrade(unit_in(self.0, unit)?.unit.mStats)
    }
    fn complex_record(&self, unit: Option<UnitHandle>) -> Option<&crate::world::Unit> {
        self.0.units().get(unit_in(self.0, unit)?.unit.mComplexUnit?)
    }
}
pub(super) fn unit_position_in(w: &crate::World, u: &crate::world::Unit) -> [f32; 3] {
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

/// `uc_rest::last_linked` only follows next-part links. A stale id resolves
/// to a null handle and ends the walk just like a missing link.
pub(super) fn linked_tail_in<'a>(world: &'a crate::World, mut part: &'a crate::world::Unit) -> &'a crate::world::Unit {
    while let Some(next) = part.complex.mNextPart.and_then(|id| world.units().get(id)) {
        part = next;
    }
    part
}

fn gate_tail<'a>(world: &'a World, unit: &'a crate::world::Unit) -> &'a crate::world::Unit {
    let head = crate::units::cu_inline::outermost_carrier(world.units(), unit);
    linked_tail_in(world, head)
}

/// The second endpoint starts a fresh traversal from the first. A detached
/// carrier need not lead to the original tail during a gate replacement.
pub(super) fn gate_candidates(
    world: &World,
    link: &crate::world::Unit,
    attacker: Option<UnitHandle>,
) -> [(Option<UnitHandle>, f32); 2] {
    let first = gate_tail(world, link).complex.mPreviousPart.and_then(|id| world.units().get(id));
    let second = first.map(|part| gate_tail(world, part));
    let point = |u: &crate::world::Unit| {
        let m = &u.physical_model.location.m;
        [m[0][3], m[1][3]]
    };
    let origin = world.units().get_by_handle(attacker).map(point).unwrap_or_default();
    [first, second].map(|part| {
        let to = part.map(point).unwrap_or_default();
        (part.and_then(crate::world::Unit::key), super::u12a_small::distance_squared(origin, to))
    })
}

/// Resolve the unit's tile and the observer under the same borrow.
pub(super) struct Visibility(pub Option<UnitHandle>);
impl crate::units::player::PlayerQuery for Visibility {
    type Output = u32;
    fn read(self, w: &crate::World, player: Option<crate::ids::PlayerHandle>) -> u32 {
        let pid = w
            .player_id_of_addr(PlayerHandle::opt_raw(player))
            .and_then(|id| w.player(id))
            .map_or(0, |pl| pl.raw_id() as usize);
        w.units()
            .get_by_handle(self.0)
            .and_then(|u| w.map()?.tile_at_pos(u.rts.mTile?))
            .map_or(0, |tile| tile.visibility(pid))
    }
}

impl View<'_> {
    fn graphic_handle(&self, unit: Option<UnitHandle>) -> u64 {
        super::rec::unit_and_class_in(self.0, unit)
            .map_or(0, |(record, class)| super::uu_body::linked_graphic(self.0, record, class).raw() as u64)
    }
}

impl Records for View<'_> {
    fn top_point(&mut self, unit: Option<UnitHandle>) -> Option<[f32; 3]> {
        self.0.graphics().top_point(self.graphic_handle(unit))
    }
    fn box_top(&mut self, unit: Option<UnitHandle>) -> [f32; 3] {
        let handle = self.graphic_handle(unit);
        let complex = self.complex_record(unit);
        let animation = complex.map_or(0, |u| u.complex.mAnimation as usize);
        let frame = complex.map_or(0, |u| u.physical_model.frame);
        self.0.graphics().lookup(handle as usize).map_or([0.; 3], |row| row.box_top(animation, frame))
    }
    fn tile_visibility(&mut self, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> u32 {
        use crate::units::player::PlayerQuery;
        Visibility(unit).read(self.0, player)
    }

    fn gate_positions(&mut self, gate: Option<UnitHandle>) -> [[f32; 3]; 2] {
        let Some(unit) = self.0.units().get_by_handle(gate) else { return [[0.; 3]; 2] };
        let tail = gate_tail(self.0, unit);
        let carrier = tail.complex.mPreviousPart.and_then(|id| self.0.units().get(id));
        [carrier.map_or([0.; 3], |u| unit_position_in(self.0, u)), unit_position_in(self.0, tail)]
    }
    fn unit_id(&mut self, unit: Option<UnitHandle>) -> i32 {
        if unit.is_none() {
            return -2;
        }
        unit_in(self.0, unit).map_or(0, |u| u.rts.mUnitID as i32)
    }
    fn space_wall_available(&mut self, player: Option<PlayerHandle>) -> bool {
        crate::units::tech_cases::space_wall_available(self.0, player)
    }
    fn class_type(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.class(unit).map_or(0, |c| c.fields.mUnitType as i32)
    }
    fn deletable(&mut self, unit: Option<UnitHandle>) -> bool {
        self.class(unit).is_some_and(|c| c.fields.mIsDeletable)
    }
    fn resource_amount(&mut self, unit: Option<UnitHandle>) -> i32 {
        unit_in(self.0, unit).map_or(0, |u| u.unit.mResourceAmount as i32)
    }
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        unit_in(self.0, unit).and_then(|u| u.unit.mComplexUnit.and_then(|id| self.0.units().key_of(id)))
    }
    fn player(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(player_handle_in(self.0, unit_in(self.0, unit).and_then(|u| u.rts.mPlayer)) as u64)
    }
    fn transport_capacity(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.class(unit).map_or(0, |c| c.fields.mTransportCapacity as i32)
    }
    fn cargo_room(&mut self, unit: Option<UnitHandle>) -> i32 {
        unit_in(self.0, unit).map_or(0, |u| u.complex.mCargoRoom as i32)
    }
    fn is_wall_not_tower(&mut self, unit: Option<UnitHandle>) -> bool {
        self.class(unit).is_some_and(|c| c.fields.mIsWall && !c.fields.mIsTower)
    }
    fn max_hit_points(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.stats(unit).map_or(0, |s| s.fields.mMaxHitPoints as i32)
    }
    fn paid(&mut self, unit: Option<UnitHandle>) -> bool {
        unit_in(self.0, unit).is_some_and(|u| u.complex.mIsPaidFor)
    }
    fn category(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.class(unit).map_or(0, |c| c.fields.mCategory as i32)
    }
    fn complex_built(&mut self, unit: Option<UnitHandle>) -> bool {
        self.complex_record(unit).is_some_and(|u| u.complex.mIsBuilt)
    }
    fn unit_under_mouse(&mut self) -> Option<SavedUnitId> {
        self.0.editor.unit_under_mouse
    }
    fn world_unit(&mut self, id: SavedUnitId) -> Option<UnitHandle> {
        world_unit_in(self.0, id.raw())
    }
    fn type_weight(&mut self, kind: i32) -> i32 {
        let classes = self.0.unit_classes();
        usize::try_from(kind)
            .ok()
            .and_then(|i| classes.handle_at(i))
            .and_then(|h| classes.by_handle(h))
            .map_or(0, |c| c.fields.mWeight as i32)
    }
    fn type_can_enter(&mut self, unit: Option<UnitHandle>, kind: i32) -> bool {
        let first = u16::try_from(kind).ok().and_then(|i| self.0.class(crate::ids::ClassId::new(i)));
        match (first, self.class(unit)) {
            (Some(first), Some(second)) => crate::units::cls_answers::can_enter(&first.fields, &second.fields),
            _ => false,
        }
    }
    fn stats_scale(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.stats(unit).map_or(0., |s| s.fields.mScale)
    }
    fn complex_hp(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.complex_record(unit).map_or(0., |u| u.unit.mHitPoints as f32)
    }
    fn complex_max_hp(&mut self, unit: Option<UnitHandle>) -> f32 {
        let complex = self.complex(unit);
        self.stats(complex).map_or(0., |s| s.fields.mMaxHitPoints as f32)
    }
    fn position(&mut self, unit: Option<UnitHandle>) -> [f32; 3] {
        unit_in(self.0, unit).map(|u| unit_position_in(self.0, u)).unwrap_or_default()
    }
    fn hit_points(&mut self, unit: Option<UnitHandle>) -> i32 {
        unit_in(self.0, unit).map_or(0, |u| u.unit.mHitPoints as i32)
    }
    fn has_complex(&mut self, unit: Option<UnitHandle>) -> bool {
        unit_in(self.0, unit).is_some_and(|u| u.unit.mComplexUnit.is_some())
    }
    fn is_ambient(&mut self, unit: Option<UnitHandle>) -> bool {
        use crate::units::kinds::{EE_CLASS_KIND_AMBIENT, EE_UNIT_CLASS_KINDS};
        self.class(unit)
            .and_then(|c| EE_UNIT_CLASS_KINDS.get(c.fields.mCategory as usize))
            .is_some_and(|k| k & EE_CLASS_KIND_AMBIENT != 0)
    }
    fn scale(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.complex_record(unit).map_or(1., |u| u.physical_model.scale)
    }
    fn apply(&mut self, unit: Option<UnitHandle>, point: [f32; 3]) -> [f32; 3] {
        use ee_base::math::types::{Ge3DPoint, GeTransformation};
        let m = self.complex_record(unit).map(|u| u.physical_model.location.m).unwrap_or_default();
        let p = GeTransformation { m }.apply_point(Ge3DPoint::new(point[0], point[1], point[2]));
        [p.x, p.y, p.z]
    }
}

impl UnitStep<'_> {
    /// Only placed sites are paid. Resolve the complex unit after payment
    /// callbacks, using its generation even if the source is a simple part.
    pub(super) fn pay_placed_site(self) {
        let Some(source) = self.key.and_then(|id| self.world.units().get(id)) else { return };
        if source.rts.mTileNode.is_none() {
            return;
        }
        let complex = source.unit.mComplexUnit;
        if let Some(site) = complex.and_then(|id| self.world.units_mut().get_mut(id)) {
            site.complex.mIsPaidFor = true;
        }
    }

    fn ensure_paid(self) {
        if !View(self.world).paid(self.handle) {
            if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
                unit.complex.mIsPaidFor = true;
            }
        }
    }

    /// The checks and the resource write have no intervening game calls.
    /// Both kill callbacks run after releasing this borrow.
    pub(super) fn prepare_ambient_removal(self) -> bool {
        let Some(has_resource) = super::uu_world_ops::ambient_resource(&mut View(self.world), self.handle) else {
            return false;
        };
        if has_resource {
            let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return false };
            unit.unit.mResourceAmount = 0;
        }
        true
    }
}

/// The two attachment sites use different success conditions. The market
/// records a successful zero handle while a wall requires a real graphic.
#[derive(Clone, Copy)]
pub(super) enum UnitGraphic {
    Cloak,
    EnergyWall { gate: bool },
}

impl UnitGraphic {
    fn change(self, created: crate::world::effects::EffectCreated) -> Option<super::uc_body::UnitEdit> {
        use super::uc_body::UnitEdit;
        match self {
            Self::Cloak => (created.result == 0).then_some(UnitEdit::Cloaked(created.handle.0)),
            Self::EnergyWall { .. } => (!created.handle.is_none()).then_some(UnitEdit::FireEffect(created.handle.0)),
        }
    }

    fn id(self) -> crate::game_ids::EEGraphicEffectID {
        use crate::game_ids::EEGraphicEffectID::*;
        match self {
            Self::Cloak => kGraphicEffectMarketTicketTape,
            Self::EnergyWall { gate: true } => kGraphicEffectSpaceGateEnergyWall,
            Self::EnergyWall { gate: false } => kGraphicEffectSpaceWallEnergyWall,
        }
    }

    #[cfg(not(test))]
    pub(super) fn create(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        Installation::Graphic(self).run(owner, unit, sim_world);
    }
}

#[cfg(not(test))]
enum Installation {
    Graphic(UnitGraphic),
    Wall { completed_by: Option<u64> },
}

#[cfg(not(test))]
impl Installation {
    /// Reserve the graphic with the wall eligibility check. A created effect
    /// can replace the unit during delivery, so commit its handle by generation.
    fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let mut first = true;
        let mut pending: Option<(Attachment, super::uc_body::UnitEdit)> = None;
        while owner.update_in(sim_world, |world| {
            if std::mem::take(&mut first) {
                let graphic = match self {
                    Self::Graphic(graphic) => Some(graphic),
                    Self::Wall { completed_by } => completed_by
                        .filter(|&player| {
                            super::uu_world_ops::needs_energy_wall(
                                &mut View(world),
                                unit,
                                PlayerHandle::from_u64(player),
                            )
                        })
                        .map(|_| UnitGraphic::EnergyWall { gate: false }),
                };
                if let Some(graphic) = graphic {
                    let (target, created) = Attachment::reserve(UnitStep::for_tick(world, unit), graphic.id());
                    pending = graphic.change(created).map(|change| (target, change));
                    if world.has_outputs() {
                        return pending.is_some() || matches!(self, Self::Wall { .. });
                    }
                }
            }
            if let Some((target, change)) = pending.take() {
                target.commit(world, change);
                if world.has_outputs() {
                    return matches!(self, Self::Wall { .. });
                }
            }
            if let Self::Wall { completed_by } = self {
                if let Some(unit) = unit.filter(|_| completed_by.is_none() && View(world).is_wall_not_tower(unit)) {
                    crate::units::player_lists::register_site(world, unit);
                }
                UnitStep::for_tick(world, unit).ensure_paid();
            }
            false
        }) {}
    }
}

/// Capture the generation and graphic library together. Delivering the effect
/// can retire a unit and reuse its address before the handle is committed.
pub struct Attachment {
    unit: Option<UnitHandle>,
    generation: Option<crate::ids::UnitId>,
    effects: std::sync::Arc<crate::world::graphic_effects::GraphicEffects>,
}

impl Attachment {
    pub(super) fn capture(world: &World, unit: Option<UnitHandle>) -> Self {
        Self { unit, generation: world.units().id_of_handle(unit), effects: world.shared.graphic_effects.clone() }
    }
    #[cfg(not(test))]
    pub(super) fn emit(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        id: crate::game_ids::EEGraphicEffectID,
        keep: bool,
        sim_world: &mut crate::World,
    ) {
        super::host_fwd::emit_unit_effect(owner, self.unit, self.effects.get(id as u32) as u64, keep, sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn reserve(
        step: super::step::UnitStep<'_>,
        id: crate::game_ids::EEGraphicEffectID,
    ) -> (Self, crate::world::effects::EffectCreated) {
        let target =
            Self { unit: step.handle, generation: step.key, effects: step.world.shared.graphic_effects.clone() };
        let request = super::host_fwd::unit_request(step.handle, target.effects.get(id as u32) as u64, false);
        (target, step.world.create_effect(request))
    }

    pub(super) fn commit(self, world: &mut crate::World, change: super::uc_body::UnitEdit) {
        if let Some(unit) = self.generation.and_then(|id| world.units().key_of(id)) {
            change.apply_in(world, unit);
        }
    }
}

impl super::uu_world::DepositReader for View<'_> {
    type Target = Attachment;
    fn deposit_site(
        &mut self,
        container: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> super::uu_world::DepositSite {
        let factor = crate::world::view::game_variant(self.0).unwrap_or_default().mDepositFactor;
        super::uu_world::DepositSite { factor, unit: super::uu::unit_record(self.0, container) }
    }
    fn last_resource(&mut self, unit: Option<UnitHandle>) -> (Option<UnitHandle>, Self::Target) {
        let resource = unit_in(self.0, unit).and_then(|u| self.0.units().key_of_opt(u.complex.mLastResource));
        (resource, Attachment::capture(self.0, unit))
    }
    fn distance_squared_to_unit(&mut self, complex: Option<UnitHandle>, other: Option<UnitHandle>) -> f32 {
        super::unit_geom::distance_squared_to_unit_of_in(self.0, complex, other)
    }
}

#[cfg(not(test))]
pub(crate) struct OwnedOps<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::units::host_fwd;
    impl crate::units::uu_world_ops::UuOps for OwnedOps<'_> {
        fn read<R>(&mut self, f: impl FnOnce(&mut dyn Records) -> R, sim_world: &crate::World) -> R {
            read_records_in(self.0, |view| f(view), sim_world)
        }
        fn add_build_target(
            &mut self,
            unit: Option<UnitHandle>,
            piece: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::cu_cargo::add_build_target(
                &mut crate::units::cu_body::game::Game::for_owner(self.0),
                unit,
                piece,
                sim_world,
            );
        }
        fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::cu_life::clear_goals(
                &mut crate::units::cu_body::game::Game::for_owner(self.0),
                unit,
                0,
                sim_world,
            );
        }
        fn start_idle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::cu_body::start_action(
                &mut crate::units::cu_body::game::Game::for_owner(self.0),
                unit,
                crate::unit_ids::EEUnitActionID::kActionIdle as i64,
                sim_world,
            );
        }
        fn action_changed(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::uck_kinds::game::current_action(self.0, unit, false, sim_world);
        }
        fn kill(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::unit_calls::game::kill_for(self.0, unit, false, false, false, sim_world);
        }
        fn player_kill(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            if let Some(dead) = unit {
                let player = crate::units::player_units::Roster::OwnerOf(unit);
                crate::units::player_units::kill_unit(self.0, player, dead, false, sim_world);
            }
        }
        fn step_aside(&mut self, movement: crate::units::uu_world::SiteMove, sim_world: &mut crate::World) {
            crate::units::cu_life::game::ee_units_cu_step_aside(
                self.0,
                movement.complex,
                (movement.player, movement.class),
                (i64::from(movement.at[0]), i64::from(movement.at[1])),
                movement.force,
                sim_world,
            );
        }
        fn create_unit(
            &mut self,
            class: Option<crate::ids::UnitClassHandle>,
            player: Option<PlayerHandle>,
            x: i32,
            y: i32,
            foundation: bool,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            crate::units::uck_dispatch::game::create_wall(self.0, class, player, [x, y], foundation, sim_world)
        }
        fn set_hit_points(&mut self, unit: Option<UnitHandle>, amount: i32, sim_world: &mut crate::World) {
            crate::units::eu_body::game::set_hit_points_in(self.0, unit, i64::from(amount), sim_world);
        }
        fn add_unseen(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            use crate::units::dm_body;
            if let Some(unit) = unit {
                dm_body::add_for_unseen_unit(&mut dm_body::game::Game::for_owner(self.0), unit, sim_world);
            }
        }
        fn pay(
            &mut self,
            class: Option<crate::ids::UnitClassHandle>,
            player: Option<PlayerHandle>,
            sim_world: &mut crate::World,
        ) {
            if let Some(player) = player {
                host_fwd::pay_class(self.0, player, class, sim_world);
            }
        }
        fn finish_wall(&mut self, unit: Option<UnitHandle>, completed_by: Option<u64>, sim_world: &mut crate::World) {
            Installation::Wall { completed_by }.run(self.0, unit, sim_world);
        }
        fn shape_new_wall(
            &mut self,
            piece: Option<UnitHandle>,
            [x, y]: [i32; 2],
            corner: i32,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            let shape = read_records_in(
                self.0,
                |view| {
                    let complex = view.complex(piece);
                    let raised = view.0.map().map_or(0, |m| m.raised_corners(x as u32, y as u32));
                    crate::units::uu_ffi::WallShape::read(view.0, complex, raised)
                },
                sim_world,
            );
            shape.apply(self.0, corner, sim_world)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{player::Player, unit::Unit, unit_class::UnitClass, unit_class_upgrade::UnitClassUpgrade};

    #[test]
    fn only_saved_game_restoration_suppresses_followup_work() {
        let mut published = crate::world::view_tests::FakeWorld::default();
        assert!(playing(None, false));
        assert!(!playing(None, true));
        assert!(playing(Some(WorldView::fixture(&published)), false));
        published.fields.mLoadingSavedGame = true;
        assert!(!playing(Some(WorldView::fixture(&published)), false));
    }

    #[test]
    fn sight_requires_the_owner_radius_and_this_world_enabled() {
        let sim_world = &mut crate::World::new();
        let mut w = World::new();
        let id = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mSaveVisMap = true;
        w.set_player(id, player);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mPlayer = Some(id);
        unit.complex.mSight = 3.0;
        let (uid, handle) = w.units_mut().insert_unit(unit, true);
        assert_eq!(View(&w).sight_source(Some(handle)), Some((PlayerHandle::from_u64(w.player_handle(id)), 3.)));
        w.enable_sight(false, sim_world);
        assert_eq!(View(&w).sight_source(Some(handle)), None);
        assert!(World::new().sight_updates_enabled);
        w.enable_sight(true, sim_world);
        w.player_mut(id).unwrap().rts.mSaveVisMap = false;
        assert_eq!(View(&w).sight_source(Some(handle)), None);
        w.player_mut(id).unwrap().rts.mSaveVisMap = true;
        w.units_mut().get_mut(uid).unwrap().complex.mSight = 0.0;
        assert_eq!(View(&w).sight_source(Some(handle)), None);
    }

    #[test]
    fn only_live_placed_sites_and_deletable_ambient_objects_are_changed() {
        use crate::units::kinds::{EE_CLASS_KIND_AMBIENT, EE_UNIT_CLASS_KINDS};
        let mut w = World::new();
        let class = ClassId::new(4);
        let mut c = UnitClass::new();
        c.fields.mCategory = EE_UNIT_CLASS_KINDS.iter().position(|k| k & EE_CLASS_KIND_AMBIENT != 0).unwrap() as u32;
        c.fields.mIsDeletable = false;
        c.fields.mUnitType = 0;
        w.unit_classes_mut().insert(class, c);
        let (source, a) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let (site, b) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let u = w.units_mut().get_mut(source).unwrap();
        u.unit.mUnitClass = Some(class);
        u.unit.mComplexUnit = Some(site);
        u.unit.mResourceAmount = 27;
        UnitStep::new(&mut w, a, false).pay_placed_site();
        assert!(!View(&w).paid(Some(b)));
        w.units_mut().get_mut(source).unwrap().rts.mTileNode = crate::ids::TileNodeHandle::from_u64(source.to_raw());
        let mut pending = crate::units::player_units::PendingCursor::construction(Some(a));
        assert_eq!(pending.next(&mut w, PlayerHandle::fixture(999)), None);
        assert!(View(&w).paid(Some(b)));
        w.units_mut().get_mut(site).unwrap().complex.mIsPaidFor = false;
        assert_eq!(pending.next(&mut w, PlayerHandle::fixture(999)), None);
        assert!(!View(&w).paid(Some(b)));
        w.units_mut().remove(site);
        let (_, replacement) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        UnitStep::new(&mut w, a, false).pay_placed_site();
        assert!(!View(&w).paid(Some(replacement)));
        assert!(!UnitStep::new(&mut w, a, false).prepare_ambient_removal());
        assert_eq!(View(&w).resource_amount(Some(a)), 27);
        w.class_mut(class).unwrap().fields.mIsDeletable = true;
        assert!(UnitStep::new(&mut w, a, false).prepare_ambient_removal());
        assert_eq!(View(&w).resource_amount(Some(a)), 0);
    }

    #[test]
    fn gate_spots_and_attack_distances_resolve_the_same_live_parts() {
        let mut w = World::new();
        let (a, carrier) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let (b, tail) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let u = w.units_mut().get_mut(a).unwrap();
        u.complex.mNextPart = Some(b);
        u.unit.mComplexUnit = Some(a);
        u.physical_model.location.m[0][3] = 5.;
        let v = w.units_mut().get_mut(b).unwrap();
        v.complex.mPreviousPart = Some(a);
        v.unit.mComplexUnit = Some(b);
        v.physical_model.location.m[0][3] = 8.;
        v.physical_model.location.m[1][3] = 4.;
        assert_eq!(View(&w).gate_positions(Some(tail)), [[5., 0., 0.], [8., 4., 0.]]);
        assert_eq!(
            gate_candidates(&w, w.units().get(b).unwrap(), Some(carrier)),
            [(Some(carrier), 0.), (Some(tail), 25.)]
        );
        w.units_mut().remove(a);
        w.units_mut().insert(Box::new(Unit::new(true)), true);
        assert_eq!(View(&w).gate_positions(Some(tail)), [[0.; 3], [8., 4., 0.]]);
        assert_eq!(gate_candidates(&w, w.units().get(b).unwrap(), Some(tail)), [(None, 80.); 2]);
    }

    #[test]
    fn cloak_replacement_uses_the_result_even_when_the_handle_disagrees() {
        use crate::units::uc_body::UnitEdit;
        use crate::world::effects::{EffectCreated, EffectHandle};
        let missing = EffectCreated { result: 0, handle: EffectHandle::NONE };
        let rejected = EffectCreated { result: 10, handle: EffectHandle(8) };
        assert_eq!(UnitGraphic::Cloak.change(missing), Some(UnitEdit::Cloaked(0)));
        assert_eq!(UnitGraphic::Cloak.change(rejected), None);
        assert_ne!(UnitGraphic::EnergyWall { gate: true }.id(), UnitGraphic::EnergyWall { gate: false }.id());
        for gate in [false, true] {
            let wall = UnitGraphic::EnergyWall { gate };
            assert_eq!(wall.change(missing), None);
            assert_eq!(wall.change(rejected), Some(UnitEdit::FireEffect(8)));
        }
    }

    #[test]
    fn attachment_result_cannot_write_into_a_reused_unit_address() {
        use crate::units::uc_body::UnitEdit;
        let mut world = World::new();
        let (first, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        Attachment::capture(&world, Some(unit)).commit(&mut world, UnitEdit::Cloaked(14));
        let target = Attachment::capture(&world, Some(unit));
        let retired = world.units_mut().remove(first).unwrap();
        let (second, address) = world.units_mut().insert_unit(retired.unit, true);
        assert_eq!(address, unit);
        assert_ne!(first, second);
        target.commit(&mut world, UnitEdit::Cloaked(31));
        assert_eq!(world.units().get(second).unwrap().complex.mCloaked, 14);
    }

    #[test]
    fn linked_records_and_edits_stay_in_the_supplied_world() {
        use crate::units::uu_body::Placement;
        let mut w = World::new();
        let class = ClassId::new(4);
        let mut c = UnitClass::new();
        c.fields.mMinRange = 12.5;
        c.fields.mHitPoints = 20;
        c.fields.mIsWall = true;
        c.fields.mIsTower = false;
        w.unit_classes_mut().insert(class, c);
        let stats = w.register_upgrade(UnitClassUpgrade::new(Some(class)));
        let (first, a) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let (second, b) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let u = w.units_mut().get_mut(first).unwrap();
        u.unit.mUnitClass = Some(class);
        u.unit.mComplexUnit = Some(second);
        u.complex.mNextPart = Some(second);
        u.rts.mUnitID = u32::MAX;
        let v = w.units_mut().get_mut(second).unwrap();
        v.unit.mHitPoints = 15;
        v.unit.mStats = Some(stats);
        v.complex.mPreviousPart = Some(first);
        v.complex.mIsBuilt = true;
        v.complex.mAnimation = 7;
        v.complex.mGarrisonCount = 2;
        v.complex.mGarrisonPopulation = 5;
        let hp = &mut w.upgrade_mut(stats).unwrap().fields.mMaxHitPoints;
        *hp = 50;
        assert_eq!(w.upgrade_max_hp(0, 0.5), None);
        assert_eq!(w.upgrade_max_hp(stats.raw_u64(), 0.5), Some(1.2));
        assert_eq!(w.upgrade(stats).unwrap().fields.mMaxHitPoints, 60);
        assert!(!w.change_footprint([2, 3], 1, Some(b), false));
        assert!(w.change_footprint([2, 3], 1, Some(b), true));
        UnitStep::new(&mut w, b, false).ensure_paid();
        use crate::units::cu_records::{Change, Field as UnitField};
        Change::Field(UnitField::ClearGarrison).apply(&mut w, Some(b));
        let garrison = &w.units().get(second).unwrap().complex;
        assert_eq!((garrison.mGarrisonCount, garrison.mGarrisonPopulation), (0, 0));
        assert!(View(&w).paid(Some(b)));
        use super::super::uu_body::ClassSummary;
        let profile = ClassSummary::read(ClassSummary::slot(4).unwrap().resolve(&w).unwrap());
        assert_eq!(
            profile.handle,
            Some(w.class(unit_in(&w, a).unwrap().unit.mUnitClass.unwrap()).unwrap().as_handle())
        );
        assert!(profile.wall);
        let searcher = unit_in(&w, a).unwrap();
        assert_eq!(
            super::super::uu_search::search_stats(&w, searcher, w.class(searcher.unit.mUnitClass.unwrap())).min_range,
            12.5
        );
        assert!(View(&w).is_wall_not_tower(Some(a)));
        assert_eq!(unit_in(&w, a).unwrap().rts.mUnitID, u32::MAX);
        assert_eq!(View(&w).unit_id(Some(a)), -1);
        assert_eq!(View(&w).unit_id(None), -2);
        assert!(!View(&w).gate_side_part(Some(a)));
        assert!(View(&w).gate_side_part(Some(b)));
        assert_eq!(Placement::read(&w, Some(a)).next, Some(b));
        assert_eq!(Placement::read(&w, Some(b)).previous, Some(a));
        assert!(View(&w).complex_built(Some(a)));
        assert_eq!(View(&w).complex_hp(Some(a)), 15.);
        use super::super::uu_body::{wall_state, WallState};
        let mut gate = UnitClass::new();
        gate.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryGate as u32;
        assert_eq!(wall_state(&w, searcher, w.class(class).unwrap()), Some(WallState::Animation(7)));
        assert_eq!(wall_state(&w, searcher, &gate), Some(WallState::GateCommand(0)));
        assert_eq!(View(&w).complex_max_hp(Some(a)), 60.);
        assert_eq!(crate::units::uu_body::Health::read(&w, Some(b)).fraction(), 0.25);
        w.units_mut().remove(second);
        UnitStep::new(&mut w, b, false).ensure_paid();
        assert!(View(&w).has_complex(Some(a)));
        assert_eq!(View(&w).complex(Some(a)), None);
        assert_eq!(View(&w).complex_max_hp(Some(a)), 0.);
        assert_eq!(wall_state(&w, unit_in(&w, a).unwrap(), w.class(class).unwrap()), Some(WallState::Animation(0)));
        assert!(!View(&w).paid(Some(b)));
        assert!(super::super::uu_body::ClassSummary::slot(-1).is_none());
    }

    #[test]
    fn search_follows_tile_node_links_in_both_directions() {
        use crate::world::unit::{Before, RtsUnitLink};
        let mut w = World::new();
        let (id, unit) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        assert_eq!(super::super::uu_search::neighbors(w.units(), Some(unit)), RtsUnitLink::default());
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
        let link = RtsUnitLink { next: UnitHandle::from_raw(0x100), prev: Some(Before::Head) };
        u.tile_node = Some(link);
        assert_eq!(super::super::uu_search::neighbors(w.units(), Some(unit)), link);
        w.units_mut().remove(id);
        assert_eq!(super::super::uu_search::neighbors(w.units(), Some(unit)), RtsUnitLink::default());
    }

    #[test]
    fn enemy_uses_the_observers_flags_and_the_others_player_id() {
        let mut w = World::new();
        let mut make = |id: u8| {
            let pid = PlayerId::new(id).unwrap();
            let mut p = Box::new(Player::new());
            p.rts.mPlayerID = u32::from(id);
            p.saved.mEnemies[2] = 1;
            p.saved.mEnemies[0] = 1;
            w.set_player(pid, p);
            let mut u = Box::new(Unit::new(true));
            u.rts.mPlayer = Some(pid);
            w.units_mut().insert(u, true).1
        };
        let a = make(1);
        let b = make(2);
        let n = make(0);
        use super::super::uu_search::candidate;
        let nature = candidate(&w, unit_in(&w, a).unwrap(), unit_in(&w, n));
        assert!(nature.enemy && nature.nature);
        assert!(candidate(&w, unit_in(&w, a).unwrap(), unit_in(&w, b)).enemy);
        assert!(!candidate(&w, unit_in(&w, b).unwrap(), unit_in(&w, a)).enemy);
        assert!(!candidate(&w, unit_in(&w, a).unwrap(), unit_in(&w, None::<crate::ids::UnitHandle>)).enemy);
        assert!(!candidate(&w, unit_in(&w, b).unwrap(), unit_in(&w, b)).enemy);
    }

    #[test]
    fn read_records_in_and_sight_switches_isolate_two_independent_worlds() {
        use crate::world::game_hooks::{GameWorld, WorldAccess};
        use std::panic::Location;
        use std::sync::Mutex;

        struct LocalOwner(Mutex<WorldAccess>);
        impl GameWorld for LocalOwner {
            fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                self.0.try_lock().expect("non-reentrant read").read(caller, f);
            }
            fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                self.0.try_lock().expect("non-reentrant write").write(caller, f);
            }
        }

        let make_owner = |sight: f32, resource_amount: i32| {
            let mut w = World::new();
            let pid = PlayerId::new(1).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = 1;
            player.rts.mSaveVisMap = true;
            w.set_player(pid, player);

            let mut res = Box::new(Unit::new(true));
            res.unit.mResourceAmount = resource_amount;
            let (res_id, res_handle) = w.units_mut().insert(res, true);

            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mPlayer = Some(pid);
            u.rts.mUnitID = 0x0100_0007;
            u.complex.mSight = sight;
            u.complex.mLastResource = Some(res_id);
            let (uid, uhandle) = w.units_mut().insert(u, true);
            w.units_mut().get_mut(uid).unwrap().unit.mComplexUnit = Some(uid);

            (LocalOwner(Mutex::new(WorldAccess::new(w))), uid, uhandle, res_id, res_handle)
        };

        let (owner_a, uid_a, u_a, res_id_a, res_a) = make_owner(5.0, 111);
        let (owner_b, uid_b, u_b, res_id_b, res_b) = make_owner(0.0, 222);
        assert_eq!(uid_a, uid_b);
        assert_eq!(res_id_a, res_id_b);

        assert!((&owner_a as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| sight_updates_enabled_in(&owner_a, sim_world)));
        assert!((&owner_b as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| sight_updates_enabled_in(&owner_b, sim_world)));
        assert_eq!(
            (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| read_records_in(
                &owner_a,
                |r| r.sight_source(UnitHandle::from_u64(u_a)).map(|(_, radius)| radius),
                sim_world
            )),
            Some(5.)
        );
        assert_eq!(
            (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| read_records_in(
                &owner_b,
                |r| r.sight_source(UnitHandle::from_u64(u_b)),
                sim_world
            )),
            None
        );

        // Disabling sight updates in world A leaves world B enabled.
        (&owner_a as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| set_sight_updates_in(&owner_a, false, sim_world));
        assert!(!(&owner_a as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| sight_updates_enabled_in(&owner_a, sim_world)));
        assert!((&owner_b as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| sight_updates_enabled_in(&owner_b, sim_world)));
        assert_eq!(
            (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| read_records_in(
                &owner_a,
                |r| r.sight_source(UnitHandle::from_u64(u_a)),
                sim_world
            )),
            None
        );

        use super::super::uu_world::DepositReader;
        let site = |owner: &dyn GameWorld, unit| {
            owner.update(|sim_world| {
                read_records_in(
                    owner,
                    |reader| {
                        let (last, target) = reader.last_resource(unit);
                        (last, reader.resource_amount(last), target.generation)
                    },
                    sim_world,
                )
            })
        };
        assert_eq!(site(&owner_a, UnitHandle::from_u64(u_a)), (UnitHandle::from_u64(res_a), 111, Some(uid_a)));
        assert_eq!(site(&owner_b, UnitHandle::from_u64(u_b)), (UnitHandle::from_u64(res_b), 222, Some(uid_b)));
    }

    #[test]
    fn a_tile_list_entry_whose_unit_is_gone_is_left_out() {
        let mut world = World::new();
        let mut unit = || {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            world.units_mut().insert_unit(unit, true)
        };
        let ((_, first), (gone, stale), (_, last)) = (unit(), unit(), unit());
        let mut map = Box::new(crate::world::map::Map::new(1.0));
        map.rts.mSize = 1;
        map.rts.mU19561C = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (index, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        for unit in [last, stale, first] {
            map.tile_mut(0, 0).unwrap().add_unit_raw(unit);
        }
        world.install_map(map);
        world.set_standalone_rate(2, 1.);
        world.units_mut().remove(gone);
        let mut units = Vec::new();
        assert_eq!(super::super::uu::units_on_tiles_in(&mut View(&world), &[[0, 0]], &mut units), 2);
        assert_eq!(units, [first, last]);
        units.clear();
        let area = [0.25, 0.25, 0.75, 0.75];
        assert_eq!(super::super::uu_note::units_in_rectangle_in(&mut View(&world), area, &mut units), 2);
        assert_eq!(units, [first, last]);
    }
}
