//! The colour of a unit under fanaticism, and the tiles' checksums.

use super::*;

/// `UpdateFanaticismColor`'s function statics: the effect's two colours, the colour, the time last computed
/// (the original's file static `sU563238`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FanaticismColors {
    pub cloaked: [f32; 3],
    pub base: [f32; 3],
    pub color: [f32; 3],
    pub time: u32,
}

impl FanaticismColors {
    /// the originals' first values
    pub const START: Self = Self { cloaked: [0.9, 0.0, 0.0], base: [0.6, 0.5, 0.5], color: [0.5, 0.5, 0.5], time: 0 };
}

/// `UpdateFanaticismColor()`: a fanatic unit's colour pulses between the effect's two colours; it ends when the
/// time runs out.
#[cfg(test)]
pub fn update_fanaticism_color<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    c: &mut FanaticismColors,
    sim_world: &mut crate::World,
) {
    if let Some(colors) = fanaticism_pulse(h, unit, || *c, sim_world) {
        *c = colors;
    }
}

/// Inactive and expired cloaks never need the shared palette. Take a copy only
/// after those checks, and only replace it when this tick computed a new color.
/// None of the host calls may run while the palette's World is borrowed.
#[cfg(test)]
pub(super) fn fanaticism_pulse<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    load: impl FnOnce() -> FanaticismColors,
    sim_world: &mut crate::World,
) -> Option<FanaticismColors> {
    let s = &mut S { h, unit };
    if s.h.read_record(s.unit, Query::HasCloakTime, sim_world) == 0 {
        return None;
    }
    let now = s.h.game_time(s.unit, sim_world);
    if now > s.h.read_record(s.unit, Query::CloakTime, sim_world) as u32 {
        s.h.write_record(s.unit, Change::Field(Field::Tinted(false)), sim_world);
        s.h.write_record(s.unit, Change::Field(Field::ClearCloakedTime), sim_world);
        return None;
    }
    let mut c = load();
    let changed = now != c.time;
    if changed {
        let period = s.h.fanaticism_period(sim_world);
        let mut p = [0.0f32; 6];
        for (k, v) in p.iter_mut().enumerate() {
            *v = s.h.fanaticism_param(k as i64 + 1, sim_world);
        }
        let left = (s.h.read_record(s.unit, Query::CloakTime, sim_world) as u32)
            .wrapping_sub(s.h.game_time(s.unit, sim_world));
        c = FanaticismColors::sample(now, left, period, p)?;
    }
    s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::Color(c.tint()), sim_world);
    changed.then_some(c)
}

/// Scenario capture requests exactly GetChecksum(3). The base unit adds
/// zero, and only a live complex kind contributes its tile and physics
/// fields. Goal and area callbacks are outside this flag set.
pub fn tile_physics_checksum(world: &crate::World, unit: Option<UnitHandle>) -> u32 {
    let Some(source) = super::super::rec::unit_in(world, unit) else { return 0 };
    if !source.rts.object_kind.is_complex() {
        return 0;
    }
    let [tile, physics] = tile_physics_parts(world, unit);
    tile.wrapping_add(physics)
}

/// Keep both sums for the detailed complex-unit dump.
pub fn tile_physics_parts(world: &crate::World, unit: Option<UnitHandle>) -> [u32; 2] {
    record_checksums(3, |query| query.get(world, unit))
}

/// The first two checksum flags only inspect record fields. Keep their
/// wrapping sums separate so the store can check both in a single walk.
pub(in crate::units) fn record_checksums(flags: u32, mut read: impl FnMut(Query) -> i64) -> [u32; 2] {
    let mut parts = [0u32; 2];
    if flags & 1 != 0 {
        for q in [Query::HitPoints, Query::TileY, Query::TileX] {
            parts[0] = parts[0].wrapping_add(read(q) as u32);
        }
    }
    if flags & 2 != 0 {
        for q in [
            Query::TimesUpdated,
            Query::ComplexLocation(0),
            Query::HasActiveGroup,
            Query::ComplexCommand,
            Query::ComplexLocation(1),
            Query::ComplexLocation(2),
            Query::Height,
        ] {
            parts[1] = parts[1].wrapping_add(read(q) as u32);
        }
    }
    parts
}

