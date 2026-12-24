//! The media, game and AI effect types over the effect screen's controls (`editor_effects.rs`): `EESETSETMedia`
//! (`EESETSETMediaPlayGraphic`, `EESETSETMediaChangeText`, `EESETSETMediaSendDialog`, `EESETSETMediaSendMessage`),
//! `EESETSETGame` (`EESETSETGameDayNight`, `EESETSETGameCycleTime`, `EESETSETGameCalamity`,
//! `EESETSETGameGraphicEffect`, `EESETSETGameStartCinematic`, `EESETSETGameEndCinematic`,
//! `EESETSETGameAmbientWeather`) and `EESETSETAI` (`EESETSETModifyAIMilitaryTarget`,
//! `EESETSETCreateAIMilitaryGroup`, `EESETSETBuildObject`, `EESETSETMaintainObject`, `EESETSETToggleAI`,
//! `EESETSETSetAIAttribute`, `EESETSETSetFavoriteUnit`).

// the entry's `c_ulong`/`c_long` fields are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::editor::editor_effects::*;
use crate::editor::editor_tscreen::EffectHelp;
use ee_sim::scenario::kinds::{ComputerAction, GameAction, MediaKind};

// ---- media

/// The media family (`EESETSETMedia`; its play-sound type always uses the file name).
#[derive(Debug, Default)]
pub struct MediaTypes {
    pub action: Shown<MediaKind>,
}

impl MediaTypes {
    pub fn call<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        let cur = || self.action.get();
        match slot {
            DetailEvent::ChangeAction => {
                media(c, cur(), DetailEvent::Hide, sim_world);
                if let Some(action) = c.choice(0).selected.and_then(MediaKind::from_code) {
                    self.action.set(Some(action));
                }
                media(c, cur(), DetailEvent::Show, sim_world);
                media(c, cur(), DetailEvent::Load, sim_world);
                rename_by_action(c, cur().map(|action| action.code() + IDS_TRIGGER_MEDIA_EFFECT_FIRST), sim_world);
            }
            DetailEvent::Store => {
                if let Some(action) = c.choice(0).selected.and_then(MediaKind::from_code) {
                    c.fields.media_action = action.code();
                    self.action.set(Some(action));
                }
                media(c, cur(), DetailEvent::Hide, sim_world);
                media(c, cur(), DetailEvent::Store, sim_world);
            }
            DetailEvent::Hide => {
                c.hide(Caption, 0);
                c.hide(Caption, 1);
                c.hide_choice(0);
                media(c, cur(), DetailEvent::Hide, sim_world);
            }
            DetailEvent::Load => {
                let action = c.fields.media_action;
                self.action.set(MediaKind::from_code(action));
                c.select_choice(0, action);
                media(c, cur(), DetailEvent::Show, sim_world);
                media(c, cur(), DetailEvent::Load, sim_world);
            }
            DetailEvent::Show => show_actions(
                c,
                IDS_MEDIA_EFFECT,
                206.0,
                IDS_TRIGGER_MEDIA_EFFECT_FIRST,
                IDS_SEND_CHAT_MESSAGE,
                sim_world,
            ),
            DetailEvent::UpdateName => {
                rename_by_action(c, cur().map(|action| action.code() + IDS_TRIGGER_MEDIA_EFFECT_FIRST), sim_world)
            }
        }
    }
}

/// "File name (include .mp3 or .wav)".
fn file_name_text<H: DetailHost + ?Sized>(c: &mut Fx<H>, sim_world: &mut ee_sim::World) -> Vec<u8> {
    let mut text = c.string(IDS_FILE_NAME, sim_world);
    text.extend_from_slice(&c.string(IDS_INCLUDE_MP3_OR_WAV_EXTENSION, sim_world));
    text
}

