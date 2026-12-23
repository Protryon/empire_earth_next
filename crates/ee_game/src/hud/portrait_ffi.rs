//! Adapter between the simulation and the iced unit portrait.
use crate::hud::{
    hud_sends, hud_views,
    portrait::{self, Bar, Cancellation, PortraitHost, State},
};
use crate::ui_host::{str_direct::PortraitHelp, tech_direct, ui15a_direct};
use crate::ui_runtime::{uit_direct, uit_lobby, uit_sound};
use ee_sim::ids::{TechNodeId, UnitHandle};

struct HudPortrait<'a> {
    world: &'a ee_sim::World,
    unit: UnitHandle,
    state: State,
    top: bool,
    widths: [f32; 2],
    help: String,
}

impl<'a> HudPortrait<'a> {
    fn new(unit: UnitHandle, top: bool, world: &'a ee_sim::World) -> Self {
        Self { unit, top, world, state: State::default(), widths: [0.; 2], help: String::new() }
    }

    fn research_name(&self, node: TechNodeId) -> Option<&'static [u8]> {
        let data = &self.world.tech().node_data(node)?.fields;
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
            crate::gamecpp::records::UnitKey::of(self.unit),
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
    fn complex(&mut self) -> Option<UnitHandle> {
        UnitHandle::from_raw(crate::gamecpp::records::complex_of_in(self.unit, self.world))
    }
    fn local(&mut self, unit: UnitHandle) -> bool {
        hud_views::portrait_local(unit, self.world)
    }
    fn production(&mut self, unit: UnitHandle) -> i32 {
        hud_views::portrait_production(unit, self.world)
    }
    fn research(&mut self, unit: UnitHandle) -> i32 {
        hud_views::portrait_research(unit, self.world)
    }
    fn improvement(&mut self, unit: UnitHandle) -> Option<u32> {
        hud_views::portrait_queue(unit, self.world).0
    }
    fn cost(&mut self, unit: UnitHandle) -> u32 {
        ui15a_direct::pt_total_cost(unit, self.world)
    }
    fn max_points(&mut self) -> u32 {
        uit_lobby::pt_points_max()
    }
    fn node(&mut self, technology: i32) -> Option<TechNodeId> {
        tech_direct::up_node(technology.into(), self.world)
    }
    fn build_scale(&mut self, node: TechNodeId) -> Option<f32> {
        uit_direct::portrait_build_scale(self.unit, node, self.world)
    }
    fn build_time(&mut self, node: TechNodeId) -> i32 {
        ee_sim::tech::tree_objects::build_time(self.world, node)
    }
    fn improvement_time(&mut self, unit: UnitHandle, improvement: u32) -> i32 {
        ui15a_direct::pt_improvement_time(unit, improvement, self.world)
    }
    fn progress(&mut self, unit: UnitHandle) -> f32 {
        hud_views::portrait_queue(unit, self.world).1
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
    fn research_help(&mut self, node: TechNodeId) {
        self.help = PortraitHelp::Research.format(self.research_name(node).unwrap_or_default());
    }
    fn improvement_help(&mut self) {
        self.help = PortraitHelp::Improvement.format(self.improvement_name().as_deref().unwrap_or_default());
    }
    fn cancel(&mut self, unit: UnitHandle, action: Cancellation) {
        let id = ee_sim::ids::SavedUnitId::new(hud_views::unit_id(unit, self.world));
        let message = hud_sends::portrait(id, action);
        hud_sends::send(&message);
        uit_sound::pt_sound();
    }
}

pub(crate) fn hud_portrait(
    unit: Option<UnitHandle>,
    sim_world: &ee_sim::World,
) -> crate::iced_ui::hud_model::SelectedPortrait {
    use crate::iced_ui::hud::{PortraitFace, PortraitProgress};
    let Some(unit) = unit else { return Default::default() };
    let button = uit_direct::unit_stats_button(unit, sim_world);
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
        unit_id: Some(hud_views::unit_id(unit, sim_world)),
        face: PortraitFace { icon_id, progress },
        help,
    }
}

pub(crate) fn cancel_hud(_owner: &crate::sim_world::WorldCell, id: u32, top: bool, sim_world: &ee_sim::World) {
    let unit = UnitHandle::from_raw(ee_sim::units::ffi::UnitLookup::Live.resolve_in(sim_world, id));
    let Some(unit) = unit else { return };
    let mut host = HudPortrait::new(unit, top, sim_world);
    portrait::update(&mut host);
    portrait::mouse_down(&mut host);
}
