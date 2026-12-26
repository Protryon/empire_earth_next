//! In-process host for the existing builder. Own the editable copy and
//! navigation here. Only a confirmed order can change the shared world.
use super::{purchase, Change, Command};
use crate::civilization::{
    civ_builder::{self, BuilderResult, CivBuilderEvent},
    civ_builder_model::{BuilderForm, CivBuilderForms, FileDialog},
    civ_edit::Editable,
    civ_whole::{
        self, BuilderEvent, BuilderSound, CbHost, CivCatalog, CivGame, CivQuestion, LangString, LevelValues,
        MainControl,
    },
    civ_whole_ffi::{self, Host},
    saved_file::SaveError,
    CivSource,
};
use crate::iced_ui::{civ_builder as ui, ScreenId};
use crate::ui_host::game_cpp::Ffi;
use ee_audio::sound::managerobj::SampleId;
use ee_sim::{
    ids::{CivUpgrade, PlayerId},
    tech::civ_file::Civilization,
    World,
};
use std::sync::Arc;

pub(super) struct Builder {
    catalog: Host,
    model: CivBuilderForms,
    edited: Option<Arc<Editable>>,
    stack: Vec<BuilderForm>,
    online: bool,
    question: Option<CivQuestion>,
    change: Option<Change>,
}

pub(super) fn purchased(world: &World, me: PlayerId) -> bool {
    world
        .player(me)
        .is_none_or(|p| p.saved.civ_upgrades_purchased || p.saved.civilization_chosen || p.saved.civilization_locked)
}

impl Builder {
    pub(super) fn open(online: bool, camera: &ee_render::camera::GameCamera, world: &mut World) -> Self {
        let mut host = Self {
            catalog: Host::catalog(Ffi, world),
            model: Default::default(),
            edited: None,
            stack: Vec::new(),
            online,
            question: None,
            change: None,
        };
        if civ_whole::edit_civilization(&mut host, camera, world).is_err() {
            host.stack.clear();
        }
        host
    }

    pub(super) fn process(mut self, command: Command, world: &mut World) -> Self {
        let Some(form) = self.stack.last().copied() else { return self };
        if let Command::Answer(yes) = command {
            if let Some(q) = self.question.take().filter(|_| yes) {
                civ_whole::answer(&mut self, q, world);
            }
            return self;
        }
        if self.question.is_some() {
            return self;
        }
        let actions = match command {
            Command::Build(actions) => actions,
            Command::Cancel => vec![ui::Action::Event(match form {
                BuilderForm::Name => CivBuilderEvent::CancelName,
                BuilderForm::Load => CivBuilderEvent::CancelLoad,
                BuilderForm::Save => CivBuilderEvent::CancelSave,
                BuilderForm::Builder => CivBuilderEvent::CancelChanges,
            })],
            _ => return self,
        };
        for action in actions {
            for event in action.apply(&mut self.model) {
                let Some(&form) = self.stack.last() else { return self };
                let mut handler = BuilderEvent { host: self, form };
                let _ = civ_builder::dispatch(&mut handler, event, world);
                self = handler.host;
                if self.question.is_some() || self.change.is_some() {
                    return self;
                }
            }
        }
        self
    }

    pub(super) fn response(&mut self) -> Change {
        if let Some(change) = self.change.take() {
            return change;
        }
        let Some(&form) = self.stack.last() else { return Change::Close };
        Change::Builder(Box::new(ui::Snapshot::read(&self.model, form, &mut ui::live::GameTexts)))
    }
}

impl CbHost for Builder {
    fn forms<R>(&mut self, f: impl FnOnce(&mut CivBuilderForms) -> R) -> R {
        f(&mut self.model)
    }
    fn set_edited(&mut self, edit: Option<Arc<Editable>>) {
        self.edited = edit;
    }
    fn top_screen(&mut self) -> Option<ScreenId> {
        self.stack.last().map(|f| f.screen())
    }
    fn push(&mut self, form: BuilderForm, _: &mut World) {
        self.stack.push(form);
        if form == BuilderForm::Builder {
            self.model.shown = self.model.open_buttons.unwrap_or_default();
        }
    }
    fn push_choice(&mut self, _: &mut World) {} // Choice is opened by the parent.
    fn close_top_form(&mut self) {
        self.stack.pop();
    }
    fn fill_files(&mut self, dialog: FileDialog) {
        civ_whole_ffi::fill_files(self, dialog);
    }
    fn delete_selected_file(&mut self, dialog: FileDialog) -> bool {
        civ_whole_ffi::delete_selected_file(self, dialog)
    }
}