/// The fields of one media action.
fn media<H: DetailHost + ?Sized>(
    c: &mut Fx<H>,
    action: Option<MediaKind>,
    slot: DetailEvent,
    sim_world: &mut ee_sim::World,
) {
    use MediaKind::*;
    let Some(action) = action else { return };
    match (action, slot) {
        // play sound (`EESETSETMediaPlayGraphic`): the file name (`mTextEditBox`)
        (PlaySound, DetailEvent::Store) => {
            let name = c.edit_text(EffectText::Line);
            c.set_record_text(RecordText::EffectFile, &name, sim_world);
        }
        (PlaySound, DetailEvent::Hide) => {
            c.hide(Caption, 2);
            c.hide_text(EffectText::Line);
        }
        (PlaySound, DetailEvent::Load) => {
            let name = c.record_text(RecordText::EffectFile, sim_world);
            c.set_edit_text(EffectText::Line, &name);
        }
        (PlaySound, DetailEvent::Show) => {
            let text = file_name_text(c, sim_world);
            c.set_rect(Caption, 2, 220.0, 641.0, 250.0, 20.0);
            c.text(2, &text);
            c.show(Caption, 2);
            c.show_text(EffectText::Line, 220.0, 666.0, 250);
        }
        // change text: the text object (`mEffectComboBoxes[1]`), clear or add a line (`mRadioButtons[0..2]`), the line
        (ChangeText, DetailEvent::Store) => {
            if let Some(s) = c.choice(5).selected {
                c.fields.text_object = s as u32;
            }
            let clear = c.radio_checked(0);
            c.fields.is_clear_text = clear;
            if !clear {
                let text = c.edit_text(EffectText::Line);
                c.set_record_text(RecordText::EffectDescription, &text, sim_world);
            }
        }
        (ChangeText, DetailEvent::Hide) => {
            c.hide(Caption, 2);
            c.hide_choice(5);
            c.hide_radio(0);
            c.hide_radio(1);
            c.hide(Caption, 3);
            c.hide_text(EffectText::Line);
        }
        (ChangeText, DetailEvent::Load) => {
            let (object, clear) = (c.fields.text_object, c.fields.is_clear_text);
            c.select_choice(5, object as u32);
            if clear {
                c.check(0);
                c.hide(Caption, 3);
                c.hide_text(EffectText::Line);
            } else {
                c.check(1);
                let text = c.record_text(RecordText::EffectDescription, sim_world);
                c.set_edit_text(EffectText::Line, &text);
            }
        }
        (ChangeText, DetailEvent::Show) => {
            label(c, 2, IDS_TEXT_OBJECT, 220.0, 641.0, 150.0, 20.0, sim_world);
            c.show_choice_ids(5, [220.0, 666.0], 0x96, IDS_TRIGGER_HINTS..=IDS_TRIGGER_HISTORY, sim_world);
            let x = c.choice_rect(5)[2] + 10.0;
            radio(c, 0, IDS_CLEAR, x, 641.0);
            radio(c, 1, IDS_ADD_LINE, x, 661.0);
            c.bind_pair(0, RadioAction::Message);
            let (x, y) = (c.choice_rect(5)[0], c.choice_rect(5)[3] + 5.0);
            label(c, 3, IDS_DESCRIPTION_76A8, x, y, 150.0, 20.0, sim_world);
            let x = c.radio_edge(0, 0);
            c.show_text(EffectText::Line, x, y, 250);
        }
        // send dialogue (`EESETSETMediaSendDialog`)
        (SendDialogue, DetailEvent::Store) => {
            if let Some(s) = c.target(1).selected {
                c.fields.object = s as u32;
            }
            let p = c.player(0);
            c.fields.message_player = p as u32;
            let d = c.amount().value();
            c.fields.duration = d as u32;
            let message = c.edit_text(EffectText::Dialogue);
            c.set_record_text(RecordText::EffectMessage, &message, sim_world);
            let file = c.edit_text(EffectText::Line);
            c.set_record_text(RecordText::EffectFile, &file, sim_world);
            let v = c.slider(0);
            c.fields.int_value1 = v.wrapping_sub(1) as i32;
        }
        (SendDialogue, DetailEvent::Hide) => {
            c.hide(Caption, 2);
            c.display_player(0, false);
            c.hide(Caption, 3);
            c.hide_amount();
            c.hide(Caption, 4);
            c.hide_text(EffectText::Dialogue);
            c.hide_text(EffectText::Line);
            c.hide(Caption, 5);
            c.hide(Caption, 6);
            c.hide_target(1);
            c.hide(Slider, 0);
            c.hide(Caption, 7);
            c.hide(Caption, 8);
        }
        (SendDialogue, DetailEvent::Load) => {
            let (p, d, o, v) = (c.fields.message_player, c.fields.duration, c.fields.object, c.fields.int_value1);
            c.set_player(0, p as u32);
            c.set_amount(d as i32);
            let message = c.record_text(RecordText::EffectMessage, sim_world);
            c.set_edit_text(EffectText::Dialogue, &message);
            c.select_target(1, o as u32);
            let file = c.record_text(RecordText::EffectFile, sim_world);
            c.set_edit_text(EffectText::Line, &file);
            c.set_slider(0, v.wrapping_add(1) as i32, sim_world);
            show_camera_scroll_speed(c, sim_world);
        }
        (SendDialogue, DetailEvent::Show) => {
            label(c, 2, IDS_SE_PLAYER, 220.0, 616.0, 175.0, 20.0, sim_world);
            let y = c.bottom(Caption, 2) + 3.0;
            c.locate_player(0, 220.0, y);
            c.player_flags(0, 0x8a);
            c.display_player(0, true);
            let text = file_name_text(c, sim_world);
            c.set_rect(Caption, 5, 220.0, 690.0, 175.0, 20.0);
            c.text(5, &text);
            c.show(Caption, 5);
            let y = c.bottom(Caption, 5) + 2.0;
            c.show_text(EffectText::Line, 220.0, y, 175);
            let x = c.player_rect(0)[2] + 10.0;
            label(c, 4, IDS_MESSAGE, x, 616.0, 225.0, 20.0, sim_world);
            let y = c.bottom(Caption, 4) + 3.0;
            c.show_text(EffectText::Dialogue, x, y, 225);
            let x = c.right(Caption, 4) + 5.0;
            label(c, 7, IDS_CAMERA_SCROLL_SPEED, x, 616.0, 160.0, 20.0, sim_world);
            let (x, y) = (c.left(Caption, 7), c.bottom(Caption, 7) + 1.0);
            c.set_rect(Slider, 0, x, y, 110.0, 20.0);
            c.show(Slider, 0);
            c.set_role(0, SliderRole::Dialogue);
            c.range(0, 0, 0xb, sim_world);
            c.set_slider(0, 0, sim_world);
            let x2 = c.right(Slider, 0) + 1.0;
            c.set_rect(Caption, 8, x2, y, 49.0, 20.0);
            c.show(Caption, 8);
            c.align(8, TextAlignment::Right);
            let v = c.slider(0);
            c.number(8, v);
            let (x, y) = (c.left(Caption, 7), c.bottom(Caption, 8) + 5.0);
            label(c, 3, IDS_DURATION_IN_SECONDS, x, y, 160.0, 20.0, sim_world);
            let y = c.bottom(Caption, 3) + 1.0;
            c.set_amount(0);
            c.show_amount(x, y);
            label(c, 6, IDS_TRIGGER_SCREEN_TAB_OBJECT, 10.0, 690.0, 200.0, 20.0, sim_world);
            let y = c.bottom(Caption, 6) + 2.0;
            c.show_target(1, [10.0, y], 200, Some((TriggerSubScreen::Objects, NameList::Objects)), sim_world);
        }
        // send chat message (`EESETSETMediaSendMessage`)
        (SendChat, DetailEvent::Store) => {
            let p = c.player(0);
            c.fields.message_player = p as u32;
            let d = c.amount().value();
            c.fields.duration = d as u32;
            let message = c.edit_text(EffectText::Message);
            c.set_record_text(RecordText::EffectMessage, &message, sim_world);
        }
        (SendChat, DetailEvent::Hide) => {
            c.hide(Caption, 2);
            c.display_player(0, false);
            c.hide(Caption, 3);
            c.hide_amount();
            c.hide(Caption, 4);
            c.hide_text(EffectText::Message);
        }
        (SendChat, DetailEvent::Load) => {
            let (p, d) = (c.fields.message_player, c.fields.duration);
            c.set_player(0, p as u32);
            c.set_amount(d as i32);
            let message = c.record_text(RecordText::EffectMessage, sim_world);
            c.set_edit_text(EffectText::Message, &message);
        }
        (SendChat, DetailEvent::Show) => {
            label(c, 2, IDS_SE_PLAYER, 220.0, 616.0, 175.0, 20.0, sim_world);
            let y = c.bottom(Caption, 2) + 3.0;
            c.locate_player(0, 220.0, y);
            c.player_flags(0, 0x8a);
            c.display_player(0, true);
            let y = c.player_rect(0)[3] + 5.0;
            label(c, 3, IDS_DURATION_IN_SECONDS, 220.0, y, 175.0, 20.0, sim_world);
            let y = c.bottom(Caption, 3) + 3.0;
            c.set_amount(0);
            c.show_amount(220.0, y);
            let x = c.player_rect(0)[2] + 10.0;
            label(c, 4, IDS_MESSAGE, x, 616.0, 250.0, 20.0, sim_world);
            let y = c.bottom(Caption, 4) + 3.0;
            c.show_text(EffectText::Message, x, y, 250);
        }
        _ => {}
    }
}

