//! A unit's reset and its first state.

use super::*;

/// Resume only after a destructor, recorded random draw, or model release.
/// The heading decision precedes the draw. Class and upgrade contents must
/// be read afterwards because a recording callback may replace them.
pub(super) enum ResetStage {
    Complete,
    Start { identity: Option<(Option<UnitClassHandle>, Option<PlayerHandle>)> },
    Effects { released: Option<UnitEffectList> },
    Record { has_class: bool, has_stats: bool, heading: f32 },
    Appearance(PendingModelRelease, super::super::cu_small::ModelPlacement),
    Tail { key: crate::ids::UnitId, count: usize },
}

pub(super) enum ResetBoundary {
    Cleanup(crate::ids::UnitId, QueueCleanup),
    Release(UnitEffectList, AreaLinks),
    Draw { has_class: bool, has_stats: bool, wait: crate::world::game_hooks::PendingDraw },
    Model(PendingModelRelease),
}

impl ResetStage {
    pub(super) fn advance(
        mut self,
        step: super::super::step::UnitStep<'_>,
        queues: usize,
        random: bool,
    ) -> Option<ResetBoundary> {
        use super::super::cu_records::RecordQuery;
        use UnitEffectList::{Affecting, Generated};
        let unit = step.handle;
        loop {
            self = match self {
                Self::Complete => return None,
                Self::Start { identity } => {
                    if let Some(((class, player), unit)) = identity.zip(unit) {
                        super::super::eu_more::init_complex(step.world, unit, class, player);
                    }
                    let id = step.key?;
                    let cleanup = LifeUpdate::ResetCollections.apply_to_unit(step.world.units_mut().get_mut(id)?);
                    if matches!(&cleanup, QueueCleanup::Removed(detached) if !detached.is_empty()) {
                        return Some(ResetBoundary::Cleanup(id, cleanup));
                    }
                    Self::Effects { released: None }
                }
                Self::Effects { released } => {
                    // Only erase the list after all of its destructors have
                    // seen it. Read the next list from the live unit.
                    if let Some(list) = released {
                        super::super::uc_body::UnitEdit::ClearReleasedEffects(list).apply_in(step.world, unit);
                    }
                    let start = match released {
                        None => 0,
                        Some(Generated) => 1,
                        Some(Affecting) => 2,
                    };
                    for &list in &[Generated, Affecting][start..] {
                        let links = unit.and_then(|unit| AreaLinks::clear_unit(step.world, unit, list));
                        if let Some(links) = links {
                            return Some(ResetBoundary::Release(list, links));
                        }
                    }
                    LifeUpdate::ResetMapState.apply(&mut step.world.units_mut().get_mut(step.key?)?.complex);
                    let (has_class, has_stats) = ResetHeading.resolve(step.world, unit);
                    let heading = if random {
                        match step.world.try_gameplay_draw() {
                            Ok(draw) => draw * TWO_PI,
                            Err(wait) => return Some(ResetBoundary::Draw { has_class, has_stats, wait }),
                        }
                    } else {
                        TWO_PI
                    };
                    Self::Record { has_class, has_stats, heading }
                }
                Self::Record { has_class, has_stats, heading } => {
                    let mut input = EeUnitsComplexResetIn { heading, ..Default::default() };
                    if has_class {
                        let (record, class) = super::super::rec::unit_and_class_in(step.world, unit)?;
                        if has_stats {
                            if let Some(stats) = step.world.upgrade(record.unit.stats) {
                                input.reload_time = stats.fields.reload_time;
                                input.power_regeneration = stats.fields.power_regeneration;
                            }
                        }
                        input.garrison_count = class.map_or(0, |c| c.fields.initial_garrison_count);
                        input.cloakable = class.is_some_and(|c| c.fields.is_cloakable);
                        input.paid_for =
                            !class.is_some_and(|c| super::super::cls_dispatch::is_land_building(c.fields.category));
                    }
                    return PendingModelRelease::begin(step, input, has_class).map(ResetBoundary::Model);
                }
                Self::Appearance(reset, cleared) => {
                    let next = reset.finish(step.world, cleared, queues);
                    return Some(ResetBoundary::Cleanup(reset.key, next.after_reset(step.world, reset.key)));
                }
                Self::Tail { key, count } => {
                    let u = step.world.units_mut().get_mut(key)?;
                    let next = if count == 0 { QueueCleanup::Done } else { QueueCleanup::pop(u, count) };
                    return Some(ResetBoundary::Cleanup(key, next.after_reset(step.world, key)));
                }
            };
        }
    }
}

