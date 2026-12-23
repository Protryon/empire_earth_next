//! The player effect types (`EESETSETPlayer` and its twelve actions: `EESETSETPlayerVictory` (victory, defeat),
//! `EESETSETPlayerView` (the script camera), `EESETSETPlayerDiplomacy`, `EESETSETPlayerResource`,
//! `EESETSETPlayerTechnology`, `EESETSETPlayerCivPoint`, the camera fades and visibility, `EESETSETMiniMapFlare`) over
//! the effect screen's controls (`editor_effects.rs`).

// the entry's `c_ulong`/`c_long` fields are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::editor::editor_effects::*;
use ee_sim::scenario::kinds::PlayerAction;

/// The player family: its action and the technology type's list (`mTechnologies`, built on its first Show).
#[derive(Debug, Default)]
pub struct PlayerTypes {
    pub action: Shown<PlayerAction>,
    pub technologies: ChoiceIds,
}

impl PlayerTypes {
    pub fn call<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        let cur = || self.action.get();
        match slot {
            DetailEvent::ChangeAction => {
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
                if let Some(action) = c.choice(0).selected.and_then(PlayerAction::from_code) {
                    self.action.set(Some(action));
                }
                self.sub(c, cur(), DetailEvent::Show, sim_world);
                self.sub(c, cur(), DetailEvent::Load, sim_world);
                self.update_name(c, sim_world);
            }
            DetailEvent::Store => {
                if let Some(action) = c.choice(0).selected.and_then(PlayerAction::from_code) {
                    c.fields.mPlayerAction = action.code();
                    self.action.set(Some(action));
                }
                let p = c.player(0);
                c.fields.mPlayer = p as u32;
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
                self.sub(c, cur(), DetailEvent::Store, sim_world);
            }
            DetailEvent::Hide => {
                c.hide(Caption, 0);
                c.hide(Caption, 1);
                c.hide(Caption, 2);
                c.display_player(0, false);
                c.hide_choice(0);
                self.sub(c, cur(), DetailEvent::Hide, sim_world);
            }
            DetailEvent::Load => {
                let action = c.fields.mPlayerAction;
                self.action.set(PlayerAction::from_code(action));
                c.select_choice(0, action);
                self.sub(c, cur(), DetailEvent::Show, sim_world);
                let p = c.fields.mPlayer;
                c.set_player(0, p as u32);
                self.sub(c, cur(), DetailEvent::Load, sim_world);
            }
            DetailEvent::Show => {
                show_actions(
                    c,
                    IDS_PLAYER_EFFECT,
                    210.0,
                    IDS_TRIGGER_PLAYER_EFFECT_FIRST,
                    IDS_MINI_MAP_FLARE,
                    sim_world,
                );
                label(c, 2, IDS_SE_PLAYER, 220.0, 641.0, 175.0, 20.0, sim_world);
                c.locate_player(0, 220.0, 666.0);
                c.player_flags(0, 0x80);
                c.display_player(0, true);
            }
            DetailEvent::UpdateName => self.update_name(c, sim_world),
        }
    }

    /// `UpdateName`: `<first word of the action> <player> <detail>` (the other player and stance, the attribute,
    /// the technology added or removed, the amount).
    fn update_name<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, sim_world: &mut ee_sim::World) {
        if !default_named(c, sim_world) {
            return;
        }
        let p = c.player(0);
        let player = player_name(c, p, sim_world);
        let Some(action) = self.action.get() else { return };
        let title = c.string(action.code() + IDS_TRIGGER_PLAYER_EFFECT_FIRST, sim_world);
        let mut detail = Vec::new();
        match action {
            PlayerAction::Diplomacy => {
                let other = c.player(1);
                detail = player_name(c, other, sim_world);
                detail.push(b' ');
                detail.extend_from_slice(c.choice(5).text());
            }
            PlayerAction::SetAttribute => detail = c.choice(5).text().to_vec(),
            PlayerAction::ModifyTechTree => {
                detail.extend_from_slice(if c.radio_checked(2) { b" + " } else { b" - " });
                detail.extend_from_slice(c.choice(5).text());
            }
            PlayerAction::AwardCivPoints => detail = c.amount().text.as_bytes().to_vec(),
            _ => {}
        }
        let mut name = b"<".to_vec();
        name.extend_from_slice(first_word(&title));
        name.push(b' ');
        name.extend_from_slice(&player);
        name.push(b' ');
        name.extend_from_slice(&detail);
        name.push(b'>');
        rename(c, &name, sim_world);
    }

    fn sub<H: DetailHost + ?Sized>(
        &self,
        c: &mut Fx<H>,
        action: Option<PlayerAction>,
        slot: DetailEvent,
        sim_world: &mut ee_sim::World,
    ) {
        use PlayerAction::*;
        match action {
            Some(ScriptCamera) => camera(c, slot, sim_world),
            Some(Diplomacy) => diplomacy(c, slot, sim_world),
            Some(SetAttribute) => attribute(c, slot, sim_world),
            Some(ModifyTechTree) => self.technology(c, slot, sim_world),
            Some(AwardCivPoints) => civ_points(c, slot, sim_world),
            Some(MiniMapFlare) => flare(c, slot, sim_world),
            Some(Victory | Defeat | FadeIn | FadeOut | VisibilityOn | VisibilityOff) => match slot {
                DetailEvent::Load => {
                    let p = c.fields.mPlayer;
                    c.set_player(0, p as u32);
                }
                DetailEvent::Show => c.player_flags(0, 0xde),
                _ => {}
            },
            None => {}
        }
    }

    /// `EESETSETPlayerTechnology`: add (`mRadioButtons[2]`) or remove (`[3]`) the technology (`mEffectComboBoxes[1]`).
    fn technology<H: DetailHost + ?Sized>(&self, c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
        match slot {
            DetailEvent::Store => {
                // the original indexes its list with an unset selection when there is none: nothing stored then
                if let Some(s) = c.choice(5).selected {
                    if let Some(t) = self.technologies.get(s as usize) {
                        c.fields.mTechnology = t as i32;
                    }
                }
                let add = c.radio_checked(2);
                c.fields.mIsAddTechnology = add;
            }
            DetailEvent::Hide => {
                c.hide_radio(2);
                c.hide_radio(3);
                c.hide(Caption, 3);
                c.hide_choice(5);
            }
            DetailEvent::Load => {
                let p = c.fields.mPlayer;
                c.set_player(0, p as u32);
                let t = c.fields.mTechnology;
                let found = self.technologies.position(t as i32);
                c.select_choice(5, found.map_or(0, |p| p as u32));
                let add = c.fields.mIsAddTechnology;
                c.check(if add { 2 } else { 3 });
            }
            DetailEvent::Show => {
                let lines = c.technology_lines(&self.technologies, sim_world);
                radio(c, 2, IDS_TRIGGER_EDITOR_ADD, 405.0, 616.0);
                let y = c.radio_edge(2, 3) + 1.0;
                radio(c, 3, IDS_SE_REMOVE, 405.0, y);
                label(c, 3, IDS_TECHNOLOGY, 405.0, 666.0, 254.0, 20.0, sim_world);
                let y = c.bottom(Caption, 3) + 3.0;
                c.show_choice(5, [405.0, y], 254, lines);
                c.player_flags(0, 0x98);
            }
            _ => {}
        }
    }
}