/// `EESETSETMediaSendDialog::ShowCameraScrollSpeed` (the speed slider's event): "Off" at 0, "Snap" at 1, else the
/// speed (the value - 1) into `mLabels[8]`.
pub fn show_camera_scroll_speed<H: DetailHost + ?Sized>(c: &mut Fx<H>, sim_world: &mut ee_sim::World) {
    match c.slider(0) {
        0 => c.text_id(8, IDS_GAME_OFF, sim_world),
        1 => c.text_id(8, IDS_SNAP, sim_world),
        v => c.number(8, v.wrapping_sub(1)),
    }
}

// ---- game

/// The game family (`EESETSETGame`): the calamity and graphic effect types' lists, rebuilt by their Show.
#[derive(Debug, Default)]
pub struct GameTypes {
    pub action: Shown<GameAction>,
    pub calamities: ChoiceIds,
    pub graphic_effects: ChoiceIds,
}

impl GameTypes {
    pub fn call<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        let cur = || self.action.get();
        match slot {
            DetailEvent::ChangeAction => {
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
                if let Some(action) = c.choice(0).selected.and_then(GameAction::from_code) {
                    self.action.set(Some(action));
                }
                self.sub(c, cur(), DetailEvent::Show, sim_world);
                self.sub(c, cur(), DetailEvent::Load, sim_world);
                rename_by_action(c, cur().map(|action| action.code() + IDS_TRIGGER_GAME_EFFECT_FIRST), sim_world);
            }
            DetailEvent::Store => {
                if let Some(action) = c.choice(0).selected.and_then(GameAction::from_code) {
                    c.fields.game_action = action.code();
                    self.action.set(Some(action));
                }
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
                self.sub(c, cur(), DetailEvent::Store, sim_world);
            }
            DetailEvent::Hide => {
                c.hide(Caption, 0);
                c.hide(Caption, 1);
                c.hide_choice(0);
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
            }
            DetailEvent::Load => {
                let action = c.fields.game_action;
                self.action.set(GameAction::from_code(action));
                c.select_choice(0, action);
                self.sub(c, cur(), DetailEvent::Show, sim_world);
                self.sub(c, cur(), DetailEvent::Load, sim_world);
            }
            DetailEvent::Show => {
                show_actions(c, IDS_GAME_EFFECT, 206.0, IDS_TRIGGER_GAME_EFFECT_FIRST, IDS_AMBIENT_WEATHER, sim_world)
            }
            DetailEvent::UpdateName => {
                rename_by_action(c, cur().map(|action| action.code() + IDS_TRIGGER_GAME_EFFECT_FIRST), sim_world)
            }
        }
    }

    fn sub<H: DetailHost + ?Sized>(
        &self,
        c: &mut Fx<H>,
        action: Option<GameAction>,
        slot: DetailEvent,
        sim_world: &mut ee_sim::World,
    ) {
        match action {
            Some(GameAction::DaylightHour) => hour_slider(c, false, slot, sim_world),
            Some(GameAction::DayNightCycle) => cycle_time(c, slot, sim_world),
            Some(GameAction::Calamity) => place(c, &self.calamities, false, slot, sim_world),
            Some(GameAction::GraphicEffect) => place(c, &self.graphic_effects, true, slot, sim_world),
            Some(GameAction::StartCinematic) => hour_slider(c, true, slot, sim_world),
            Some(GameAction::AmbientWeather) => ambient_weather(c, slot),
            Some(GameAction::EndCinematic) | None => {}
        }
    }
}