/// Construction and clearing each have one final base edit. Pool creation
/// also resets the freshly constructed unit a second time before returning it.
pub(in crate::units) enum UnitReset {
    Construct,
    Create,
    Reuse,
    Clear,
    Init(usize),
}

impl UnitReset {
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        stage: ResetStage,
    ) -> Option<ResetBoundary> {
        use super::super::step::UnitStep;
        // Resolve the virtual Clear once, immediately before its first
        // edit. A destructor may change the kind during a later callback.
        if matches!(self, Self::Clear) && matches!(stage, ResetStage::Start { .. }) {
            let record = super::super::rec::unit_mut_in(world, unit).expect("live unit");
            if !record.rts.object_kind.is_complex() {
                super::super::eu_more::clear(record);
                return None;
            }
        }
        let (queues, random) = match self {
            Self::Init(queues) => (*queues, true),
            _ => (1, false),
        };
        match stage.advance(UnitStep::for_tick(world, unit), queues, random) {
            None | Some(ResetBoundary::Cleanup(_, QueueCleanup::Done)) => {}
            pending => return pending,
        }
        match self {
            Self::Construct | Self::Create => {
                let key = world.units().id_of_handle(unit)?;
                world.units_mut().set_holders(key, 0);
                if matches!(self, Self::Create) {
                    *self = Self::Reuse;
                    super::super::eu_more::reset_base(world.units_mut().get_mut(key)?);
                    return self.advance(world, unit, ResetStage::Start { identity: None });
                }
            }
            Self::Clear => {
                super::super::eu_more::clear(super::super::rec::unit_mut_in(world, unit).expect("live unit"))
            }
            Self::Init(_) | Self::Reuse => {}
        }
        None
    }

    #[cfg(not(test))]
    pub(in crate::units) fn allocate(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.run(owner, None, None, sim_world)
    }

    #[cfg(not(test))]
    pub(in crate::units) fn clear(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        Self::Clear.run(owner, Some(unit), None, sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut handle: Option<Option<UnitHandle>>,
        identity: Option<(Option<UnitClassHandle>, Option<PlayerHandle>)>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use super::super::{eu_more::UnitRecords, goals::ScopedGoals};
        let mut stage = ResetStage::Start { identity };
        let mut records = super::super::eu_more::Game::for_owner(owner);
        loop {
            let (unit, pending) = records.records(
                |world| {
                    let unit = *handle.get_or_insert_with(|| Some(super::super::eu_more::publish_complex(world)));
                    (unit, self.advance(world, unit, stage))
                },
                sim_world,
            );
            let Some(boundary) = pending else { return unit };
            stage = match boundary {
                ResetBoundary::Cleanup(key, cleanup) => match cleanup {
                    QueueCleanup::Done => return unit,
                    QueueCleanup::Removed(queues) => {
                        for mut queue in queues {
                            queue.clear_owned(&mut ScopedGoals(owner), sim_world);
                        }
                        ResetStage::Effects { released: None }
                    }
                    QueueCleanup::Excess(mut queue, count) => {
                        queue.clear_owned(&mut ScopedGoals(owner), sim_world);
                        ResetStage::Tail { key, count }
                    }
                    QueueCleanup::Held(held) => {
                        held.finish_reset(owner, sim_world);
                        if matches!(self, Self::Init(_) | Self::Reuse) {
                            return unit;
                        }
                        ResetStage::Complete
                    }
                },
                ResetBoundary::Release(list, links) => {
                    links.release(owner, sim_world);
                    ResetStage::Effects { released: Some(list) }
                }
                ResetBoundary::Draw { has_class, has_stats, wait } => {
                    let draw = wait.finish(owner, sim_world)?;
                    ResetStage::Record { has_class, has_stats, heading: draw * TWO_PI }
                }
                ResetBoundary::Model(reset) => {
                    ResetStage::Appearance(reset, super::super::cu_small::ModelPlacement::cleared())
                }
            };
        }
    }
}

