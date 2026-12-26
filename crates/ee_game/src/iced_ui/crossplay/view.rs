//! Draw crossplay into the game's existing graphics device and Iced overlay.
//! The view never borrows a world. Only the simulation thread advances it.
use super::{
    super::{
        chat_input, chat_log, hud,
        hud::remote::Intent,
        mailbox::{mailbox, ScreenMessage as Message},
        modal_dialog as modal, pause_menu, post_game, theme,
        ui_db::UiDb,
        ScreenId,
    },
    link::{Input, Session},
};
use crate::menu::{chat::ChatEvent, main_game_options::OptionsEvent};
use ee_base::string_ids;
use ee_iced::{
    overlay::{Backdrop, Layer},
    Overlay, Target,
};
use ee_play::{
    game::Game,
    gpu::{Gpu, Image},
    scene,
};
use iced_core::{Event, Point, Size};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Instant,
};

mod controls;
use controls::Controls;

enum Dialog {
    Loading,
    Result,
    Confirm(OptionsEvent),
    MatchQuestion,
    Notice,
}

pub(in crate::iced_ui) struct View {
    pub session: Arc<Session>,
    game: Option<Game>,
    map: Option<Gpu>,
    images: HashMap<String, Option<Image>>,
    hud: hud::remote::Session,
    match_forms: hud::dialogs::View,
    pause: pause_menu::PauseMenu,
    chat: chat_input::ChatInputDialog,
    modal: modal::ModalDialogScreen,
    controls: Controls,
    menu: bool,
    composing: bool,
    dialog: Option<Dialog>,
    paused: bool,
    ended: bool,
    summary: post_game::PostGameScreen,
    showing_summary: bool,
    last: Instant,
    log: chat_log::ChatLogDialog,
    reading: bool,
    probes: bool,
    icons: HashSet<String>,
}

fn text(id: u32) -> String {
    u16::try_from(id).ok().and_then(ee_base::util::strings::resource_string).unwrap_or_default().to_owned()
}

fn pause_text(paused: bool) -> pause_menu::Texts {
    let mut labels = pause_menu::Texts::duel(text, paused);
    // The desktop settings screen is owned by the lobby underneath this game.
    for (button, show) in pause_menu::BUTTONS.iter().zip(&mut labels.visible) {
        if button.event == OptionsEvent::Settings {
            *show = false;
        }
    }
    labels
}

impl View {
    pub(in crate::iced_ui) fn new(session: Arc<Session>, db: &UiDb) -> Result<Self, String> {
        let hud = hud::remote::Session::new(hud::Assets::load(db)?, text);
        let mut view = Self {
            session,
            game: None,
            map: None,
            images: Default::default(),
            hud,
            match_forms: hud::dialogs::View::new(db)?,
            pause: pause_menu::PauseMenu::new(pause_menu::Assets::load(db)?, pause_text(false)),
            chat: chat_input::ChatInputDialog::new(chat_input::Assets::load(db)?, Default::default()),
            modal: modal::ModalDialogScreen::new(modal::Assets::load(db)?, Default::default()),
            controls: Default::default(),
            menu: false,
            composing: false,
            dialog: None,
            paused: false,
            ended: false,
            showing_summary: false,
            summary: post_game::PostGameScreen::new(post_game::Assets::load(db)?, Default::default()),
            last: Instant::now(),
            log: chat_log::ChatLogDialog::new(chat_log::Assets::load(db)?, Default::default()),
            reading: false,
            icons: Default::default(),
            probes: std::env::var_os("EE_TEST_UI").is_some(),
        };
        view.prompt(Dialog::Loading, format!("Connecting to {}…", view.session.opponent));
        Ok(view)
    }

    fn prompt(&mut self, dialog: Dialog, message: String) {
        let confirm = matches!(dialog, Dialog::Confirm(_) | Dialog::MatchQuestion);
        let mode = if confirm {
            modal::DialogMode::Question
        } else if matches!(dialog, Dialog::Loading) {
            modal::DialogMode::Cancel
        } else {
            Default::default()
        };
        self.modal.set_snapshot(modal::Snapshot {
            message,
            mode,
            ok_label: text(if confirm { string_ids::IDS_YES } else { string_ids::IDS_MENU_OK }),
            no_label: text(string_ids::IDS_NO),
            cancel_label: text(string_ids::IDS_MENU_CANCEL),
            ..Default::default()
        });
        self.dialog = Some(dialog);
    }

    fn answer(&mut self, yes: bool) {
        match self.dialog.take() {
            Some(Dialog::Loading | Dialog::Result) => self.session.exit(),
            Some(Dialog::MatchQuestion) => self.match_forms.answer(yes),
            Some(Dialog::Confirm(event)) if yes => self.options(event),
            _ => {}
        }
    }