/// `EESETSETGameDayNight` (the hour 0..23) and `EESETSETGameStartCinematic` (`speed`: the game speed 0..29 shown
/// as 0.1..3.0): `mSliders[0]` and its value label `mLabels[3]`; both store into `daylight_hour`.
fn hour_slider<H: DetailHost + ?Sized>(c: &mut Fx<H>, speed: bool, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let v = c.slider(0);
            c.fields.daylight_hour = v as u32;
        }
        DetailEvent::Hide => {
            c.align(2, TextAlignment::Left);
            c.hide(Caption, 2);
            c.hide(Slider, 0);
            c.set_role(0, SliderRole::None);
            c.align(3, TextAlignment::Left);
            c.hide(Caption, 3);
        }
        DetailEvent::Load => {
            let hour = c.fields.daylight_hour;
            if speed {
                let text = crate::editor::editor_tabsx::c_float_text(b"%#2.1f", ((hour as f32 + 1.0) * 0.1) as f64);
                c.text(3, &text);
            }
            c.set_slider(0, hour as i32, sim_world);
        }
        DetailEvent::Show => {
            c.set_rect(Caption, 2, 220.0, 641.0, 100.0, 20.0);
            c.text_id(2, if speed { IDS_MSG_GAME_SPEED } else { IDS_24_HOUR_TIME }, sim_world);
            c.align(2, TextAlignment::Center);
            c.show(Caption, 2);
            let y = c.bottom(Caption, 2) + 5.0;
            c.range(0, 0, if speed { 0x1d } else { 0x17 }, sim_world);
            c.locate(Slider, 0, 220.0, y);
            c.show(Slider, 0);
            c.set_role(0, if speed { SliderRole::Speed } else { SliderRole::Hour });
            let (x, y) = (c.left(Slider, 0) + 40.0, c.bottom(Slider, 0) + 5.0);
            c.set_rect(Caption, 3, x, y, if speed { 40.0 } else { 20.0 }, 20.0);
            let v = c.slider(0);
            c.number(3, v);
            c.align(3, TextAlignment::Center);
            c.show(Caption, 3);
        }
        _ => {}
    }
}

/// `EESETSETGameCycleTime`: the day/night cycle time (`mEditBoxes[0]`).
fn cycle_time<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let v = c.amount().value();
            c.fields.cycle_time = v as u32;
        }
        DetailEvent::Hide => {
            c.align(2, TextAlignment::Left);
            c.hide(Caption, 2);
            c.hide_amount();
            c.hide(Caption, 3);
        }
        DetailEvent::Load => {
            let v = c.fields.cycle_time;
            c.set_amount(v as i32);
        }
        DetailEvent::Show => {
            c.set_rect(Caption, 2, 220.0, 641.0, 200.0, 20.0);
            c.text_id(2, IDS_TRIGGER_EDITOR_DAY_NIGHT_CYCLE_TIME, sim_world);
            c.align(2, TextAlignment::Center);
            c.show(Caption, 2);
            let (x, y) = (c.left(Caption, 2) + 50.0, c.bottom(Caption, 2) + 3.0);
            c.set_amount(0);
            c.show_amount(x, y);
            let x = c.amount().rect()[2] + 1.0;
            label(c, 3, IDS_SECONDS, x, y, 90.0, 20.0, sim_world);
        }
        _ => {}
    }
}

/// `EESETSETGameCalamity` and `EESETSETGameGraphicEffect` (`graphic`): the calamity or graphic effect
/// (`mComboBoxes[1]`, its ids in `list`), its place by area or object (`mRadioButtons[0..2]`, `mComboBoxes[2]`).
fn place<H: DetailHost + ?Sized>(
    c: &mut Fx<H>,
    list: &ChoiceIds,
    graphic: bool,
    slot: DetailEvent,
    sim_world: &mut ee_sim::World,
) {
    match slot {
        DetailEvent::Store => {
            if let Some(s) = c.choice(1).selected {
                if let Some(id) = list.get(s as usize) {
                    c.fields.placed_effect = id as u32;
                }
            }
            let area = c.radio_checked(0);
            c.fields.uses_place_area = area;
            if let Some(s) = c.choice(2).selected {
                if area {
                    c.fields.place_area = s as u32;
                } else {
                    c.fields.place_object = s as u32;
                }
            }
        }
        DetailEvent::Hide => {
            c.hide(Caption, 2);
            c.hide_choice(1);
            c.hide_radio(0);
            c.hide_radio(1);
            c.hide(Caption, 3);
            c.hide_choice(2);
        }
        DetailEvent::Load => {
            let e = c.fields;
            let pick = |c: &mut Fx<H>| {
                let found = list.position(e.placed_effect as i32);
                match found {
                    Some(p) => c.select_choice(1, p as u32),
                    None => {
                        if !c.choice(1).lines.is_empty() {
                            c.select_choice(1, 0);
                        }
                    }
                }
            };
            let area = e.uses_place_area;
            let at = if area { e.place_area } else { e.place_object };
            if graphic {
                pick(c);
                c.bind_pair(0, RadioAction::Place);
                c.fill_place(3, 2, area, sim_world);
                let radio = if area { 0 } else { 1 };
                c.check(radio);
                c.select_choice(2, at as u32);
            } else {
                pick(c);
                if area {
                    c.check(0);
                    c.fill_place(3, 2, true, sim_world);
                } else {
                    c.fill_place(3, 2, false, sim_world);
                    c.check(1);
                }
                c.select_choice(2, at as u32);
                c.bind_pair(0, RadioAction::Place);
            }
        }
        DetailEvent::Show => {
            label(
                c,
                2,
                if graphic { IDS_GAME_GRAPHIC_EFFECT } else { IDS_TRIGGER_EDITOR_CALAMITY },
                220.0,
                641.0,
                200.0,
                20.0,
                sim_world,
            );
            let mut lines = Vec::new();
            list.clear();
            let entries = if graphic { c.graphic_effects() } else { c.h.calamities(sim_world) };
            for (id, name) in entries {
                list.push(id as i32);
                lines.push(c.string(name, sim_world));
            }
            c.show_choice(1, [220.0, 666.0], 200, lines);
            let x = c.right(Caption, 2) + 10.0;
            radio(c, 0, IDS_USE_AREA, x, 616.0);
            let y = c.radio_edge(0, 3) + 1.0;
            radio(c, 1, IDS_TRIGGER_EDITOR_USE_OBJECT_76AF, x, y);
            c.set_rect(Caption, 3, x, 666.0, 200.0, 20.0);
            c.text(3, b"");
            c.show(Caption, 3);
            let y = c.bottom(Caption, 3) + 3.0;
            c.show_choice(2, [x, y], 200, Vec::new());
        }
        _ => {}
    }
}