#[derive(Clone, Copy)]
struct ResetHeading;

impl super::super::cu_records::RecordQuery for ResetHeading {
    type Value = (bool, bool);

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let record = super::super::rec::unit_in(world, unit);
        let has_class = record.is_some_and(|u| u.unit.unit_class.is_some());
        let has_stats =
            has_class && super::super::rec::player_key_in(world, record.and_then(|u| u.rts.player)).is_some();
        (has_class, has_stats)
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::super::cu_records::Trace;
        let has_class = Query::HasClass.recorded(peer, &mut read) != 0;
        let has_stats = has_class && read(Trace::HasPlayer, 0, 0) != 0;
        (has_class, has_stats)
    }
}

/// `ResetEEComplexUnit(goal_queues, random_heading)`: every mobile-unit field to its default (the record's through
/// unit_bulk.rs, the heading drawn when asked), `goal_queues` empty goal queues.
#[cfg(test)]
pub fn reset<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal_queues: i64,
    random_heading: bool,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    s.h.update_life(unit, LifeUpdate::ResetCollections);
    s.h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Generated, sim_world);
    s.h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Affecting, sim_world);
    s.h.update_life(unit, LifeUpdate::ResetMapState);
    // the record's members, from the class and stats as the original read them (the heading's draw first)
    let (has_class, has_stats) = s.h.read_record(unit, ResetHeading, sim_world);
    let heading = if random_heading {
        f32::from_bits(
            s.h.record(super::super::cu_records::Trace::Random, unit, 0, 0, 0, &mut [0.; 4], sim_world) as u32
        ) * TWO_PI
    } else {
        TWO_PI
    };
    let mut input = if has_class { s.h.reset_defaults(unit, has_stats) } else { EeUnitsComplexResetIn::default() };
    input.heading = heading;
    input.paid_for = has_class && !s.h.is_land_building(s.unit, sim_world);
    {
        s.h.update_life(unit, LifeUpdate::ResetRecord(input));
        s.h.write_record(unit, Change::ResetLinks { has_class }, sim_world);
        s.h.clear_model(s.unit, sim_world);
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelScale(1.0), sim_world);
        s.h.edit_unit(
            unit,
            crate::units::uc_body::UnitEdit::Transform(ee_base::math::types::GeTransformation::default().m),
            sim_world,
        );
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelFrame(0), sim_world);
        s.h.update_life(unit, LifeUpdate::ResetAppearance { queues: goal_queues as usize });
        crate::units::cu_world::release_held_units(s.h, unit, sim_world);
        s.h.update_life(unit, LifeUpdate::ResetAfterRelease);
    }
}

