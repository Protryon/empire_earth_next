//! The effects around a unit.

use super::*;

/// One live marching or square icon may consume one pending retirement.
/// The effect list determines their order, independently of drawing.
/// Keep the signed test used by the original icon step, including on load.
#[must_use]
pub(crate) struct PendingAreaIcon {
    pub(super) unit: crate::ids::UnitId,
    pub(super) count: u32,
}

impl PendingAreaIcon {
    pub fn read(world: &crate::World, unit: crate::ids::UnitId) -> Option<Self> {
        let count = world.units().get(unit)?.complex.num_area_effects;
        ((count as i32) > 0).then_some(Self { unit, count })
    }

    /// Commit immediately after the read. A stale decision may never write
    /// another unit's counter or undo a subsequent change.
    pub fn consume(self, world: &mut crate::World) {
        if let Some(unit) = world.units_mut().get_mut(self.unit) {
            let count = &mut unit.complex.num_area_effects;
            if *count == self.count {
                *count -= 1;
            }
        }
    }
}

/// One transaction runs until the next effect installation. Never carry
/// an upgrade or a unit reference across the installation callbacks.
fn count_effect(first: bool) -> Change {
    Change::Field(if first { Field::ResetEffectCount } else { Field::CountEffect })
}

pub(super) fn next_effect(
    mut step: super::super::step::UnitStep<'_>,
    slots: &mut std::ops::Range<usize>,
) -> Option<AreaTemplate> {
    step.change(count_effect(slots.start == 0));
    let unit = step.world.units().get(step.key?)?;
    let stats = unit.unit.stats;
    slots.find_map(|slot| AreaTemplate::read(step.world, stats, slot))
}

/// Leave the unit's complete list visible during its release callbacks.
/// Resume on the live unit before clearing it or resolving another template.
pub(in crate::units) struct UnitEffects {
    pub(in crate::units) unit: Option<UnitHandle>,
    pub(super) lists: &'static [UnitEffectList],
    pub(super) released: Option<UnitEffectList>,
    pub(super) phase: EffectPhase,
}

pub(super) enum EffectPhase {
    Strongest,
    Replace(EeAreaEffectList),
    Clear,
    Rebuild(std::ops::Range<usize>),
    #[cfg(not(test))]
    Place(InitialPlacement, std::ops::Range<usize>),
}

pub(in crate::units) enum EffectWork {
    Release(AreaLinks),
    Install(Option<UnitHandle>, AreaTemplate),
}

impl EffectWork {
    pub(in crate::units) fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) {
        match self {
            Self::Release(links) => links.release(owner, sim_world),
            Self::Install(unit, template) => {
                if let Some(unit) = unit {
                    template.records.install_generated(owner, unit, template.variant, sim_world);
                }
            }
        }
    }
}

impl UnitEffects {
    pub(in crate::units) fn death(unit: Option<UnitHandle>) -> Self {
        use UnitEffectList::*;
        Self { unit, lists: &[Affecting, Generated], released: None, phase: EffectPhase::Strongest }
    }
    pub(in crate::units) fn copy_source(unit: Option<UnitHandle>) -> Self {
        use UnitEffectList::*;
        Self { unit, lists: &[Generated, Affecting], released: None, phase: EffectPhase::Clear }
    }
    pub(in crate::units) fn rebuild(unit: Option<UnitHandle>) -> Self {
        Self { unit, lists: &[UnitEffectList::Generated], released: None, phase: EffectPhase::Rebuild(0..4) }
    }
    #[cfg(not(test))]
    pub(in crate::units) fn place(unit: Option<UnitHandle>, initial: InitialPlacement) -> Self {
        Self { unit, lists: &[], released: None, phase: EffectPhase::Place(initial, 0..4) }
    }