/// `EESETSETGameAmbientWeather`: on or off (`mCheckBoxes[0]`).
fn ambient_weather<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent) {
    match slot {
        DetailEvent::Store => {
            let on = c.effect_check(0);
            c.fields.is_on = on;
        }
        DetailEvent::Hide => c.hide_check(0),
        DetailEvent::Load => {
            let on = c.fields.is_on;
            c.set_checked(0, on);
        }
        DetailEvent::Show => {
            c.show_check(0, Some(IDS_ACTIVE_AMBIENT_WEATHER), 220.0, 666.0, 200);
        }
        _ => {}
    }
}

// ---- AI

/// The AI family (`EESETSETAI`): the military group's two object lists, the AI attributes listed, the favourite
/// air, land and sea unit types.
#[derive(Debug, Default)]
pub struct AiTypes {
    pub action: Shown<ComputerAction>,
    pub attributes: ChoiceIds,
    pub air: ChoiceIds,
    pub land: ChoiceIds,
    pub sea: ChoiceIds,
}

impl AiTypes {
    pub fn call<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        let cur = || self.action.get();
        match slot {
            DetailEvent::ChangeAction => {
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
                if let Some(action) = c.choice(0).selected.and_then(ComputerAction::from_code) {
                    self.action.set(Some(action));
                }
                self.sub(c, cur(), DetailEvent::Show, sim_world);
                self.sub(c, cur(), DetailEvent::Load, sim_world);
                rename_by_action(c, cur().map(|action| action.code() + IDS_TRIGGER_AI_EFFECT_FIRST), sim_world);
            }
            DetailEvent::Store => {
                if let Some(action) = c.choice(0).selected.and_then(ComputerAction::from_code) {
                    c.fields.ai_action = action.code();
                    self.action.set(Some(action));
                }
                let p = c.player(0);
                c.fields.player = p as u32;
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
                self.sub(c, cur(), DetailEvent::Store, sim_world);
            }
            DetailEvent::Hide => {
                c.hide(Caption, 0);
                c.hide(Caption, 1);
                c.hide_choice(0);
                c.display_player(0, false);
                c.hide(Caption, 2);
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
            }
            DetailEvent::Load => {
                let (action, p) = (c.fields.ai_action, c.fields.player);
                self.action.set(ComputerAction::from_code(action));
                c.select_choice(0, action);
                c.set_player(0, p as u32);
                self.sub(c, cur(), DetailEvent::Show, sim_world);
                self.sub(c, cur(), DetailEvent::Load, sim_world);
            }
            DetailEvent::Show => {
                show_actions(c, IDS_AI_EFFECT, 206.0, IDS_TRIGGER_AI_EFFECT_FIRST, IDS_SET_FAVORITE_UNITS, sim_world);
                label(c, 2, IDS_SE_PLAYER, 220.0, 641.0, 175.0, 20.0, sim_world);
                c.locate_player(0, 220.0, 666.0);
                c.player_flags(0, 0x94);
                c.display_player(0, true);
            }
            DetailEvent::UpdateName => {
                rename_by_action(c, cur().map(|action| action.code() + IDS_TRIGGER_AI_EFFECT_FIRST), sim_world)
            }
        }
    }

    fn sub<H: DetailHost + ?Sized>(
        &self,
        c: &mut Fx<H>,
        action: Option<ComputerAction>,
        slot: DetailEvent,
        sim_world: &mut ee_sim::World,
    ) {
        use ComputerAction::*;
        match action {
            Some(MilitaryTarget) => military_target(c, slot, sim_world),
            Some(MilitaryGroup) => self.military_group(c, slot, sim_world),
            Some(BuildObject | MaintainObject) => build_object(c, slot, sim_world),
            Some(Toggle) => toggle_ai(c, slot, sim_world),
            Some(Variable) => self.ai_attribute(c, slot, sim_world),
            Some(FavoriteUnits) => self.favorite_units(c, slot, sim_world),
            None => {}
        }
    }

    /// `EESETSETCreateAIMilitaryGroup`: attack and favourites (`mCheckBoxes[0..2]`), the target by area or object
    /// (`mRadioButtons[0..2]`, `mScenarioComboBoxes[1]`), the objects to add and added (`mListBoxes[0..2]`).
    fn military_group<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        match slot {
            DetailEvent::Store => {
                let s = c.target(1).selected;
                let area = c.radio_checked(0);
                c.fields.uses_target_area = area;
                // the original stores an unset selection when there is none: kept then
                if let Some(s) = s {
                    if area {
                        c.fields.target_area = s as u32;
                    } else {
                        c.fields.target_object = s as u32;
                    }
                }
                let attack = c.effect_check(0);
                c.fields.is_attack = attack;
                let favorites = c.effect_check(1);
                c.fields.uses_favorites = favorites;
                let added = c.model.edit().trigger_draft.military.added.clone();
                c.set_objects(&added, sim_world);
            }
            DetailEvent::Hide => {
                c.hide_radio(0);
                c.hide_radio(1);
                c.hide_target(1);
                c.hide(Caption, 3);
                c.hide_check(1);
                c.hide_check(0);
                c.hide(Caption, 4);
                c.hide(Caption, 5);
                c.align(5, TextAlignment::Left);
                c.model.edit().trigger_draft.military.visible = false;
            }
            DetailEvent::Load => {
                let e = c.fields;
                let area = e.uses_target_area;
                c.check(if area { 0 } else { 1 });
                c.fill_scenario(3, 1, area, sim_world);
                c.select_target(1, if area { e.target_area as u32 } else { e.target_object as u32 });
                c.set_checked(0, e.is_attack);
                c.set_checked(1, e.uses_favorites);
                let added = c.objects(sim_world);
                let names = c.names(NameList::Objects, sim_world);
                c.model.edit().trigger_draft.military.load(names, added);
                c.bind_pair(0, RadioAction::Scenario);
            }
            DetailEvent::Show => {
                c.show_check(0, Some(IDS_SE_ATTACK), 4.0, 692.0, 85);
                c.show_check(1, Some(IDS_FAVORITES), 4.0, 712.0, 85);
                let x = 93.0;
                radio(c, 0, IDS_USE_AREA, x, 692.0);
                let y = c.radio_edge(0, 3) + 1.0;
                radio(c, 1, IDS_TRIGGER_EDITOR_USE_OBJECT_76AF, x, y);
                let x = c.radio_edge(0, 2) + 5.0;
                c.set_rect(Caption, 3, x, 692.0, 175.0, 20.0);
                c.text(3, b"----");
                c.show(Caption, 3);
                let y = c.bottom(Caption, 3) + 3.0;
                c.show_target(1, [x, y], 175, None, sim_world);
                label(c, 4, IDS_OBJECTS_TO_ADD, 405.0, 616.0, 195.0, 20.0, sim_world);
                let x = c.right(Caption, 4) + 1.0;
                c.set_rect(Caption, 5, x, 616.0, 195.0, 20.0);
                c.text_id(5, IDS_OBJECTS_ADDED, sim_world);
                c.align(5, TextAlignment::Right);
                c.show(Caption, 5);
                c.model.edit().trigger_draft.military.visible = true;
            }
            _ => {}
        }
    }

    /// `EESETSETSetAIAttribute`: the AI variable (`mComboBoxes[1]`, the settable behaviours `attributes`), its two
    /// integer values and its float (`mSliders[0..3]` with their range and value labels).
    fn ai_attribute<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        match slot {
            DetailEvent::Store => {
                // the original indexes its list with an unset selection when there is none: nothing stored then
                let Some(b) = c.choice(1).selected.and_then(|s| self.attributes.get(s as usize)) else {
                    return;
                };
                let scale = c.h.behavior(b as usize).float_slider_scale;
                c.fields.ai_attribute = b as u32;
                let v = c.text_int(6);
                c.fields.int_value1 = v as i32;
                let v = c.text_int(9);
                c.fields.int_value2 = v as i32;
                let v = c.slider(2);
                c.fields.float_value = v as f32 / scale as f32;
            }
            DetailEvent::Hide => {
                for k in [4, 7, 10, 3] {
                    c.hide(Caption, k);
                }
                c.hide_choice(1);
                for k in 0..3 {
                    c.hide(Slider, k);
                }
                for k in [6, 9, 12] {
                    c.hide(Caption, k);
                }
                for k in [6, 9, 12] {
                    c.align(k, TextAlignment::Left);
                }
                for k in [5, 8, 11] {
                    c.hide(Caption, k);
                }
                for k in [5, 8, 11] {
                    c.align(k, TextAlignment::Left);
                }
                for k in 0..3 {
                    c.hide(Slider, k);
                }
                for k in 0..3 {
                    c.set_role(k, SliderRole::None);
                }
                c.model.edit().trigger_draft.effect_help = EffectHelp::default();
            }
            DetailEvent::Load => {
                let e = c.fields;
                let found = self.attributes.position(e.ai_attribute as i32);
                let at = found.unwrap_or(0);
                c.select_choice(1, at as u32);
                // the original reads past an empty list: nothing more then
                let Some(b) = self.attributes.get(at) else { return };
                self.show_ranges(c, at as u32, sim_world);
                c.set_slider(0, e.int_value1 as i32, sim_world);
                c.number(6, e.int_value1 as i32);
                c.set_slider(1, e.int_value2 as i32, sim_world);
                c.number(9, e.int_value2 as i32);
                let mut scale = c.h.behavior(b as usize).float_slider_scale;
                if scale == 0 {
                    scale = 1;
                }
                let v = (e.float_value * scale as f32 + 0.0001f32) as i32;
                c.set_slider(2, v, sim_world);
                let text = ee_render::cformat::format_g(e.float_value as f64).into_bytes();
                c.text(12, &text);
            }
            DetailEvent::Show => {
                label(c, 3, IDS_TRIGGER_EDITOR_ATTRIBUTE_7695, 405.0, 641.0, 200.0, 20.0, sim_world);
                let mut lines = Vec::new();
                self.attributes.clear();
                let n = c.h.behavior_count() as u32;
                for i in 0..n {
                    if !c.h.behavior(i as usize).is_settable {
                        continue;
                    }
                    lines.push(c.string(i + IDS_CP_BEHAVIOR_FIRST, sim_world));
                    self.attributes.push(i as i32);
                }
                c.show_choice(1, [405.0, 666.0], 200, lines);
                // the three sliders' rows: the name (the second is never shown), range label, slider, value label
                for (row, name) in
                    [IDS_SET_INT_VALUE_1, IDS_SET_INT_VALUE_2, IDS_SET_FLOAT_VALUE].into_iter().enumerate()
                {
                    let k = row as u32;
                    let x = EffectHelp::LEFT[row] as f32;
                    let (title, range, value) = (4 + 3 * k, 5 + 3 * k, 6 + 3 * k);
                    c.set_rect(Caption, title, x, EffectHelp::TOP as f32, 125.0, 20.0);
                    c.text_id(title, name, sim_world);
                    if k != 1 {
                        c.show(Caption, title);
                    }
                    let x2 = c.right(Caption, title) + 1.0;
                    c.set_rect(Caption, range, x2, EffectHelp::TOP as f32, 49.0, 20.0);
                    c.show(Caption, range);
                    c.align(range, TextAlignment::Right);
                    let y = c.bottom(Caption, title) + 1.0;
                    c.set_rect(Slider, k, x, y, 125.0, 20.0);
                    c.show(Slider, k);
                    c.set_role(k, SliderRole::Attribute { label: value, scale: 1 });
                    let x2 = c.right(Slider, k) + 1.0;
                    c.set_rect(Caption, value, x2, y, 49.0, 20.0);
                    c.show(Caption, value);
                    c.align(value, TextAlignment::Right);
                }
            }
            _ => {}
        }
    }

    /// `EESETSETSetAIAttribute::ShowAttributeRanges` (also the attribute combo box's event): each slider of the
    /// behaviour at `line` given its range, its first value and the behaviour's help, or hidden when its range is
    /// empty.
    pub fn show_ranges<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, line: u32, sim_world: &mut ee_sim::World) {
        // the original reads past its list for a line out of range (the event's none): nothing then
        let Some(b) = self.attributes.get(line as usize) else { return };
        let b = b as u32;
        let help = b.wrapping_add(IDS_CP_BEHAVIOR_HELP_FIRST);
        let row = c.h.behavior(b as usize);
        let ranges = [
            (row.int_value1_min, row.int_value1_max),
            (row.int_value2_min, row.int_value2_max),
            (row.float_slider_min, row.float_slider_max),
        ];
        for (k, (lo, hi)) in ranges.into_iter().enumerate() {
            let k = k as u32;
            let (title, range, value) = (4 + 3 * k, 5 + 3 * k, 6 + 3 * k);
            let controls = [(Caption, title), (Caption, value), (Slider, k), (Caption, range)];
            c.model.edit().trigger_draft.effect_help.show(k as usize, help, lo != hi);
            if lo == hi {
                for (a, i) in controls {
                    c.hide(a, i);
                }
                continue;
            }
            c.text(range, format!("{lo}:{hi}").as_bytes());
            if k < 2 {
                c.range(k, lo, hi, sim_world);
                c.set_slider(k, lo, sim_world);
                let v = c.slider(k);
                c.number(value, v);
            } else {
                let mut scale = row.float_slider_scale;
                if scale == 0 {
                    scale = 1;
                }
                c.range(k, lo, hi, sim_world);
                c.set_slider(k, lo, sim_world);
                c.set_role(k, SliderRole::Attribute { label: value, scale });
                let scale = scale as f32;
                let v = c.slider(k);
                let text = ee_render::cformat::format_g((v as f32 / scale) as f64).into_bytes();
                c.text(value, &text);
            }
            for (a, i) in controls {
                c.show(a, i);
            }
        }
    }

    /// `EESETSETSetFavoriteUnit`: the favourite air, land and sea unit types (`mComboBoxes[1..4]`).
    fn favorite_units<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        let lists = [(1u32, &self.air), (2, &self.land), (3, &self.sea)];
        match slot {
            DetailEvent::Store => {
                for (k, list) in lists {
                    let Some(s) = c.choice(k).selected else { continue };
                    let Some(t) = list.get(s as usize) else { continue };
                    match k {
                        1 => c.fields.object = t as u32,
                        2 => c.fields.int_value1 = t as i32,
                        _ => c.fields.int_value2 = t as i32,
                    }
                }
            }
            DetailEvent::Hide => {
                for k in [3, 4, 5] {
                    c.hide(Caption, k);
                }
                for k in [1, 2, 3] {
                    c.hide_choice(k);
                }
            }
            DetailEvent::Load => {
                let e = c.fields;
                for (k, list) in lists {
                    let want = match k {
                        1 => e.object as i32,
                        2 => e.int_value1 as i32,
                        _ => e.int_value2 as i32,
                    };
                    let found = list.position(want);
                    c.select_choice(k, found.map_or(0, |p| p as u32));
                }
            }
            DetailEvent::Show => {
                for (_, list) in lists {
                    list.clear();
                }
                for entry in c.h.scenario_unit_types(sim_world) {
                    let list = match FavoriteDomain::of(entry.domains) {
                        FavoriteDomain::Air => &self.air,
                        FavoriteDomain::Sea => &self.sea,
                        FavoriteDomain::Land => &self.land,
                    };
                    list.push(entry.unit_type.raw().into());
                }
                let y = c.player_rect(0)[3] + 5.0;
                label(c, 3, IDS_FAVORITE_AIR, 10.0, y, 200.0, 20.0, sim_world);
                let x = c.right(Caption, 3) + 10.0;
                label(c, 4, IDS_FAVORITE_LAND, x, y, 200.0, 20.0, sim_world);
                let x = c.right(Caption, 4) + 10.0;
                label(c, 5, IDS_FAVORITE_SEA, x, y, 200.0, 20.0, sim_world);
                for (k, list) in lists {
                    let (x, y) = (c.left(Caption, k + 2), c.bottom(Caption, k + 2) + 3.0);
                    let mut lines = Vec::new();
                    for t in list.snapshot() {
                        let name = c.h.unit_name(t, sim_world);
                        lines.push(c.string(name, sim_world));
                    }
                    c.show_choice(k, [x, y], 200, lines);
                }
            }
            _ => {}
        }
    }
}

