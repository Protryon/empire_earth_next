//! A shortcut retains its own arena IDs through selection and any callbacks.

use crate::hud::hud_sends;
use crate::input::hot_keys::{self, EeScreensHotKeyUnit, HotKeyHost, IdleUnit};
use crate::ui_host::game_cpp::{Cpp, Ffi};
use ee_sim::{ids::UnitId, world::camera_targets::CameraTargets};

struct Shortcut<'a> {
    owner: &'a crate::sim_world::WorldCell,
    camera: &'a CameraTargets,
    complexes: Vec<Option<UnitId>>,
}

/// One of the hot key events and its result; `None` for another form's.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    let action = hot_keys::Shortcut::decode(event)?;
    let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return Some(0) };
    let mut shortcut = Shortcut { owner: manager.owner, camera: &manager.session.camera, complexes: Vec::new() };
    action.run(&mut shortcut, sim_world);
    Some(0)
}

pub(crate) fn select_idle(
    owner: &crate::sim_world::WorldCell,
    unit: IdleUnit,
    shift: bool,
    camera: &CameraTargets,
    sim_world: &mut ee_sim::World,
) {
    unit.select(&mut Shortcut { owner, camera, complexes: Vec::new() }, shift, sim_world);
}

impl HotKeyHost for Shortcut<'_> {
    fn update_selection(&mut self, world: &mut ee_sim::World) {
        Ffi.sc_hk_update_selection(world, self.owner);
    }
    fn reset_saved(&mut self, world: &mut ee_sim::World) {
        Ffi.sc_hk_reset_saved(world);
    }
    fn send(&mut self, selection: hot_keys::Selection) {
        hud_sends::send(&hud_sends::shortcut(selection));
    }
    fn refresh_group(&mut self, group: u8, world: &ee_sim::World) {
        let control = crate::iced_ui::hud::CTL_CONTROL_GROUP_FIRST + u32::from(group);
        crate::menu::shells_saved::refresh(
            &mut Ffi,
            control,
            true,
            crate::iced_ui::hud_model::record_saved_group,
            world,
        );
    }
    fn player_event(&mut self, world: &mut ee_sim::World) {
        let action = Ffi.player_event_new();
        Ffi.post_action(action, world);
        Ffi.action_dereference(action, world);
    }
    fn shift_value(&mut self) -> i32 {
        super::input_direct::key_shift_value()
    }
    fn alarm(&mut self) {
        hot_keys::play_alarm(&mut Ffi);
    }
    fn units(&mut self, aircraft: bool, sim_world: &ee_sim::World) -> Vec<EeScreensHotKeyUnit> {
        let begun = crate::ui_host::sgvw::begin();
        let target =
            if aircraft { crate::ui_host::screens_more_calls::hot_key_target(&mut Ffi, sim_world) } else { [0.; 2] };
        let out = crate::hud::hud_views::hot_key_units(aircraft, target, &mut self.complexes, sim_world);
        if let Some(g) = begun {
            crate::ui_host::sgvw::record(g, &format!("HK {} {out:?}", aircraft as u32));
        }
        out
    }
    fn center(&mut self, index: usize, sim_world: &mut ee_sim::World) {
        // Read the position after the selection callback. A stale generation
        // resolves to the original zero location, never to a replacement unit.
        use crate::gamecpp::records::{read_unit_in, UnitKey};
        let at = self
            .complexes
            .get(index)
            .copied()
            .flatten()
            .and_then(|id| {
                read_unit_in(
                    UnitKey::Id(id),
                    |_, unit| {
                        let m = unit.physical_model.location.m;
                        Some([m[0][3], m[1][3], m[2][3]])
                    },
                    sim_world,
                )
            })
            .unwrap_or_default();
        crate::ui_host::game_calls_more::center(&mut Ffi, self.camera, at, sim_world, self.owner);
    }
}