/// `EESETSETPlayerCivPoint`: the amount (`mEditBoxes[0]`).
fn civ_points<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let n = c.amount().value();
            c.fields.mCivPoints = n as u32;
        }
        DetailEvent::Hide => {
            c.hide(Caption, 3);
            c.hide_amount();
        }
        DetailEvent::Load => {
            let (p, n) = (c.fields.mPlayer, c.fields.mCivPoints);
            c.set_player(0, p as u32);
            c.set_amount(n as i32);
        }
        DetailEvent::Show => {
            label(c, 3, IDS_AMOUNT, 405.0, 641.0, 75.0, 20.0, sim_world);
            let y = (f64::from(c.bottom(Caption, 3)) + 5.0) as f32;
            c.set_amount(1);
            c.show_amount(405.0, y);
            c.player_flags(0, 0x88);
        }
        _ => {}
    }
}

/// `EESETSETPlayerDiplomacy`: the other player (`mPlayers[1]`) and the stance (`mEffectComboBoxes[1]`).
fn diplomacy<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let other = c.player(1);
            c.fields.mDiplomacyPlayer = other as u32;
            if let Some(s) = c.choice(5).selected {
                c.fields.mDiplomacy = s as u32;
            }
        }
        DetailEvent::Hide => {
            c.hide(Caption, 3);
            c.hide(Caption, 4);
            c.display_player(1, false);
            c.hide(Caption, 5);
            c.hide_choice(5);
        }
        DetailEvent::Load => {
            let (p, other, stance) = (c.fields.mPlayer, c.fields.mDiplomacyPlayer, c.fields.mDiplomacy);
            c.set_player(0, p as u32);
            c.set_player(1, other as u32);
            c.select_choice(5, stance as u32);
        }
        DetailEvent::Show => {
            c.set_rect(Caption, 3, 405.0, 666.0, 20.0, 20.0);
            c.text_id(3, IDS_TO, sim_world);
            c.align(3, TextAlignment::Center);
            c.show(Caption, 3);
            let x = c.right(Caption, 3) + 10.0;
            label(c, 4, IDS_SE_PLAYER, x, 641.0, 175.0, 20.0, sim_world);
            c.locate_player(1, x, 666.0);
            c.player_flags(1, 0x99);
            c.display_player(1, true);
            let y = c.player_rect(1)[3] + 5.0;
            label(c, 5, IDS_TRIGGER_EDITOR_DIPLOMACY, x, y, 100.0, 20.0, sim_world);
            let y = c.bottom(Caption, 5) + 3.0;
            c.show_choice_ids(5, [x, y], 100, IDS_ALLIED..=IDS_TRIGGER_ENEMY, sim_world);
            c.player_flags(0, 0x99);
        }
        _ => {}
    }
}