/// `EESETSETModifyAIMilitaryTarget`: add or remove (`mRadioButtons[0..2]`), the target by area or object
/// (`[2..4]`, `mScenarioComboBoxes[1]`), attack or defend (`[4..6]`).
fn military_target<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let s = c.target(1).selected;
            let area = c.radio_checked(2);
            c.fields.uses_target_area = area;
            // the original stores an unset selection when there is none: kept then
            if let Some(s) = s {
                if area {
                    c.fields.target_area = s as u32;
                } else {
                    c.fields.target_object = s as u32;
                }
            }
            let add = c.radio_checked(0);
            c.fields.is_add_target = add;
            let attack = c.radio_checked(4);
            c.fields.is_attack = attack;
        }
        DetailEvent::Hide => {
            for k in [0, 1, 3, 2, 4, 5] {
                c.hide_radio(k);
            }
            c.hide_target(1);
            c.hide(Caption, 3);
        }
        DetailEvent::Load => {
            let e = c.fields;
            let area = e.uses_target_area;
            c.check(if area { 2 } else { 3 });
            c.fill_scenario(3, 1, area, sim_world);
            c.select_target(1, if area { e.target_area as u32 } else { e.target_object as u32 });
            c.check(if e.is_add_target { 0 } else { 1 });
            c.check(if e.is_attack { 4 } else { 5 });
            c.bind_pair(2, RadioAction::Scenario);
        }
        DetailEvent::Show => {
            radio(c, 0, IDS_TRIGGER_EDITOR_ADD, 405.0, 641.0);
            let y = c.radio_edge(0, 3) + 1.0;
            radio(c, 1, IDS_SE_REMOVE, 405.0, y);
            let x = c.radio_edge(1, 2) + 5.0;
            radio(c, 4, IDS_SE_ATTACK, x, 641.0);
            let y = c.radio_edge(4, 3) + 1.0;
            radio(c, 5, IDS_SE_DEFEND, x, y);
            let y = c.player_rect(0)[3] + 5.0;
            radio(c, 2, IDS_USE_AREA, 270.0, y);
            let y = c.radio_edge(2, 3) + 1.0;
            radio(c, 3, IDS_TRIGGER_EDITOR_USE_OBJECT_76AF, 270.0, y);
            let y = c.player_rect(0)[3] + 5.0;
            c.set_rect(Caption, 3, 405.0, y, 175.0, 20.0);
            c.text(3, b"----");
            c.show(Caption, 3);
            let y = c.bottom(Caption, 3) + 3.0;
            c.show_target(1, [405.0, y], 0xaf, None, sim_world);
        }
        _ => {}
    }
}

