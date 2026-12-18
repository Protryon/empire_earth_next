//! The iced HUD borrows a unit for one portrait refresh or input event.
use crate::hud::portrait::{self, PortraitHost};

struct HudPortrait {
    unit: usize,
    state: i64,
    top: bool,
    widths: [f32; 2],
    help: String,
}

impl HudPortrait {
    fn new(unit: usize, top: bool) -> Self {
        Self { unit, top, state: 0, widths: [0.; 2], help: String::new() }
    }
}

impl PortraitHost for HudPortrait {
    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32], sim_world: &ee_sim::World) -> i64 {
        use crate::hud::{hud_sends, hud_views, portrait::*};
        use crate::ui_host::{str_direct, tech_direct, ui14a_direct, ui15a_direct};
        use crate::ui_runtime::{uit_direct, uit_globals, uit_lobby, uit_sound};
        if let Some(value) = hud_views::portrait(op, a, sim_world) {
            return value;
        }
        if let Some(message) = hud_sends::portrait(op, || hud_views::unit_id(a, sim_world), b) {
            hud_sends::send(&message);
            return 0;
        }
        match op {
            EE_SCREENS_PT_OP_STATE => return self.state,
            EE_SCREENS_PT_OP_SET_STATE => self.state = a,
            EE_SCREENS_PT_OP_COMPLEX | EE_SCREENS_PT_OP_COMPLEX_FIELD => {
                return uit_direct::mg_unit_complex(self.unit, sim_world) as i64
            }
            EE_SCREENS_PT_OP_RECT => f.copy_from_slice(&[0.0, 0.0, 1.0, 1.0]),
            EE_SCREENS_PT_OP_SET_BAR => {
                // The original improvement bar includes one extra pixel. Restore it at layout time.
                self.widths[a as usize] = f[2] - f[0] - if a == 1 { 1.0 } else { 0.0 };
            }
            EE_SCREENS_PT_OP_CONTAINS => return self.top as i64,
            EE_SCREENS_PT_OP_BUILDING => return ui15a_direct::portrait_unit_building(self.unit, sim_world) as i64,
            EE_SCREENS_PT_OP_ALIVE => return uit_direct::portrait_unit_alive(self.unit, sim_world) as i64,
            EE_SCREENS_PT_OP_SCALE => {
                return uit_direct::portrait_build_scale(self.unit, a as usize, sim_world)
                    .map_or(-1, |scale| scale.to_bits() as i64);
            }
            EE_SCREENS_PT_OP_HELP_RESEARCH | EE_SCREENS_PT_OP_HELP_IMPROVEMENT => {
                str_direct::pt_strings_clear();
                str_direct::pt_name_clear();
                if op == EE_SCREENS_PT_OP_HELP_RESEARCH {
                    str_direct::pt_format_research();
                    if uit_direct::pt_node_makes_unit(a as usize, sim_world) {
                        ui14a_direct::pt_name_unit_class(a as usize, sim_world);
                    } else {
                        ui14a_direct::pt_name_node(a as usize, sim_world);
                    }
                } else {
                    str_direct::pt_format_improvement();
                    ui15a_direct::portrait_improvement_name(self.unit, sim_world);
                }
                self.help = str_direct::portrait_help();
            }
            EE_SCREENS_PT_OP_NODE => return tech_direct::pt_node(a, sim_world) as i64,
            EE_SCREENS_PT_OP_RESEARCHED => return ui14a_direct::pt_researched(a as usize, sim_world),
            EE_SCREENS_PT_OP_BUILD_TIME => return uit_globals::pt_node_build_time(a as usize, sim_world),
            EE_SCREENS_PT_OP_IMPROVEMENT_LEVEL => return ui15a_direct::pt_improvement_level(a as usize, b, sim_world),
            EE_SCREENS_PT_OP_IMPROVEMENT_TIME => {
                return if a == 1 {
                    ui15a_direct::pt_improvement_time(b)
                } else {
                    ui15a_direct::pt_improvement_time2(b)
                }
            }
            EE_SCREENS_PT_OP_PROGRESS => return ui14a_direct::pt_progress(a as usize, sim_world).to_bits() as i64,
            EE_SCREENS_PT_OP_TOTAL_COST => return ui15a_direct::pt_total_cost(a as usize, sim_world),
            EE_SCREENS_PT_OP_POINTS_MAX => return uit_lobby::pt_points_max(),
            EE_SCREENS_PT_OP_SOUND => uit_sound::pt_sound(),
            _ => {}
        }
        0
    }
}

pub(crate) fn hud_portrait(unit: usize, sim_world: &ee_sim::World) -> crate::iced_ui::hud_model::SelectedPortrait {
    use crate::hud::hud_views;
    use crate::iced_ui::hud::{PortraitFace, PortraitProgress};
    use crate::ui_runtime::uit_direct;
    if unit == 0 {
        return Default::default();
    }
    let button = uit_direct::unit_stats_button(unit, sim_world);
    let icon_id = (button != 0).then(|| uit_direct::mg_object_id(button) as i32);
    let mut host = HudPortrait::new(unit, false);
    portrait::update(&mut host, sim_world);
    let progress = PortraitProgress {
        training: (host.state & (1 << 32) != 0).then_some(host.widths[0].clamp(0.0, 1.0)),
        improvement: (host.state & (1 << 33) != 0).then_some(host.widths[1]),
    };
    let mut help = [String::new(), String::new()];
    if progress.training.is_some() || progress.improvement.is_some() {
        for (slot, top) in help.iter_mut().zip([true, false]) {
            host.top = top;
            portrait::help(&mut host, sim_world);
            *slot = core::mem::take(&mut host.help);
        }
    }
    crate::iced_ui::hud_model::SelectedPortrait {
        unit_id: Some(hud_views::unit_id(unit as i64, sim_world) as u32),
        face: PortraitFace { icon_id, progress },
        help,
    }
}

pub(crate) fn cancel_hud(_owner: &crate::sim_world::WorldCell, id: u32, top: bool, sim_world: &ee_sim::World) {
    let unit = {
        let w = &*sim_world;
        ee_sim::units::ffi::UnitLookup::Live.resolve_in(w, id)
    };
    if unit == 0 {
        return;
    }
    let mut host = HudPortrait::new(unit, top);
    portrait::update(&mut host, sim_world);
    portrait::mouse_down(&mut host, sim_world);
}