    fn options(&mut self, event: OptionsEvent) {
        if let Some((id, yes)) = event.confirmation() {
            self.prompt(Dialog::Confirm(yes), text(id));
            return;
        }
        match event {
            OptionsEvent::ExitYes => self.session.exit(),
            OptionsEvent::Pause => self.send(Input::Pause(!self.paused)),
            OptionsEvent::ResignYes => {
                if let Some(game) = &mut self.game {
                    game.action("resign", 0, Default::default());
                }
                self.send(Input::Pause(false));
            }
            _ => {}
        }
        self.menu = false;
    }

    fn send(&mut self, input: Input) {
        if let Err(error) = self.session.send(input) {
            if !self.ended {
                self.session.display.lock().error.get_or_insert(error);
            }
        }
    }

    fn intent(&mut self, intent: Intent) {
        match intent {
            Intent::Menu => {
                self.menu = true;
                self.pause.set_texts(pause_text(self.paused));
            }
            Intent::Pause => self.send(Input::Pause(!self.paused)),
            Intent::QuickSave | Intent::QuickLoad | Intent::AutoLoad => {}
            Intent::Messages => {
                self.log.set_texts(self.hud.previous_messages(text));
                self.reading = true;
            }
            Intent::Chat => {
                self.chat.set_snapshot(chat_input::Snapshot::localized(text, self.chat.recipient()));
                self.composing = true;
            }
        }
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::PostGame(msg) => {
                use crate::menu::post_game::PostGameEvent;
                match self.summary.update(msg) {
                    Some(PostGameEvent::Exit) => self.session.exit(),
                    Some(PostGameEvent::Page(tab)) => {
                        crate::gamecpp::global_objects::with_settings_mut(|s| {
                            s.last_open_post_game_stats_page = tab.page() as i32
                        });
                        crate::gamecpp::preferences::save_g_prefs();
                    }
                    _ => {}
                }
            }
            Message::CivBuilder(msg) => {
                self.match_forms.build(msg);
            }
            Message::Diplomacy(msg) => self.match_forms.negotiate(msg, self.controls.mods().shift),
            Message::CivChoice(msg) => self.match_forms.choose(msg),
            Message::Hud(message) => {
                let mut events = Vec::new();
                if let Some(game) = &mut self.game {
                    self.hud.update(game, message, &mut events);
                }
                for intent in events {
                    self.intent(intent);
                }
            }
            Message::PauseMenu(msg) => {
                if let Some(action) = self.pause.update(msg) {
                    self.options(action)
                }
            }
            Message::ModalDialog(msg) => {
                for action in self.modal.update(msg) {
                    if let modal::Action::TriggerButton(button) = action {
                        self.answer(button == modal::DialogButton::Ok);
                    }
                }
            }
            Message::ChatLog(msg) => {
                if self.log.update(msg).is_some() {
                    self.reading = false;
                }
            }
            Message::ChatInput(msg) => {
                for action in self.chat.update(msg) {
                    if let chat_input::Action::Event(event) = action {
                        if event == ChatEvent::Send {
                            let recipients =
                                self.game.as_ref().map(|g| chat_input::Audience::duel(&g.frame)).unwrap_or_default();
                            if let Some(line) = self.chat.match_line(recipients) {
                                self.session.chat.lock().outgoing.push(line);
                            }
                        }
                        self.composing = false;
                    }
                }
            }
            _ => {}
        }
    }

    fn sync(&mut self, size: Size) {
        let (assets, state, paused, finished, error, interface) = {
            let mut next = self.session.display.lock();
            (
                next.assets.take(),
                next.frame.take(),
                next.paused,
                next.finished,
                next.error.take(),
                next.interface.take(),
            )
        };
        if let Some(assets) = assets {
            let mut game = Game::new(assets);
            crate::gamecpp::global_objects::with_settings(|s| {
                game.camera.maximum_zoom_out(s.maximum_zoom_out as u32);
                game.graphics = ee_play::game::Graphics::new(
                    s.texture_filtering as u32,
                    s.trilinear_filter,
                    s.display_shadows,
                    s.unit_lighting,
                    s.model_detail,
                );
                game.camera_input.settings = ee_play::camera_input::Settings {
                    sensitivity: s.mouse_sensitivity,
                    side_scroll: s.side_scroll_speed,
                    grab_scroll: s.grab_scroll_speed,
                };
            });
            self.game = Some(game)
        }
        if self.paused != paused {
            self.paused = paused;
            self.pause.set_texts(pause_text(paused));
        }
        let mut error = error;
        if let Some(game) = &mut self.game {
            game.camera.resize([size.width, size.height]);
            if let Some((response, models)) = state {
                if let Err(problem) = game.receive(response, &models) {
                    error = Some(problem.to_owned());
                } else if matches!(self.dialog, Some(Dialog::Loading)) {
                    self.dialog = None;
                }
            }
            if let Some(shown) = interface {
                self.hud.present(game, &mut self.match_forms, shown);
            }
            if self.controls.focused
                && !self.ended
                && self.dialog.is_none()
                && !self.menu
                && !self.composing
                && !self.reading
                && self.match_forms.active.is_none()
            {
                let dt = self.last.elapsed().as_secs_f32().min(0.1);
                game.move_camera(dt);
            } else {
                game.camera_input.clear();
            }
            if let Some(ping) = &mut game.ping {
                ping.remaining -= self.last.elapsed().as_secs_f32();
                if ping.remaining <= 0. {
                    game.ping = None
                }
            }
            if let Some((_, cue)) = game.take_sound() {
                if let Some(sound) = crate::preload_media::sound_get(cue.row).filter(|_| cue.row != 0) {
                    let volume = crate::preload_media::sound_fields(sound).volume;
                    crate::preload_media::play_sound(sound, volume, 0., 1.);
                }
            }
            if !game.notice.is_empty() {
                self.hud.message(String::new(), std::mem::take(&mut game.notice), clock());
            }
        }
        if let Some(message) = self.match_forms.alert.take() {
            self.prompt(Dialog::Notice, message);
        }
        if let Some(message) = self.match_forms.question.take() {
            self.prompt(Dialog::MatchQuestion, message);
        }
        self.last = Instant::now();
        let lines = std::mem::take(&mut self.session.chat.lock().incoming);
        for (name, line, mine) in lines {
            self.hud.receive(name, line, mine, clock());
        }
        if !self.ended && error.is_none() && !finished {
            if let Some(game) = self.game.as_ref().filter(|game| game.terrain.side > 0) {
                if let Some(query) = self.hud.query(game, &mut self.match_forms, size, self.paused, clock()) {
                    self.send(Input::Interface(Box::new(query)));
                }
            }
        }
        if !self.ended && (error.is_some() || finished) {
            self.ended = true;
            self.match_forms.reset();
            self.reading = false;
            self.menu = false;
            self.composing = false;
            let summary = self.game.as_mut().and_then(|game| game.frame.summary.take());
            if let Some(error) = error {
                self.prompt(Dialog::Result, error);
            } else if let Some(mut texts) =
                summary.and_then(|value| serde_json::from_value::<post_game::Texts>(value).ok())
            {
                use crate::menu::post_game::Tab;
                let saved = crate::gamecpp::global_objects::with_settings(|s| s.last_open_post_game_stats_page);
                texts.initial_tab = Tab::saved(saved.max(1) as u32, texts.is_scenario);
                self.summary.set_texts(texts);
                self.dialog = None;
                self.showing_summary = true;
            } else {
                self.prompt(Dialog::Result, "The game ended without a statistics report.".to_owned());
            }
        }
    }

    fn draw_map(&mut self, target: &Target<'_>) {
        let Some(game) = &self.game else { return };
        if game.terrain.side == 0 {
            return;
        }
        if self.map.as_ref().is_none_or(|pass| !pass.matches(target.device, target.format)) {
            self.images.clear();
            self.map = Some(Gpu::new(target.device, target.queue, target.format, target.physical));
        }
        let gpu = self.map.as_mut().expect("created a map pass");
        gpu.resize(target.physical);
        let list = scene::build(game);
        // Decode a small number of local pictures per frame as they come into
        // view. Use the player's original/4x setting and cosmetic overrides.
        let mut budget = 4;
        for (_, key) in list.keys() {
            if budget == 0 {
                break;
            }
            if !key.is_empty()
                && !self.images.contains_key(key)
                && game.assets.images.contains_key(key)
                && !key.contains(['/', '\\', ':'])
                && !key.starts_with('.')
            {
                let image = theme::texture(key).ok().map(|pic| gpu.image(pic.width, pic.height, &pic.pixels));
                self.images.insert(key.clone(), image);
                budget -= 1;
            }
        }
        gpu.draw(target.view, &list, game.graphics.sampling, |key| self.images.get(key).and_then(Option::as_ref));
    }
}

