//! Adapter between the simulation and the iced unit portrait.
use crate::hud::{
    hud_sends, hud_views,
    portrait::{self, Bar, Cancellation, ComplexUnit, PortraitHost, State, TechNode},
};
use crate::ui_host::{str_direct::PortraitHelp, tech_direct, ui14a_direct, ui15a_direct};
use crate::ui_runtime::{uit_direct, uit_globals, uit_lobby, uit_sound};

struct HudPortrait<'a> {
    world: &'a ee_sim::World,
    unit: usize,
    state: State,
    top: bool,
    widths: [f32; 2],
    help: String,
}

impl<'a> HudPortrait<'a> {
    fn new(unit: usize, top: bool, world: &'a ee_sim::World) -> Self {
        Self { unit, top, world, state: State::default(), widths: [0.; 2], help: String::new() }
    }

    fn research_name(&self, node: TechNode) -> Option<&'static [u8]> {
        let id = crate::tech_tree::objects::node_of_handle(node.0)?;
        let data = &self.world.tech().node_data(id)?.fields;
        let name = if data.mMakesUnit {
            crate::gamecpp::records::with_class_at_in(self.world, data.mUnitClass as usize, |class| {
                class.fields().get().mNameStringID as i64
            })?
        } else {
            data.mNameID as i64
        };
        crate::hud::hud_direct::resource_string(name)
    }

    fn improvement_name(&self) -> Option<Vec<u8>> {
        hud_views::unit_owner(
            crate::gamecpp::records::UnitKey::Handle(self.unit),
            |world, unit, owner| {
                let stats = world.upgrade(unit.unit.mStats?.raw() as u64)?;
                let base = world.class(stats.class_id()?)?;
                let kind = world.class(unit.unit.mUnitClass?)?.fields.mUnitType;
                let improvement = owner.player().fields.mQueued.first_improvement(kind);
                ee_sim::units::improve::ee_units_improvement_name(&base.fields, improvement as i32)
            },
            self.world,
        )
    }
}

impl PortraitHost for HudPortrait<'_> {
    fn state(&mut self) -> State {
        self.state
    }
    fn set_state(&mut self, state: State) {
        self.state = state;
    }
    fn complex(&mut self) -> ComplexUnit {
        ComplexUnit(uit_direct::mg_unit_complex(self.unit, self.world))
    }
    fn local(&mut self, unit: ComplexUnit) -> bool {
        hud_views::portrait_local(unit.0 as i64, self.world)
    }
    fn production(&mut self, unit: ComplexUnit) -> i32 {
        hud_views::portrait_production(unit.0 as i64, self.world)
    }
    fn research(&mut self, unit: ComplexUnit) -> i64 {
        hud_views::portrait_research(unit.0 as i64, self.world)
    }
    fn improvement(&mut self, unit: ComplexUnit) -> i64 {
        ui14a_direct::pt_researched(unit.0, self.world)
    }
    fn cost(&mut self, unit: ComplexUnit) -> u32 {
        ui15a_direct::pt_total_cost(unit.0, self.world) as u32
    }
    fn max_points(&mut self) -> u32 {
        uit_lobby::pt_points_max() as u32
    }
    fn node(&mut self, technology: i64) -> Option<TechNode> {
        let node = tech_direct::pt_node(technology, self.world);
        (node != 0).then_some(TechNode(node))
    }
    fn build_scale(&mut self, node: TechNode) -> Option<f32> {
        uit_direct::portrait_build_scale(self.unit, node.0, self.world)
    }
    fn build_time(&mut self, node: TechNode) -> i32 {
        uit_globals::pt_node_build_time(node.0, self.world) as i32
    }
    fn improvement_time(&mut self, unit: ComplexUnit, improvement: i64) -> i32 {
        let level = ui15a_direct::pt_improvement_level(unit.0, improvement, self.world);
        if level as i32 == 1 {
            ui15a_direct::pt_improvement_time(improvement) as i32
        } else {
            ui15a_direct::pt_improvement_time2(improvement) as i32
        }
    }
    fn progress(&mut self, unit: ComplexUnit) -> f32 {
        ui14a_direct::pt_progress(unit.0, self.world)
    }
    fn rect(&mut self) -> [f32; 4] {
        [0., 0., 1., 1.]
    }
    fn set_bar(&mut self, bar: Bar, rect: [f32; 4]) {
        // Iced restores the extra improvement pixel at layout time.
        match bar {
            Bar::Training => self.widths[0] = rect[2] - rect[0],
            Bar::Improvement => self.widths[1] = rect[2] - rect[0] - 1.0,
        }
    }
    fn contains(&mut self, _rect: [f32; 4]) -> bool {
        self.top
    }
    fn building(&mut self) -> bool {
        ui15a_direct::portrait_unit_building(self.unit, self.world)
    }
    fn alive(&mut self) -> bool {
        uit_direct::portrait_unit_alive(self.unit, self.world)
    }
    fn research_help(&mut self, node: TechNode) {
        self.help = PortraitHelp::Research.format(self.research_name(node).unwrap_or_default());
    }
    fn improvement_help(&mut self) {
        self.help = PortraitHelp::Improvement.format(self.improvement_name().as_deref().unwrap_or_default());
    }
    fn cancel(&mut self, unit: ComplexUnit, action: Cancellation) {
        let id = ee_sim::ids::SavedUnitId::new(hud_views::unit_id(unit.0 as i64, self.world) as u32);
        let message = hud_sends::portrait(id, action);
        hud_sends::send(&message);
        uit_sound::pt_sound();
    }
}

pub(crate) fn hud_portrait(unit: usize, sim_world: &ee_sim::World) -> crate::iced_ui::hud_model::SelectedPortrait {
    use crate::iced_ui::hud::{PortraitFace, PortraitProgress};
    let Some(handle) = ee_sim::ids::UnitHandle::from_raw(unit) else { return Default::default() };
    let button = uit_direct::unit_stats_button(handle, sim_world);
    let icon_id = (button != 0).then(|| uit_direct::mg_object_id(button) as i32);
    let mut host = HudPortrait::new(unit, false, sim_world);
    portrait::update(&mut host);
    let progress = PortraitProgress {
        training: host.state.training.then_some(host.widths[0].clamp(0.0, 1.0)),
        improvement: host.state.improvement.then_some(host.widths[1]),
    };
    let mut help = [String::new(), String::new()];
    if progress.training.is_some() || progress.improvement.is_some() {
        for (slot, top) in help.iter_mut().zip([true, false]) {
            host.top = top;
            portrait::help(&mut host);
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
        let w = sim_world;
        ee_sim::units::ffi::UnitLookup::Live.resolve_in(w, id)
    };
    if unit == 0 {
        return;
    }
    let mut host = HudPortrait::new(unit, top, sim_world);
    portrait::update(&mut host);
    portrait::mouse_down(&mut host);
}