/// The two statistics listed as "for future use" (`j - 0x79e0` 22 and 23).
const STAT_BASE: u32 = 0x79e0;

/// `EESETSETPlayerResource`: the attribute (`mEffectComboBoxes[1]`), the mode (`mComboBoxes[2]`), the amount
/// (`mEditBoxes[0]`).
fn attribute<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            if let Some(s) = c.choice(5).selected {
                c.fields.mPlayerAttribute = s as u32;
            }
            if let Some(s) = c.choice(2).selected {
                c.fields.mPlayerAttributeMode = s as u32;
            }
            let n = c.amount().value();
            c.fields.mPlayerAttributeAmount = n as u32;
        }
        DetailEvent::Hide => {
            c.hide(Caption, 3);
            c.hide_choice(5);
            c.hide_choice(2);
            c.hide(Caption, 4);
            c.hide_amount();
        }
        DetailEvent::Load => {
            let p = c.fields.mPlayer;
            c.set_player(0, p as u32);
            let a = c.fields.mPlayerAttribute;
            if c.choice(5).selected != Some(a as u32) {
                c.select_choice(5, a as u32);
            }
            let mode = c.fields.mPlayerAttributeMode;
            if c.choice(2).selected != Some(mode as u32) {
                c.select_choice(2, mode as u32);
            }
            let n = c.fields.mPlayerAttributeAmount;
            c.set_amount(n as i32);
        }
        DetailEvent::Show => {
            label(c, 3, IDS_TRIGGER_EDITOR_ATTRIBUTE, 405.0, 641.0, 75.0, 20.0, sim_world);
            let x = c.right(Caption, 3) + 5.0;
            let mut lines = Vec::new();
            for i in 0..=10 {
                lines.push(c.string(i + IDS_TRIGGER_RESOURCE_FIRST, sim_world));
            }
            let variable = c.string(IDS_VARIABLE, sim_world);
            for j in 0..10 {
                let mut line = variable.clone();
                line.extend_from_slice(j.to_string().as_bytes());
                lines.push(line);
            }
            for j in IDS_RESOURCE_NAME_FIRST..=IDS_RESOURCE_NAME_IRON {
                let first = c.string(j, sim_world);
                for which in [IDS_SENT, IDS_RECEIVED] {
                    let second = c.string(which, sim_world);
                    let mut line = first.clone();
                    line.push(b' ');
                    line.extend_from_slice(&second);
                    lines.push(line);
                }
            }
            for j in IDS_BUILDINGS_LOST..=IDS_STAT_FOR_FUTURE_USE6 {
                let future = matches!(j.wrapping_sub(STAT_BASE), 22 | 23);
                lines.push(c.string(if future { IDS_STAT_FOR_FUTURE_USE6 } else { j }, sim_world));
            }
            for i in 0..=5 {
                lines.push(c.string(i + IDS_TRIGGER_PLAYER_SETTING_FIRST, sim_world));
            }
            c.show_choice(5, [x, 641.0], 125, lines);
            let y = c.bottom(Caption, 3) + 3.0;
            c.show_choice_ids(2, [x, y], 165, IDS_TO_EXACTLY..=IDS_TO_DECREASE_BY, sim_world);
            let y = c.choice_rect(2)[3] + 5.0;
            label(c, 4, IDS_AMOUNT, x, y, 75.0, 20.0, sim_world);
            let x = c.choice_rect(2)[2] - 60.0;
            c.set_amount(0);
            c.show_amount(x, y);
            c.player_flags(0, 0x98);
        }
        _ => {}
    }
}