/// `Init(class, placement, player, goal_queues)`: a new unit from its class (collision, hiding, tile, scale, area
/// effects); `placement` the caller's transformation.
pub fn init<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    placement: [[f32; 4]; 4],
    player: Option<PlayerHandle>,
    goal_queues: i64,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        h.unit_init(unit, (class, PlayerHandle::opt_u64(player) as i64), sim_world);
        reset(h, unit, goal_queues, true, sim_world);
    }
    #[cfg(not(test))]
    UnitReset::Init(goal_queues as usize).run(h.world_owner(), Some(unit), Some((class, player)), sim_world);
    #[cfg(not(test))]
    super::super::cu_world::UnitEffects::place(unit, InitialPlacement { class, placement, player })
        .run(h.world_owner(), sim_world);
    #[cfg(test)]
    {
        let s = &mut S { h, unit };
        let mut t = placement;
        let (x, y) = (t[0][3], t[1][3]);
        s.h.initialize_collision(unit, class, sim_world);
        let tx = s.h.floor_coordinate(s.unit, x, sim_world);
        let ty = s.h.floor_coordinate(s.unit, y, sim_world);
        s.h.move_to_tile(s.unit, (tx, ty), sim_world);
        s.h.update_water_state_off(s.unit, sim_world);
        if s.h.read_record(s.unit, Query::Class(ClassField::TileSize), sim_world) > 1 {
            let offset = s.h.read_record(s.unit, Query::SelectedClass(class, ClassField::TileSize), sim_world) as f32
                * 0.5
                - 0.5;
            t[0][3] += offset;
            t[1][3] += offset;
        }
        s.h.pm_set_location(unit, &t, sim_world);
        s.h.write_record(unit, Change::InitializeClass(class), sim_world);
        for i in 0..4 {
            if let Some(template) = s.h.upgrade_area_template(unit, player, i, sim_world) {
                s.h.install_area_effect(unit, template, sim_world);
            }
        }
    }
}

/// The initial placement has no callbacks until the first template's media.
/// Later slots must see the then-current class and player upgrade.
pub(in crate::units) struct InitialPlacement {
    pub(super) class: Option<UnitClassHandle>,
    pub(super) placement: [[f32; 4]; 4],
    pub(super) player: Option<PlayerHandle>,
}

impl InitialPlacement {
    pub(in crate::units) fn next(
        &self,
        mut step: super::super::step::UnitStep<'_>,
        slots: &mut std::ops::Range<usize>,
    ) -> Option<AreaTemplate> {
        if slots.start == 0 {
            initialize_collision(&mut step, self.class);
            let mut matrix = self.placement;
            let tile = EeUnitsRtsUnitFields::tile_from_numbers(
                ee_base::math::um::floor(matrix[0][3]),
                ee_base::math::um::floor(matrix[1][3]),
            )
            .map(|xy| xy.map(i64::from).into());
            super::super::eu_body::begin_move(step.world, step.handle, tile, false);
            step.update_water_state(false);
            if Query::Class(ClassField::TileSize).get(step.world, step.handle) > 1 {
                let offset = Query::SelectedClass(self.class, ClassField::TileSize).get(step.world, step.handle) as f32
                    * 0.5
                    - 0.5;
                matrix[0][3] += offset;
                matrix[1][3] += offset;
            }
            super::super::uc_body::UnitEdit::Transform(matrix).apply_in(step.world, step.handle);
            step.change(Change::InitializeClass(self.class));
        }
        let (_, class) = super::super::rec::unit_and_class_in(step.world, step.handle)?;
        let ty = class?.fields.unit_type.index();
        let upgrade = *step.world.player_by_handle(self.player)?.objects.upgrades.get(ty)?;
        slots.find_map(|slot| AreaTemplate::read(step.world, upgrade, slot))
    }
}

/// Derived during class initialization and absent from the save stream.
/// Keep the live placement timing separate from the later citizen flag.
#[derive(Clone, Copy)]
pub(in crate::units) struct CollisionFlags {
    collidable: bool,
    hideable: bool,
}

impl CollisionFlags {
    pub(in crate::units) fn read(k: &crate::world::unit_class_fields::EeUnitsUnitClassFields) -> Self {
        let air = k.domains.has(Domains::AIR);
        let collidable = k.is_collidable
            && (!air || crate::units::cls_dispatch::flies_over(k.category, k.domains))
            && !k.is_projectile
            && k.unit_type != known::unit::WAYPOINT;
        let hideable = (!air && !k.is_obstacle && !k.is_projectile && k.max_velocity > 0.0)
            || k.family == known::family::AA_BUILDING;
        Self { collidable, hideable }
    }

    pub(in crate::units) fn apply(self, unit: &mut EeUnitsComplexUnitFields) {
        unit.is_collidable = i32::from(self.collidable);
        unit.can_be_hidden = self.hideable;
    }
}