/// The store has already supplied tile and physics sums. Base units add
/// zero. Visit each complex unit's queues in slot order, then its effects.
pub(in crate::units) fn diagnostic_checksum(world: &crate::World, source: &crate::world::Unit, flags: u32) -> u32 {
    if !source.rts.object_kind.is_complex() {
        return 0;
    }
    let mut sum = 0u32;
    if flags & 0x20 != 0 {
        for index in 0..source.goal_queue_count() {
            let Some(queue) = source.owned_goal_queue(index) else { continue };
            for &goal in &queue.goals {
                sum = sum.wrapping_add(super::super::goal_obj::GoalRecord::in_world(world, goal).checksum() as u32);
            }
        }
    }
    if flags & 8 != 0 {
        let fields = &source.complex;
        for &handle in fields.affecting_area_effects.items().iter().chain(fields.area_effects.items()) {
            sum = sum.wrapping_add(crate::tech::area_records::AreaEffects::checksum_in(world, handle) as u32);
        }
    }
    sum
}

impl FanaticismColors {
    pub(super) fn sample(now: u32, left: u32, period: i32, p: [f32; 6]) -> Option<Self> {
        // Headless sessions can lack this visual effect. Leave the unit's
        // color and the last valid palette untouched until a row is loaded.
        if period <= 0 {
            return None;
        }
        let period = period as u32;
        let cloaked = [p[0], p[1], p[2]];
        let base = [p[3], p[4], p[5]];
        let mut phase = left % (period * 2);
        if phase > period {
            phase = period * 2 - phase;
        }
        let fraction = phase as f32 / period as f32;
        let rest = 1.0 - fraction;
        let color = std::array::from_fn(|k| base[k] * rest + cloaked[k] * fraction);
        Some(Self { cloaked, base, color, time: now })
    }

    pub(super) fn tint(self) -> ee_base::math::types::GeColor {
        let [red, green, blue] = self.color;
        ee_base::math::types::GeColor { red, green, blue }
    }
}

/// Only the first active pulse of a tick needs a sample from the effect catalog.
/// Do not hold the world while reading the catalog's table lock.
pub(in crate::units) struct PulseSample {
    pub(super) effects: std::sync::Arc<crate::world::graphic_effects::GraphicEffects>,
    pub(super) key: crate::ids::UnitId,
    now: u32,
    left: u32,
}

pub(in crate::units) struct PulseTint {
    sample: PulseSample,
    period: i32,
    params: [f32; 6],
}

impl PulseTint {
    pub(in crate::units) fn apply(self, step: crate::units::step::UnitStep<'_>) {
        self.sample.finish(step, self.period, self.params);
    }
}

impl PulseSample {
    pub(in crate::units) fn live(step: crate::units::step::UnitStep<'_>) -> Option<Self> {
        let now = step.world.game_time_ms();
        Self::begin(step, now)
    }

    /// Read the graphic catalog only after releasing the simulation records.
    pub(in crate::units) fn tint(self) -> PulseTint {
        let effect = self
            .effects
            .fields(crate::game_ids::EEGraphicEffectID::kGraphicEffectFanaticismEffect as u32)
            .unwrap_or_default();
        let params = [effect.param1, effect.param2, effect.param3, effect.param4, effect.param5, effect.param6];
        PulseTint { sample: self, period: effect.int_param1, params }
    }

    pub(super) fn begin(step: crate::units::step::UnitStep<'_>, now: u32) -> Option<Self> {
        let key = step.key?;
        let unit = step.world.units().get(key)?;
        let end = unit.complex.cloaked;
        if end == 0 {
            return None;
        }
        if now > end {
            let c = &mut step.world.units_mut().get_mut(key)?.complex;
            c.is_tinted = false;
            c.cloaked = 0;
            return None;
        }
        let colors = step.world.fanaticism_colors;
        if colors.time == now {
            crate::units::uc_body::UnitEdit::Color(colors.tint()).apply_in(step.world, step.handle);
            return None;
        }
        Some(Self { key, now, left: end.wrapping_sub(now), effects: step.world.shared.graphic_effects.clone() })
    }

    pub(super) fn finish(self, step: crate::units::step::UnitStep<'_>, period: i32, params: [f32; 6]) {
        if Some(self.key) != step.key {
            return;
        }
        let Some(colors) = FanaticismColors::sample(self.now, self.left, period, params) else { return };
        crate::units::uc_body::UnitEdit::Color(colors.tint()).apply_in(step.world, step.handle);
        step.world.fanaticism_colors = colors;
    }
}
