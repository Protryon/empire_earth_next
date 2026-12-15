//! Scenario queries and unit changes backed by the live simulation.
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::entry::{ee_scenario_en_object_pick_unit_type, EeScenarioHostContext};
use crate::scenario::host::ScenarioRead;
use crate::scenario::lists::ScenarioElementKind;
use crate::scenario::unit_change::*;
use crate::units::goal_calls as gc;
use crate::units::player_kind::unit_taken;
use std::ffi::c_void;

fn p(h: u64) -> *mut c_void {
    core::ptr::with_exposed_provenance_mut(h as usize)
}

use crate::scenario::world_views::{mutate_complex, read_world, unit_id_in, write_world};

fn complex_in(w: &crate::World, h: u64) -> u64 {
    unit_id_in(w, h).and_then(|id| w.units().get(id)).map_or(0, |u| w.units().handle_of_opt(u.unit.mComplexUnit))
}

fn read_complex<R: Default>(h: u64, f: impl FnOnce(&crate::World, u64, &crate::world::unit::Unit) -> R) -> R {
    crate::scenario::world_views::read_complex(h, f).unwrap_or_default()
}

fn complex_of(h: u64) -> u64 {
    read_world(|w| complex_in(w, h))
}

fn player_of(h: u64) -> u64 {
    crate::units::rec::unit_player_handle(h)
}

/// Remaining reads after scenario composition and world queries.
#[allow(clippy::too_many_arguments)]
pub(crate) fn read<G: crate::scenario::entry::ScenarioGame>(
    scene: super::world_views::ScenarioContext<'_>,
    ctx: &EeScenarioHostContext,
    op: ScenarioRead,
) -> i64 {
    use crate::scenario::entry::current_element;
    use crate::scenario::entry::{ee_scenario_en_area_contains_tile, ee_scenario_en_object_evaluate};
    use crate::scenario::host::*;

    // `gWorld.mScenarioManager->Get*((unsigned long)a)` (NULL past the end)
    let entry =
        |list: ScenarioElementKind, a: i32| current_element(list, a as u32 as usize).map_or(0, |id| id.to_raw());
    match op {
        ScenarioRead::Difficulty => ctx.difficulty as i64,
        ScenarioRead::Random(a, b) => scene.draw(a, b) as i64,
        ScenarioRead::Population(a) | ScenarioRead::PopulationLimit(a) => {
            use crate::units::player;
            let Some(refs) = scene.player(a as usize).and_then(player::refs_of) else {
                return 0;
            };
            let value = if matches!(op, ScenarioRead::Population(_)) {
                i64::from(refs.economy(|e| e.total_population(false, false)))
            } else {
                i64::from(refs.population_limit(0))
            };
            value as i32 as i64
        }
        ScenarioRead::Continent(a, b) => crate::astar::world_view::registered().continent_id_at(a, b) as i64,
        ScenarioRead::TownContains(a, b, c, d) => {
            let pt = crate::astar::hull::EeHullPoint { x: c, y: d };
            let inside = crate::scenario::world_views::read_world(|w| {
                let area = crate::units::player_lists::town_area_in(w, scene.player(a as usize)?, b as usize)?;
                Some(crate::astar::area_ops::hull_contains(&w.shared.recording, area, pt))
            });
            i64::from(inside.unwrap_or(false))
        }
        ScenarioRead::UnitSeenBy(a, b) => {
            let u = super::world_views::read_saved_unit(a, |_, handle| handle);
            let player = scene.player(b as usize).unwrap_or(0);
            crate::combat::cg_query::ee_units_cgq_is_seen_by(u, player, false) as i64
        }
        ScenarioRead::ChatContains => {
            let cond = crate::ids::ScenarioElementId::from_raw(ctx.condition as usize as u64);
            let (needle, haystack) = crate::scenario::world_views::read_world(|world| {
                let mid = crate::scenario::entry::current_manager_in(world);
                let s = world.scenario();
                let needle = cond
                    .and_then(|id| s.element(id)?.as_condition())
                    .map(|c| c.mChatText.bytes_vec())
                    .unwrap_or_default();
                let haystack =
                    mid.and_then(|id| s.manager(id)).map(|m| m.data.mLastChatText.bytes_vec()).unwrap_or_default();
                (needle, haystack)
            });
            i64::from(crate::scenario::object_reads::chat_contains(needle, haystack))
        }
        ScenarioRead::ContextUnit => ctx.unit as i64,
        ScenarioRead::ObjectPick(a) => {
            ee_scenario_en_object_pick_unit_type::<G>(scene, p(entry(ScenarioElementKind::Objects, a))) as i64
        }
        ScenarioRead::EvaluateObject(a, b) => {
            ee_scenario_en_object_evaluate::<G>(scene, p(entry(ScenarioElementKind::Objects, a)), b != 0) as i64
        }
        ScenarioRead::UnitAttribute(a, b, c) => super::world_views::read_saved_unit(a, |world, unit| {
            i64::from(super::unit_views::read_attribute(world, unit, b as u32, c != 0))
        }),
        ScenarioRead::AreaContainsTile(a, b, c) => {
            ee_scenario_en_area_contains_tile::<G>(scene, p(entry(ScenarioElementKind::Areas, a)), b as i32, c as i32)
                as i64
        }
        ScenarioRead::BlockTakes(a, b, c, d) => {
            crate::units::uu_ffi::ee_units_uu_block_takes(0, a, b, c, d, d, 0) as i64
        }
        ScenarioRead::UnitCanReachTile(a, b, c) => {
            let cu = super::world_views::read_saved_unit(a, complex_in);
            (cu != 0
                && crate::units::cu_world::can_reach_tile(
                    &mut crate::units::cu_body::game::Game::default(),
                    cu,
                    b as i64,
                    c as i64,
                )) as i64
        }
        ScenarioRead::UnitInReach(a, b) => {
            let (cu, target) = super::world_views::read_saved_unit(a, |w, unit| {
                let cu = complex_in(w, unit);
                let target = if cu == 0 { 0 } else { crate::units::uu_cases::world_unit_in(w, b as u32) };
                (cu, target)
            });
            (cu != 0
                && crate::units::u12a_small::is_in_reach(
                    Default::default(),
                    &mut crate::units::cu_body::game::Game::default(),
                    cu,
                    target,
                )) as i64
        }
        _ => 0,
    }
}