fn clock() -> u64 {
    ee_base::plat_core::time::milliseconds64()
}

impl View {
    pub(in crate::iced_ui) fn present(
        &mut self,
        system: &mut ee_render::renderer::system::System,
        overlay: &mut Overlay<Message, ScreenId>,
        events: Vec<(Event, Option<Point>)>,
        pointer: Point,
        clipboard: &mut dyn iced_core::Clipboard,
    ) {
        self.handle(events, pointer, overlay);
        crate::rts::frame::overlay(system, &mut |t| {
            let target = Target {
                adapter: t.adapter,
                device: t.device,
                queue: t.queue,
                view: t.view,
                format: t.format,
                physical: t.physical,
                logical: t.logical,
            };
            let size = Size::new(t.logical.0 as f32, t.logical.1 as f32);
            self.hud.frame(clock());
            self.sync(size);
            let ready = self.game.as_ref().is_some_and(|game| game.terrain.side > 0);
            if ready && !self.showing_summary {
                self.draw_map(&target);
            }
            let mut drawn = Vec::new();
            let mut report = String::new();
            let mut layers = Vec::new();
            if let Some(game) = self.game.as_ref().filter(|_| ready) {
                self.hud.screen.set_render_scale(target.scale());
                if self.probes {
                    let controls = self.hud.describe(game, size, 1., 0., &mut self.icons);
                    report = format!(
                        "crossplay {} {} {} {}\n",
                        u8::from(self.paused),
                        game.match_state(),
                        controls,
                        u8::from(self.ended)
                    );
                }
                if !self.showing_summary {
                    self.controls.hit = self.hud.screen.hit_rects(size);
                    self.hud.screen.set_pointer(
                        pointer,
                        !self.menu
                            && !self.composing
                            && !self.reading
                            && self.match_forms.active.is_none()
                            && self.dialog.is_none(),
                        size,
                        clock(),
                    );
                    drawn.push(ScreenId::Hud);
                    layers.push(Layer {
                        key: ScreenId::Hud,
                        initial_focus: None,
                        element: self.hud.screen.view::<ee_iced::Renderer>(size).map(Message::Hud),
                    });
                }
            }
            if let Some(key) = self.match_forms.active {
                self.match_forms.scale(target.scale());
                drawn.push(key);
                let element = match key {
                    ScreenId::Diplomacy => {
                        self.match_forms.diplomacy.view::<ee_iced::Renderer>(size).map(Message::Diplomacy)
                    }
                    ScreenId::CivBuilder => {
                        self.match_forms.builder.view::<ee_iced::Renderer>(size).map(Message::CivBuilder)
                    }
                    _ => self.match_forms.choice.view::<ee_iced::Renderer>(size).map(Message::CivChoice),
                };
                layers.push(Layer { key, initial_focus: None, element });
            }
            if self.showing_summary {
                self.summary.set_render_scale(target.scale());
                drawn.push(ScreenId::PostGame);
                layers.push(Layer {
                    key: ScreenId::PostGame,
                    initial_focus: None,
                    element: self.summary.view::<ee_iced::Renderer>(size).map(Message::PostGame),
                });
            }
            if self.menu {
                self.pause.set_render_scale(target.scale());
                drawn.push(ScreenId::PauseMenu);
                layers.push(Layer {
                    key: ScreenId::PauseMenu,
                    initial_focus: None,
                    element: self.pause.view::<ee_iced::Renderer>(size).map(Message::PauseMenu),
                });
            }
            if self.reading {
                self.log.set_render_scale(target.scale());
                drawn.push(ScreenId::ChatLog);
                layers.push(Layer {
                    key: ScreenId::ChatLog,
                    initial_focus: None,
                    element: self.log.view::<ee_iced::Renderer>(size).map(Message::ChatLog),
                });
            }
            if self.composing {
                self.chat.set_render_scale(target.scale());
                drawn.push(ScreenId::ChatInput);
                layers.push(Layer {
                    key: ScreenId::ChatInput,
                    initial_focus: Some(chat_input::INPUT_ID),
                    element: self.chat.view::<ee_iced::Renderer>(size).map(Message::ChatInput),
                });
            }
            if self.dialog.is_some() {
                self.modal.set_render_scale(target.scale());
                drawn.push(ScreenId::ModalDialog);
                layers.push(Layer {
                    key: ScreenId::ModalDialog,
                    initial_focus: None,
                    element: self.modal.view::<ee_iced::Renderer>(size).map(Message::ModalDialog),
                });
            }
            let backdrop = if ready { Backdrop::Keep } else { Backdrop::Clear(iced_core::Color::BLACK) };
            let messages = overlay.frame(&target, pointer, backdrop, None, clipboard, |_| layers);
            for message in messages {
                self.update(message);
            }
            let orders = self.game.as_mut().map(|game| std::mem::take(&mut game.orders)).unwrap_or_default();
            if !orders.is_empty() && !self.ended {
                self.send(Input::Orders(orders));
            }
            mailbox(|m| {
                m.drawn = drawn;
                m.drawn_frames += 1;
                m.probed = overlay.probed().to_vec();
                m.crossplay_status = report;
                m.text_focused = overlay.text_focused();
                m.focusable_bounds = overlay.focusable_bounds().to_vec();
            });
        });
    }
}