/// The area/object radios (`mRadioButtons[radio]`, `[radio + 1]`) and their label and scenario combo box set from
/// the effect: the area or the object `which` picked with the combo box's event held off.
fn load_area_object<H: DetailHost + ?Sized>(
    c: &mut Fx<H>,
    radio: u32,
    label: u32,
    scen: u32,
    area: bool,
    which: (u32, u32),
    sim_world: &mut ee_sim::World,
) {
    if area {
        c.check(radio);
    } else {
        c.check(radio + 1);
    }
    c.fill_area_object(label, scen, area, sim_world);
    c.select_target(scen, if area { which.0 } else { which.1 });
}

/// "----" over an area/object combo box (`mLabels[k]`, 175 by 18).
fn dashes<H: DetailHost + ?Sized>(c: &mut Fx<H>, k: u32, x: f32, y: f32) {
    c.set_rect(Caption, k, x, y, 175.0, 18.0);
    c.text(k, b"----");
    c.show(Caption, k);
}

/// The player label and picker moved below (the camera and flare types).
fn player_below<H: DetailHost + ?Sized>(c: &mut Fx<H>, x: f32, label_y: f32, picker_y: f32) {
    c.player_flags(0, 0x88);
    c.locate(Caption, 2, x, label_y);
    c.locate_player(0, x, picker_y);
    c.player_flags(0, 0x88);
}

/// `EESETSETPlayerView` (the script camera): move to (`mRadioButtons[0..2]`, `mScenarioComboBoxes[1]`), face
/// (`[2..4]`, `[2]`), follow and track (`mCheckBoxes[1]`, `[0]`), the scroll speed and zoom sliders (`[0]`, `[1]`).
fn camera<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let area = c.radio_checked(0);
            c.fields.mUsesLocationArea = area;
            if let Some(s) = c.target(1).selected {
                if area {
                    c.fields.mLocationArea = s as u32;
                } else {
                    c.fields.mLocationObject = s as u32;
                }
            }
            let area = c.radio_checked(2);
            c.fields.mUsesTargetArea = area;
            if let Some(s) = c.target(2).selected {
                if area {
                    c.fields.mTargetArea = s as u32;
                } else {
                    c.fields.mTargetObject = s as u32;
                }
            }
            let follow = c.effect_check(1);
            c.fields.mIsAttack = follow;
            let track = c.effect_check(0);
            c.fields.mUsesFavorites = track;
            let v = c.slider(0);
            c.fields.mIntValue1 = v as i32;
            let v = c.slider(1);
            c.fields.mIntValue2 = v as i32;
        }
        DetailEvent::Hide => {
            c.hide(Caption, 3);
            c.hide_target(1);
            c.hide_radio(1);
            c.hide_radio(0);
            c.hide(Caption, 5);
            c.hide(Caption, 6);
            c.hide_check(1);
            c.hide_check(0);
            c.hide(Caption, 4);
            c.hide_target(2);
            c.hide_radio(3);
            c.hide_radio(2);
            c.hide(Slider, 0);
            c.hide(Slider, 1);
            c.set_role(0, SliderRole::None);
            c.set_role(1, SliderRole::None);
            for k in [7, 9, 8, 10] {
                c.hide(Caption, k);
            }
            c.locate(Caption, 2, 220.0, 641.0);
            c.locate_player(0, 220.0, 666.0);
        }
        DetailEvent::Load => {
            let p = c.fields.mPlayer;
            c.set_player(0, p as u32);
            let e = c.fields;
            load_area_object(
                c,
                0,
                3,
                1,
                e.mUsesLocationArea,
                (e.mLocationArea as u32, e.mLocationObject as u32),
                sim_world,
            );
            load_area_object(c, 2, 4, 2, e.mUsesTargetArea, (e.mTargetArea as u32, e.mTargetObject as u32), sim_world);
            c.set_checked(1, e.mIsAttack);
            c.set_checked(0, e.mUsesFavorites);
            c.set_slider(0, e.mIntValue1 as i32, sim_world);
            c.fire_range(0, sim_world);
            c.set_slider(1, e.mIntValue2 as i32, sim_world);
            c.fire_range(1, sim_world);
            c.bind_pair(0, RadioAction::Camera);
            c.bind_pair(2, RadioAction::Camera);
        }
        DetailEvent::Show => {
            radio(c, 0, IDS_USE_AREA, 220.0, 641.0);
            let y = c.radio_edge(0, 3) + 1.0;
            radio(c, 1, IDS_TRIGGER_EDITOR_USE_OBJECT_76AF, 220.0, y);
            let y = c.radio_edge(1, 3) + 3.0;
            dashes(c, 3, 220.0, y);
            let y = c.bottom(Caption, 3) + 1.0;
            c.show_target(1, [220.0, y], 0xaf, None, sim_world);
            player_below(c, 10.0, 690.0, 713.0);
            label(c, 5, IDS_MOVE_CAMERA, 220.0, 616.0, 175.0, 20.0, sim_world);
            let x = c.right(Caption, 5) + 5.0;
            radio(c, 2, IDS_USE_AREA, x, 641.0);
            let y = c.radio_edge(2, 3) + 1.0;
            radio(c, 3, IDS_TRIGGER_EDITOR_USE_OBJECT_76AF, x, y);
            let (x, y) = (c.right(Caption, 5) + 5.0, c.radio_edge(3, 3) + 3.0);
            dashes(c, 4, x, y);
            let y = c.bottom(Caption, 4) + 1.0;
            c.show_target(2, [x, y], 0xaf, None, sim_world);
            player_below(c, 10.0, 690.0, 713.0);
            let x = c.right(Caption, 5) + 5.0;
            label(c, 6, IDS_FACE_CAMERA, x, 616.0, 175.0, 20.0, sim_world);
            let x = c.right(Caption, 6) + 5.0;
            c.show_check(1, Some(IDS_FOLLOW), x, 616.0, 100);
            c.show_check(0, Some(IDS_TRACK), x + 109.0, 616.0, 100);
            let (x, y) = (c.right(Caption, 6) + 5.0, c.radio_edge(3, 3) + 3.0);
            label(c, 8, IDS_ZOOM_LEVEL, x, y, 140.0, 20.0, sim_world);
            let x2 = c.right(Caption, 8) + 1.0;
            c.set_rect(Caption, 10, x2, y, 70.0, 20.0);
            c.show(Caption, 10);
            let y = c.bottom(Caption, 8) + 1.0;
            c.set_rect(Slider, 1, x, y, 210.0, 20.0);
            c.range(1, 0, 0x65, sim_world);
            c.show(Slider, 1);
            c.set_role(1, SliderRole::Zoom);
            let v = c.slider(1);
            c.number(10, v.wrapping_sub(10));
            label(c, 7, IDS_SCROLL_SPEED, x, 641.0, 140.0, 20.0, sim_world);
            let x2 = c.right(Caption, 7) + 1.0;
            c.set_rect(Caption, 9, x2, 641.0, 70.0, 20.0);
            c.show(Caption, 9);
            let y = c.bottom(Caption, 7) + 1.0;
            c.set_rect(Slider, 0, x, y, 210.0, 20.0);
            c.range(0, 0, 100, sim_world);
            c.show(Slider, 0);
            c.set_role(0, SliderRole::Scroll);
            let v = c.slider(0);
            c.number(9, v);
        }
        _ => {}
    }
}