/// The unit handle is resolved anew after each callback. No world borrow
/// outlives a single read or direct field update.
pub(super) struct LiveChange<'w, G> {
    scene: super::world_views::ScenarioContext<'w>,
    unit: u64,
    game: std::marker::PhantomData<G>,
}
impl<'w, G> LiveChange<'w, G> {
    pub(super) fn new(scene: super::world_views::ScenarioContext<'w>, unit: u64) -> Self {
        Self { scene, unit, game: std::marker::PhantomData }
    }
}
impl<G: crate::scenario::entry::ScenarioGame> ChangeHost for LiveChange<'_, G> {
    fn state(&self) -> Option<ChangeState> {
        read_world(|world| crate::scenario::world_views::change_state(world, self.unit))
    }
    fn random(&mut self, low: i32, high: i32) -> i32 {
        self.scene.draw(low, high)
    }
    fn edit(&mut self, edit: crate::scenario::world_views::UnitEdit) {
        write_world(|world| edit.apply(world, self.unit));
    }
    fn hit_points(&mut self, hp: i32) {
        crate::units::eu_body::game::set_hit_points(self.unit, i64::from(hp));
    }
    fn kill(&mut self) {
        crate::units::unit_calls::game::kill(self.unit, false, false, false);
    }
    fn resource_taken(&mut self) {
        unit_taken(player_of(self.unit), self.unit, false);
    }
    fn kill_resource(&mut self) {
        if crate::world::game_hooks::is_installed() {
            crate::units::player_units::kill_unit(
                crate::units::player_units::Roster::OwnerOf(self.unit),
                self.unit,
                false,
            );
        }
    }
    fn add_garrison(&mut self, delta: i32) {
        let (c, population) = read_complex(self.unit, |_, c, u| (c, u.complex.mGarrisonPopulation as i64));
        crate::units::cu_cargo::add_garrison(
            &mut crate::units::cu_body::game::Game::default(),
            c,
            i64::from(delta),
            population,
        );
    }
    fn queue_load(&mut self) {
        let cx = crate::units::rec::complex_handle(self.unit);
        let goal = gc::new_load(crate::unit_ids::EEUnitGoalKind::kGoalLoadGarrison as u8, false, cx, &mut Vec::new());
        crate::units::goals::ee_units_unit_queue_goal(cx, goal as u64, 0);
    }
    fn wait_for_cost(&mut self) {
        let c = complex_of(self.unit);
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::default(),
            c,
            ACTION_WAIT_FOR_GARRISON_COST,
        );
    }
    fn action_changed(&mut self) {
        let (c, cls) = read_complex(self.unit, |w, c, u| {
            (c, u.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, crate::world::UnitClass::as_handle))
        });
        crate::units::uck_kinds::game::action_changed(cls, c);
    }
    fn pause(&mut self, paused: bool) {
        let (c, anim, frame) =
            read_complex(self.unit, |_, c, u| (c, u.complex.mAnimation as i64, u.physical_model.frame as i64));
        crate::units::cu_body::set_animation(&mut crate::units::cu_body::game::Game::default(), c, anim, frame, paused);
    }
    fn scale(&mut self, scale: f32) {
        mutate_complex(self.unit, |unit| unit.physical_model.scale = scale)
    }
    fn built(&mut self, built: bool) {
        crate::units::cu_body::game::set_built_with_input(complex_of(self.unit), built, true, true, |unit_id| {
            G::unit_action(crate::units::uu_body::UnitAction::Replant { unit_id })
        });
    }
}