    pub(in crate::units) fn advance(&mut self, world: &mut crate::World) -> Option<EffectWork> {
        use super::super::step::UnitStep;
        if matches!(self.phase, EffectPhase::Strongest) {
            if let Some((links, kept)) = self.unit.and_then(|unit| AreaLinks::select(world, unit)) {
                self.phase = EffectPhase::Replace(kept);
                return Some(EffectWork::Release(links));
            }
            self.phase = EffectPhase::Clear;
        }
        if let EffectPhase::Replace(kept) = &mut self.phase {
            UnitStep::for_tick(world, self.unit).change(Change::Field(Field::ReplaceAffecting(std::mem::take(kept))));
            self.phase = EffectPhase::Clear;
        }
        if let Some(list) = self.released.take() {
            super::super::uc_body::UnitEdit::ClearReleasedEffects(list).apply_in(world, self.unit);
        }
        while let Some((&list, rest)) = self.lists.split_first() {
            self.lists = rest;
            let links = self.unit.and_then(|unit| AreaLinks::clear_unit(world, unit, list));
            if let Some(links) = links {
                self.released = Some(list);
                return Some(EffectWork::Release(links));
            }
        }
        let template = match &mut self.phase {
            EffectPhase::Rebuild(slots) => next_effect(UnitStep::for_tick(world, self.unit), slots)?,
            #[cfg(not(test))]
            EffectPhase::Place(initial, slots) => initial.next(UnitStep::for_tick(world, self.unit), slots)?,
            _ => return None,
        };
        Some(EffectWork::Install(self.unit, template))
    }

    #[cfg(not(test))]
    pub(in crate::units) fn final_placement(&self) -> bool {
        // Initial placement has no final count increment.
        matches!(&self.phase, EffectPhase::Place(_, slots) if slots.is_empty())
    }
}

/// `MakeAreaEffects()`: the unit's area effects made again from the four templates of its stats.
pub fn make_area_effects<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    UnitEffects::rebuild(unit).run(h.world_owner(), sim_world);
    #[cfg(test)]
    {
        h.clear_effects(unit, UnitEffectList::Generated, sim_world);
        let mut slots = 0..4;
        loop {
            h.write_record(unit, count_effect(slots.start == 0), sim_world);
            let Some(template) = slots.find_map(|slot| h.stats_area_template(unit, slot, sim_world)) else { break };
            h.install_area_effect(unit, template, sim_world);
        }
    }
}

#[cfg(test)]
pub(super) fn collection<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<area_collect::Collection> {
    use ee_base::math::types::Ge2DPoint;
    let s = &mut S { h, unit };
    let mut radius = 0.0f32;
    let player = s.h.read_record(s.unit, Query::PlayerId, sim_world);
    if s.h.generated_count(s.unit, sim_world) == 0 || s.h.read_record(s.unit, Query::Built, sim_world) == 0 {
        return None;
    }
    let mut k = 0;
    while k < s.h.generated_count(s.unit, sim_world) {
        let r = s.h.area_effect_radius(s.unit, k, sim_world);
        if r > radius {
            radius = r;
        }
        k += 1;
    }
    let [x, y] = s.h.effect_origin(unit)?;
    Some(area_collect::Collection { source: unit, radius, point: Ge2DPoint { x, y }, player: player as i32 })
}

/// The first matching effect can grant immunity even if it has no graphic (`Some(None)`).
pub(in crate::units) fn get_effect<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    kind: i64,
    sim_world: &mut crate::World,
) -> Option<Option<GraphicEffectId>> {
    h.affecting_graphic(unit, kind, sim_world)
}

pub(crate) fn matching_graphic(
    links: impl IntoIterator<Item = crate::ids::AreaEffectHandle>,
    kind: i64,
    mut template: impl FnMut(crate::ids::AreaEffectHandle) -> (i32, Option<GraphicEffectId>),
) -> Option<Option<GraphicEffectId>> {
    for effect in links {
        let (effect_kind, graphic) = template(effect);
        if i64::from(effect_kind) == kind {
            return Some(graphic);
        }
    }
    None
}

pub fn immunity_graphic(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> Option<Option<GraphicEffectId>> {
    super::super::rec::with_world_unit_in(owner, unit, |world, _, u| immunity_graphic_in(world, u), sim_world)?
}

pub(crate) fn immunity_graphic_in(world: &crate::World, u: &crate::world::Unit) -> Option<Option<GraphicEffectId>> {
    use crate::tech_consts::EEAreaEffectKind;
    graphic_in(
        world,
        u,
        super::super::cu_records::AffectingGraphic(EEAreaEffectKind::kAreaEffectCalamityImmunity as i64),
    )
}

pub(in crate::units) fn graphic_in(
    world: &crate::World,
    u: &crate::world::Unit,
    query: super::super::cu_records::AffectingGraphic,
) -> Option<Option<GraphicEffectId>> {
    matching_graphic(UnitEffectList::Affecting.get(&u.complex).items.iter().copied(), query.0, |effect| {
        let (kind, graphic) = world.area_effects.affecting_template(effect);
        (crate::tech::area_effect::kind_number(kind), graphic)
    })
}