/// `EESETSETMiniMapFlare`: the flare's area or object (`mRadioButtons[0..2]`, `mScenarioComboBoxes[1]`).
fn flare<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::Store => {
            let area = c.radio_checked(0);
            c.fields.mUsesLocationArea = area;
            if let Some(s) = c.target(1).selected {
                if area {
                    c.fields.mLocationArea = s as u32;
                } else {
                    c.fields.mLocationObject = s as u32;
                }
            }
        }
        DetailEvent::Hide => {
            c.hide(Caption, 3);
            c.hide_target(1);
            c.hide_radio(1);
            c.hide_radio(0);
        }
        DetailEvent::Load => {
            let p = c.fields.mPlayer;
            c.set_player(0, p as u32);
            let e = c.fields;
            load_area_object(
                c,
                0,
                3,
                1,
                e.mUsesLocationArea,
                (e.mLocationArea as u32, e.mLocationObject as u32),
                sim_world,
            );
            c.bind_pair(0, RadioAction::Camera);
        }
        DetailEvent::Show => {
            radio(c, 0, IDS_USE_AREA, 430.0, 641.0);
            let y = c.radio_edge(0, 3) + 1.0;
            radio(c, 1, IDS_TRIGGER_EDITOR_USE_OBJECT_76AF, 430.0, y);
            let x = c.radio_edge(1, 2) + 10.0;
            dashes(c, 3, x, 641.0);
            let y = c.bottom(Caption, 3) + 1.0;
            c.show_target(1, [x, y], 0xaf, None, sim_world);
            player_below(c, 220.0, 641.0, 666.0);
        }
        _ => {}
    }
}
