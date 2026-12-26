//! Dialogs belonging to a running game. The local UI may browse freely,
//! but only a validated turn can change a player's civilization or resources.
use super::super::{
    civ_choice as view,
    hud::dialogs::{Change, Command},
};
use crate::civilization::{
    civ_choice::{self, ChoiceCalls, CivChoice, CivChoiceEvent, FormHost},
    civ_whole_ffi::Host,
};
use crate::ui_host::game_cpp::Ffi;
use crate::ui_runtime::ui_game::CivilizationRules;
use ee_sim::{tech::civ_file::Civilization, World};
use std::collections::VecDeque;
struct Viewer(ee_sim::ids::PlayerId);

impl CivilizationRules for Viewer {
    fn can_buy_civilization(&mut self, world: &mut World) -> bool {
        !ee_web_sim::rules(world).is_scenario_game
    }
    fn custom_civilizations(&mut self, world: &mut World) -> bool {
        ee_web_sim::rules(world).allow_custom_civs
    }
    fn civilization_chosen(&mut self, world: &mut World) -> bool {
        builder::purchased(world, self.0)
    }
}

mod builder;
pub(super) mod diplomacy;

#[derive(Default)]
pub(super) struct Forms {
    choice: Option<CivChoice>,
    builder: Option<builder::Builder>,
    calls: Calls,
    clock_stage: u8,
    diplomacy: Option<diplomacy::Form>,
}

#[derive(Default)]
struct Calls {
    posted: VecDeque<CivChoiceEvent>,
    change: Option<Change>,
}

impl ChoiceCalls<Host> for Calls {
    fn string(&mut self, id: u32) -> Option<Vec<u8>> {
        ChoiceCalls::string(&mut Ffi, id)
    }
    fn civilizations(&mut self, catalog: &Host) -> u32 {
        Ffi.civilizations(catalog)
    }
    fn civilization_name(&mut self, catalog: &Host, i: u32) -> Option<Vec<u8>> {
        Ffi.civilization_name(catalog, i)
    }
    fn civilization_file(&mut self, catalog: &Host, i: u32) -> Option<Vec<u8>> {
        Ffi.civilization_file(catalog, i)
    }
    fn load(&mut self, file: &[u8], world: &mut World) -> ee_base::fs::Result<Civilization> {
        ChoiceCalls::load(&mut Ffi, file, world)
    }
    fn request(&mut self, civ: &Civilization, _: &mut World) {
        self.change = Some(Change::Orders(vec![purchase(&civ.name, &civ.upgrades)]));
    }
    fn pause(&mut self, _: &mut World) {} // The parent event loop owns the clock.
    fn post(&mut self, event: CivChoiceEvent, _: &mut World) {
        self.posted.push_back(event);
    }
    fn close(&mut self) {
        self.change.get_or_insert(Change::Close);
    }
    fn pop(&mut self, _: &mut World) {
        self.close();
    }
    fn message(&mut self, text: &[u8], _: &mut World) {
        self.change = Some(Change::Alert(String::from_utf8_lossy(text).into_owned()));
    }
}

fn purchase(name: &[u8], upgrades: &[ee_sim::ids::CivUpgrade]) -> ee_web_api::Order {
    let civilization = ee_web_api::Civilization {
        name: String::from_utf8_lossy(ee_base::ustring::until_nul(name)).into_owned(),
        upgrades: upgrades.iter().map(|id| id.to_record()).collect(),
    };
    ee_web_api::Order { kind: "civilization".into(), civilization: Some(civilization), ..Default::default() }
}

