//! Status effects and camouflage for live units.

#![cfg(not(test))]

use crate::app::minimap::live::{Movement, UnitDot};
use crate::tech::area_records::{ModifierGraphic, ModifierPass};
use crate::units::cls_status::{self as st, Clock, StatusHost};
use crate::units::step::{self, UnitStep};
use crate::units::uu::PlacementReader;
use std::ops::ControlFlow::{self, Break, Continue};

pub(super) enum Output {
    Map(UnitDot, Movement),
    Graphic(ModifierGraphic),
}

impl StatusHost for UnitStep<'_> {
    type Output = Output;
    fn status(&self) -> st::StatusFields {
        self.key
            .and_then(|id| self.world.units().get(id))
            .map(|u| st::StatusFields::from(&u.complex))
            .unwrap_or_default()
    }
    fn apply_events(&mut self, events: &[step::CamouflageEvent]) {
        self.apply_camouflage(events);
    }
    fn cloak_source(&self) -> Option<st::CloakSource> {
        let world = &*self.world;
        let unit = self.handle;
        let u = world.units().get(self.key?)?;
        (u.unit.mHitPoints > 0).then(|| st::CloakSource {
            unit,
            player: u.rts.mPlayer.and_then(|id| world.player(id)).map_or(0, crate::world::Player::as_handle),
            position: super::unit_geom::position_of_in(world, unit),
            concealed: u.complex.mIsCloakable && u.complex.mIsCloaked,
            hidden_from_viewer: super::uu_reads::cloaked_from_viewer(world, u),
        })
    }
    fn cloak_radius(&self, class: u64) -> i64 {
        super::unit_queries::UnitQueries { class, unit: self.handle }
            .resolve(self.world)
            .dispatch()
            .map_or(0, |r| r.class.fields.mCloakRadius as i64)
    }
    fn area_radius(&self, pass: &mut ModifierPass) -> ControlFlow<Output, Option<i64>> {
        let Some(record) = self.key.and_then(|k| self.world.units().get(k)) else { return Continue(None) };
        if !pass.has_cloak(self.world, record) {
            return Continue(None);
        }
        if let Some(graphic) = pass.advance(self.world, record) {
            return Break(Output::Graphic(graphic));
        }
        Continue(Some(pass.value.into()))
    }
    fn camouflage_range(&self) -> Option<(f32, f32)> {
        let target = super::unit_queries::UnitQueries { unit: self.handle, class: 0 }.resolve(self.world);
        if target.unit()?.complex.mU32C == 0 {
            return None;
        }
        let timing = target
            .world
            .data
            .entry(ee_data::world_constants::EEWorldConstant::kWorldCamouflageTiming as u32)
            .mFloatValue;
        Some((timing, target.stats().map_or(0., |s| s.mRange)))
    }
    fn detected(&mut self, source: st::CloakSource, radius: f32) -> bool {
        let mut view = super::uu_cases::View(self.world);
        let peers = super::cls_building::BuildingHost::units_near(&mut view, source.position, radius);
        peers.into_iter().any(|other| source.detector(view.0, other).is_some_and(|id| view.hostile(source.player, id)))
    }
    fn camouflage_start(&mut self) -> st::CamouflageStart {
        let (world, handle, key, id, capture) = (&mut *self.world, self.handle, self.key, self.id, self.capture);
        let unit = key.and_then(|k| world.units().get(k)).expect("a live unit");
        // A player can be staged during load. Resolve through the staged handle.
        let owner = world.player_handle(unit.rts.mPlayer.expect("a unit's player"));
        let no_vital = crate::world::RecordRead::scope(|t| {
            crate::world::view::PlayerView::of(t, owner).expect("a unit's player").player().saved.mNumVitalBuildings < 1
        });
        let unit_type =
            unit.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| u64::from(c.fields.mUnitType));
        let timer = unit.complex.mCamouflageTimer;
        let second = unit.complex.mU32C;
        let tick_ms = clock_in(world).tick_ms;
        let events = world.with_unit_store_ctx(|s, d| {
            step::step_camouflage(s, &mut d.unit_notes().reads, id, handle, timer, second, no_vital, tick_ms)
        });
        st::CamouflageStart {
            capture: capture.then(|| world.shared.recording.clone()),
            id,
            unit_type,
            timer,
            second,
            no_vital,
            tick_ms,
            events,
        }
    }
    fn fade(&mut self, capitol: bool, capture: Option<(&crate::app::capture::Recording, u32)>) {
        let world = &mut *self.world;
        let unit = self.handle;
        let (status, visible, clock) = world
            .units()
            .get_by_handle(unit)
            .map(|record| {
                let status = st::StatusFields::from(&record.complex);
                let power =
                    world.upgrade(crate::ids::StatsHandle::opt_u64(record.unit.mStats)).map_or(0, |s| s.fields.mPower);
                let clock = clock_in(world);
                let visible = capitol && power > 0 && !crate::units::uu_reads::cloaked_from_viewer(world, record);
                (status, visible, clock)
            })
            .unwrap_or_default();
        let (opacity, words) = st::fade_opacity(status, visible, clock);
        if let Some((recording, id)) = capture {
            recording.unit_notes().step(st::STEP_CLOAK_FADE, id, &words);
        }
        super::player_rest::CloakChange::Opacity(opacity).apply_in(world.units_mut(), unit);
    }
    fn cloaked_enemy(&self) -> bool {
        self.key
            .and_then(|id| self.world.units().get(id))
            .is_some_and(|u| super::uu_reads::cloaked_from_viewer(self.world, u))
    }
    fn mini_map_move(&mut self, show: bool) -> Option<Output> {
        let u = self.world.units().get(self.key?)?;
        let dot = UnitDot::read(self.world, u)?;
        Some(Output::Map(dot, if show { Movement::Show } else { Movement::Hide }))
    }
    fn set_cloaked_chain(&mut self, on: bool) {
        super::player_rest::CloakChange::Cloaked(on).apply_in(self.world.units_mut(), self.handle);
    }
}

fn clock_in(world: &crate::World) -> Clock {
    // Standalone setup can update a citizen before publishing a physics clock.
    let Some(world) = crate::world::WorldView::from_world(world) else {
        return Clock::default();
    };
    let Some(p) = world.physics() else {
        return Clock { cinematic: world.in_cinematic(), ..Default::default() };
    };
    Clock {
        tick_ms: i64::from(p.mTickTimeMs),
        tick_time: p.mTickTime,
        game_time: i64::from(p.mGameTime),
        cinematic: world.in_cinematic(),
    }
}

/// `EEUnitClass::UpdateCamouflageTimer(unit)`.
pub fn ee_units_st_camouflage_in(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    let mut phase = st::Camouflage::Begin;
    while let Some((next, out)) = UnitStep::for_owner(owner, unit, |mut step| phase.advance(&mut step, class)) {
        match out {
            Output::Map(dot, movement) => dot.apply(movement),
            Output::Graphic(graphic) => graphic.show(owner),
        }
        phase = next;
    }
}

/// `EEUnitClass::RegeneratePower(unit)`.
pub fn ee_units_st_power_in(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    UnitStep::for_owner(owner, unit, |frame| {
        let interval = i64::from(frame.world.data.rules.combat.power_regeneration_interval);
        let clock = clock_in(frame.world);
        frame.power(class, clock, interval);
    });
}