/// `EESETSETBuildObject` and `EESETSETMaintainObject` (one body): the object (`mScenarioComboBoxes[1]`).
fn build_object<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            if let Some(s) = c.target(1).selected {
                c.fields.target_object = s as u32;
            }
        }
        DetailEvent::Hide => {
            c.hide(Caption, 3);
            c.hide_target(1);
        }
        DetailEvent::Load => {
            let o = c.fields.target_object;
            c.select_target(1, o as u32);
        }
        DetailEvent::Show => {
            label(c, 3, IDS_TRIGGER_SCREEN_TAB_OBJECT, 405.0, 641.0, 200.0, 20.0, sim_world);
            let y = c.bottom(Caption, 3) + 3.0;
            c.show_target(1, [405.0, y], 200, Some((TriggerSubScreen::Objects, NameList::Objects)), sim_world);
        }
        _ => {}
    }
}

/// `EESETSETToggleAI`: on or off (`mRadioButtons[0..2]`) and the AI behaviour (`mComboBoxes[1]`).
fn toggle_ai<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let on = c.radio_checked(0);
            c.fields.is_on = on;
            if let Some(s) = c.choice(1).selected {
                c.fields.ai_toggle = s as u32;
            }
        }
        DetailEvent::Hide => {
            c.hide(Caption, 3);
            c.hide_choice(1);
            c.hide_radio(0);
            c.hide_radio(1);
        }
        DetailEvent::Load => {
            let (on, toggle) = (c.fields.is_on, c.fields.ai_toggle);
            c.check(if on { 0 } else { 1 });
            c.select_choice(1, toggle as u32);
        }
        DetailEvent::Show => {
            label(c, 3, IDS_AI_TOGGLE, 405.0, 641.0, 200.0, 20.0, sim_world);
            let y = c.bottom(Caption, 3) + 3.0;
            c.show_choice_ids(1, [405.0, y], 200, IDS_TRIGGER_ACTIVE..=IDS_TRIGGER_GATHER, sim_world);
            radio(c, 0, IDS_GAME_ON, 405.0, 692.0);
            let y = c.radio_edge(0, 3) + 1.0;
            radio(c, 1, IDS_GAME_OFF, 405.0, y);
        }
        _ => {}
    }
}