impl Forms {
    /// The standalone server applies the same timers as the desktop server.
    /// Mirror their published state for this viewer, even after loading a game.
    pub(super) fn tick(
        &mut self,
        mut command: Option<Command>,
        me: ee_sim::ids::PlayerId,
        world: &World,
    ) -> (Option<Command>, Option<String>) {
        use crate::iced_ui::{hud::Control, hud_model};
        use ee_sim::netmsg::bodies::ChatText;
        let clock = world.saved_physics();
        let needs_choice = !ee_web_sim::rules(world).is_scenario_game && !builder::purchased(world, me);
        let choosing = self.choice.is_some() || self.builder.is_some();
        let blink = needs_choice && clock.civ_timer_runs && !choosing;
        hud_model::record_blink(Control::CivBuilder, blink);
        hud_model::record_visible(Control::CivBuilderAlert, blink);
        hud_model::record_blink(Control::CivBuilderAlert, blink);
        let stage = if !clock.civ_timer_runs && clock.civ_timer_second_warning {
            3
        } else if clock.civ_timer_second_warning {
            2
        } else if clock.civ_timer_first_warning {
            1
        } else {
            0
        };
        if !needs_choice || stage <= self.clock_stage {
            return (command, None);
        }
        if stage == 3 && !choosing {
            if command.is_some() || self.diplomacy.is_some() {
                return (command, None);
            }
            command = Some(Command::Civilization);
        }
        self.clock_stage = stage;
        let message = if stage == 3 { ChatText::SelectionExpired } else { ChatText::RunningOut };
        let text = crate::gamecpp::wstr::resource_text(crate::gamecpp::message::chat_text_id(message))
            .map(|s| String::from_utf8_lossy(&s).into_owned());
        (command, text)
    }

    pub(super) fn process(
        &mut self,
        command: Command,
        me: ee_sim::ids::PlayerId,
        online: bool,
        camera: &ee_render::camera::GameCamera,
        world: &mut World,
    ) -> Option<Change> {
        if matches!(command, Command::Diplomacy) {
            self.diplomacy = Some(diplomacy::Form::open(world, online, me));
        }
        if let Some(form) = self.diplomacy.as_mut() {
            use crate::iced_ui::diplomacy::Action;
            match command {
                Command::Diplomacy => {}
                Command::Negotiate { action, shift } => form.apply(action, shift, world),
                Command::Cancel => {
                    form.apply(Action::Event(crate::menu::diplomacy::DiplomacyEvent::Cancel), false, world)
                }
                _ => return None,
            }
            let change = form.response(world);
            if matches!(change, Change::Orders(_)) {
                self.diplomacy = None;
            }
            return Some(change);
        }
        if matches!(command, Command::Civilization) {
            self.choice = None;
            self.builder = None;
            self.calls = Default::default();
            if !Viewer(me).use_predefined(world) {
                self.builder = Some(builder::Builder::open(online, camera, world));
            }
        }
        if let Some(builder) = self.builder.take() {
            let mut builder = builder.process(command, world);
            let change = builder.response();
            if !matches!(change, Change::Orders(_) | Change::Close) {
                self.builder = Some(builder);
            }
            return Some(change);
        }
        let calls = &mut self.calls;
        match command {
            Command::Civilization => {
                self.choice = Some(Default::default());
                calls.posted.push_back(CivChoiceEvent::Open);
            }
            Command::Choose(view::Action::SelectCiv(i)) => {
                let state = self.choice.as_mut()?;
                calls.posted.extend(civ_choice::click_line(&mut state.form, i));
            }
            Command::Choose(view::Action::Event(event)) => calls.posted.push_back(event),
            Command::Cancel => calls.posted.push_back(CivChoiceEvent::Cancel),
            _ => return None,
        }
        let state = self.choice.as_mut()?;
        let mut catalog = Host::catalog(Ffi, world);
        while let Some(event) = calls.posted.pop_front() {
            let mut host = FormHost { game: calls, cb: &mut catalog, form: &mut state.form };
            civ_choice::dispatch(&mut host, &mut state.loads, event, world);
        }
        let change = calls.change.take().unwrap_or_else(|| Change::Choice(view::Snapshot::read(&mut state.form)));
        if matches!(change, Change::Orders(_) | Change::Close) {
            self.choice = None;
        }
        Some(change)
    }
}
