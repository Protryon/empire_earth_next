//! Status effects and camouflage for live units.

#![cfg(not(test))]

use crate::units::cls_host::ClsGame;
use crate::units::cls_status::{self as st, Clock, StatusHost};
use crate::units::step::{self, UnitStep};
use crate::units::uu::PlacementReader;

impl crate::units::cu_records::RecordQuery for crate::tech::area_records::ModifierPass {
    type Value = Option<(Self, Option<crate::tech::area_records::ModifierGraphic>)>;
    fn resolve(mut self, world: &crate::World, unit: u64) -> Self::Value {
        let unit = crate::units::rec::unit_in(world, unit)?;
        if !self.has_cloak(world, unit) {
            return None;
        }
        let graphic = self.advance(world, unit);
        Some((self, graphic))
    }
}

impl StatusHost for ClsGame<'_> {
    fn status(&mut self, obj: u64) -> st::StatusFields {
        crate::units::rec::with_unit_in(self.owner, obj, |u| st::StatusFields::from(&u.complex)).unwrap_or_default()
    }
    fn edit_cx(&mut self, obj: u64, f: &mut dyn FnMut(&mut crate::world::unit_fields::EeUnitsComplexUnitFields)) {
        if obj == 0 {
            return;
        }
        crate::units::step::UnitStep::for_owner(self.owner, obj, |step| {
            if let Some(unit) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                f(&mut unit.complex);
            }
        });
    }
    fn cloak_source(&mut self, unit: u64) -> Option<st::CloakSource> {
        super::rec::with_world_unit_in(self.owner, unit, |world, _, u| {
            (u.unit.mHitPoints > 0).then(|| st::CloakSource {
                unit,
                player: u.rts.mPlayer.and_then(|id| world.player(id)).map_or(0, crate::world::Player::as_handle),
                position: super::unit_geom::position_of_in(world, unit),
                concealed: u.complex.mIsCloakable && u.complex.mIsCloaked,
                hidden_from_viewer: super::uu_reads::cloaked_from_viewer(world, u),
            })
        })
        .flatten()
    }
    fn cloak_radii(&mut self, class: u64, unit: u64) -> (i64, Option<i64>) {
        use crate::units::cu_records::RecordQuery;
        // Preserve the original class radius, but advance the modifier pass
        // against live records after each graphic has been shown.
        let (base, mut next) =
            super::unit_queries::UnitQueries { class, unit }.inspect_target_for(self.owner, |target| {
                let base = target.dispatch().map_or(0, |r| r.class.fields.mCloakRadius as i64);
                (base, crate::tech::area_records::ModifierPass::cloak().resolve(target.world, unit))
            });
        while let Some((pass, graphic)) = next {
            let Some(graphic) = graphic else {
                return (base, Some(pass.value.into()));
            };
            graphic.show(self.owner);
            next = pass.live_in(self.owner, unit);
        }
        (base, None)
    }
    fn camouflage_range(&mut self, unit: u64) -> Option<(f32, f32)> {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.owner, |target| {
            if target.unit()?.complex.mU32C == 0 {
                return None;
            }
            let timing = target
                .world
                .data
                .entry(ee_data::world_constants::EEWorldConstant::kWorldCamouflageTiming as u32)
                .mFloatValue;
            Some((timing, target.stats().map_or(0., |s| s.mRange)))
        })
    }
    fn detected(&mut self, source: st::CloakSource, radius: f32) -> bool {
        super::uu_cases::read_records_in(self.owner, |view| {
            let peers = super::cls_building::BuildingHost::units_near(view, source.position, radius);
            peers
                .into_iter()
                .any(|other| source.detector(view.0, other).is_some_and(|id| view.hostile(source.player, id)))
        })
    }
    fn camouflage_start(&mut self, unit: u64) -> st::CamouflageStart {
        UnitStep::for_owner(self.owner, unit, |frame| {
            let UnitStep { world, handle, key, id, capture } = frame;
            let unit = key.and_then(|k| world.units().get(k)).expect("a live unit");
            // A player can be staged during load. Resolve through the staged handle.
            let owner = world.player_handle(unit.rts.mPlayer.expect("a unit's player"));
            let no_vital = crate::world::RecordRead::scope(|t| {
                crate::world::view::PlayerView::of(t, owner).expect("a unit's player").player().saved.mNumVitalBuildings
                    < 1
            });
            let unit_type =
                unit.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| u64::from(c.fields.mUnitType));
            let timer = unit.complex.mCamouflageTimer;
            let second = unit.complex.mU32C;
            let tick_ms = clock_in(crate::world::WorldView::from_world(world).expect("the world")).tick_ms;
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
        })
    }
    fn fade_state(&mut self, unit: u64, capitol: bool) -> (st::StatusFields, bool, Clock) {
        crate::units::player_units::UnitQuery::Unit(unit)
            .read_for(self.owner, |world, handle| {
                let unit = world.units().get_by_handle(handle)?;
                let status = st::StatusFields::from(&unit.complex);
                let power =
                    world.upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats)).map_or(0, |s| s.fields.mPower);
                let clock = clock_in(crate::world::WorldView::from_world(world).expect("the world"));
                let visible = capitol && power > 0 && !crate::units::uu_reads::cloaked_from_viewer(world, unit);
                Some((status, visible, clock))
            })
            .flatten()
            .unwrap_or_default()
    }
    fn cloaked_enemy(&mut self, unit: u64) -> bool {
        use crate::units::cu_records::RecordQuery;
        crate::units::uu_reads::CloakedFromViewer.live_in(self.owner, unit)
    }
    fn mini_map_move(&mut self, unit: u64, show: bool) {
        use crate::app::minimap::live::{move_unit, Movement};
        move_unit(self.owner, unit, if show { Movement::Show } else { Movement::Hide });
    }
    fn set_cloakable_chain(&mut self, unit: u64, on: bool) {
        crate::units::player_rest::game::CloakChange::Cloakable(on).apply_for(self.owner, unit);
    }
    fn set_cloaked_chain(&mut self, unit: u64, on: bool) {
        crate::units::player_rest::game::CloakChange::Cloaked(on).apply_for(self.owner, unit);
    }
    fn set_opacity_chain(&mut self, unit: u64, opacity: f32) {
        crate::units::player_rest::game::CloakChange::Opacity(opacity).apply_for(self.owner, unit);
    }
    fn cloak_detection(&mut self, class: u64, unit: u64) {
        st::update_cloak_detection(self, class, unit);
    }
}

fn clock_in(world: crate::world::WorldView<'_>) -> Clock {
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
    st::update_camouflage_timer(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::RegeneratePower(unit)`.
pub fn ee_units_st_power_in(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    UnitStep::for_owner(owner, unit, |frame| {
        let interval = i64::from(frame.world.data.rules.combat.power_regeneration_interval);
        let clock = clock_in(crate::world::WorldView::from_world(frame.world).expect("the world"));
        frame.power(class, clock, interval);
    });
}