impl CivCatalog for Builder {
    fn edited(&mut self) -> Option<Arc<Editable>> {
        self.edited.clone()
    }
    fn string(&mut self, id: u32) -> LangString {
        self.catalog.string(id)
    }
    fn percent(&mut self, value: f32) -> Vec<u8> {
        self.catalog.percent(value)
    }
    fn level(&mut self, u: CivUpgrade, w: &World) -> Option<LevelValues> {
        self.catalog.level(u, w)
    }
    fn extra_cost(&mut self, u: CivUpgrade, w: &World) -> i32 {
        self.catalog.extra_cost(u, w)
    }
    fn base_cost(&mut self, u: CivUpgrade, w: &World) -> i32 {
        self.catalog.base_cost(u, w)
    }
    fn category_name_id(&mut self, i: u32, w: &World) -> Option<u32> {
        self.catalog.category_name_id(i, w)
    }
    fn level_name_id(&mut self, i: u32, w: &World) -> u32 {
        self.catalog.level_name_id(i, w)
    }
    fn upgrades(&mut self, w: &World) -> Vec<CivUpgrade> {
        self.catalog.upgrades(w)
    }
    fn purchased_upgrades(&mut self, c: CivSource, w: &World) -> Vec<CivUpgrade> {
        self.catalog.purchased_upgrades(c, w)
    }
}

impl CivGame for Builder {
    fn reserved_name_message(&mut self, name: &[u8], w: &World) -> Option<Vec<u8>> {
        self.catalog.reserved_name_message(name, w)
    }
    fn upgrade_key(&mut self, u: CivUpgrade, w: &World) -> Option<Vec<u8>> {
        self.catalog.upgrade_key(u, w)
    }
    fn quote(&mut self, text: &[u8]) -> Vec<u8> {
        self.catalog.quote(text)
    }
    fn available_points(&mut self, c: CivSource, w: &World) -> i32 {
        self.catalog.available_points(c, w)
    }
    fn max_points(&mut self, c: CivSource, w: &World) -> i32 {
        self.catalog.max_points(c, w)
    }
    fn is_unchanged(&mut self, c: CivSource, w: &World) -> bool {
        self.catalog.is_unchanged(c, w)
    }
    fn civilization_name(&mut self, c: CivSource, w: &World) -> Vec<u8> {
        self.catalog.civilization_name(c, w)
    }
    fn request_upgrades(&mut self, _: PlayerId, name: &[u8], upgrades: &[CivUpgrade], _: &mut World) {
        self.change = Some(Change::Orders(vec![purchase(name, upgrades)]));
    }
    fn is_multiplayer(&mut self) -> bool {
        self.online
    }
    fn has_game_result(&mut self, w: &World) -> bool {
        self.catalog.has_game_result(w)
    }
    fn pause(&mut self) -> BuilderResult<bool> {
        Ok(false)
    }
    fn unpause(&mut self) {}
    fn player_civilization(&mut self, w: &World) -> Option<CivSource> {
        self.catalog.player_civilization(w)
    }
    fn player_id(&mut self, w: &World) -> PlayerId {
        self.catalog.player_id(w)
    }
    fn civilization_chosen(&mut self, w: &World) -> bool {
        purchased(w, self.player_id(w))
    }
    fn civilization_locked(&mut self, w: &World) -> bool {
        self.civilization_chosen(w)
    }
    // Opening an editor is local. Locking happens on the grant, identically on all peers.
    fn set_civilization_chosen(&mut self, _: &mut World) {}
    fn set_civilization_locked(&mut self, _: &mut World) {}
    fn can_buy_civilization(&mut self, w: &World) -> bool {
        !ee_web_sim::rules(w).is_scenario_game
    }
    fn campaign_name(&mut self, _: &World) -> Option<Vec<u8>> {
        None
    }
    fn allows_custom_civilizations(&mut self, w: &World) -> bool {
        ee_web_sim::rules(w).allow_custom_civs
    }
    fn load_sound(&mut self, _: BuilderSound) -> Option<SampleId> {
        None
    }
    fn unload_sound(&mut self, _: SampleId) {}
    fn play_sound(&mut self, _: SampleId) {}
    fn message(&mut self, text: &[u8]) {
        self.change = Some(Change::Alert(String::from_utf8_lossy(text).into_owned()));
    }
    fn ask(&mut self, text: &[u8], q: CivQuestion) {
        self.question = Some(q);
        self.change = Some(Change::Question(String::from_utf8_lossy(text).into_owned()));
    }
    fn set_main_form_blinking(&mut self, _: bool) {}
    fn has_main_form(&mut self) -> bool {
        false
    }
    fn set_main_control_blinking(&mut self, _: MainControl, _: bool) {}
    fn set_main_control_shown(&mut self, _: MainControl, _: bool) {}
    fn has_saved_file(&mut self, file: &[u8]) -> bool {
        self.catalog.has_saved_file(file)
    }
    fn write_saved_file(&mut self, file: &[u8], bytes: &[u8]) -> Result<(), SaveError> {
        self.catalog.write_saved_file(file, bytes)
    }
    fn reload_players(&mut self, _: &[u8], _: &mut World) {}
    fn load_civilization_file(&mut self, name: &[u8], w: &World) -> ee_base::fs::Result<Civilization> {
        self.catalog.load_civilization_file(name, w)
    }
}
