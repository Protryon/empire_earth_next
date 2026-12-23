//! The trigger pages' changes on the live editor form, the map seed generator and the sliders' number format.

#[cfg(not(test))]
use crate::editor::editor_calls as calls;
#[cfg(not(test))]
use crate::editor::editor_form_ffi;
#[cfg(not(test))]
use crate::editor::editor_groups::EditorPage;
#[cfg(not(test))]
use crate::editor::editor_tscreen::TriggerCommand;
#[cfg(not(test))]
use crate::editor::editor_tsubs::{PageEvent, SUB_EFFECT, SUB_OBJECT};
#[cfg(not(test))]
use crate::ui_runtime::world_form::FormKey;
#[cfg(not(test))]
use ee_sim::scenario::kinds::{ComputerAction, ConditionKind, EffectKind};

/// The first integer draw from a fresh generator seeded with the current clock.
pub(crate) fn map_seed(seed: u32) -> i32 {
    let mut random =
        ee_base::random::LcgRandom { seed, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 };
    random.generate_int(0, 1_000_000)
}

// ------------------------------------------------------------------------------------------- the editor's events

/// Call the form's trigger pages.
#[cfg(not(test))]
fn with_pages(form: Option<FormKey>, call: impl FnOnce(&crate::editor::editor_tscreen_ffi::TriggerPages)) {
    calls::with_trigger_pages(editor_form_ffi::tab(form, EditorPage::Triggers), call);
}

/// Choose a row from the shared trigger list without dispatching through a toolkit list box.
#[cfg(not(test))]
pub(crate) fn choose_trigger_entry(form: Option<FormKey>, row: u32, sim_world: &mut ee_sim::World) {
    calls::send_trigger(editor_form_ffi::tab(form, EditorPage::Triggers), TriggerCommand::ChooseEntry(row), sim_world);
}

/// Select the page by id without a radio button or synthetic event.
#[cfg(not(test))]
pub(crate) fn show_trigger_tab(form: Option<FormKey>, id: u32, sim_world: &mut ee_sim::World) {
    calls::send_trigger(editor_form_ffi::tab(form, EditorPage::Triggers), TriggerCommand::ShowTab(id), sim_world);
}

#[cfg(not(test))]
pub(crate) fn statement_action(
    form: Option<FormKey>,
    action: crate::editor::editor_trigger::StatementAction,
    sim_world: &mut ee_sim::World,
) {
    with_pages(form, |pages| pages.statement_action(action, sim_world));
}

#[cfg(not(test))]
fn refresh_trigger_screen(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    calls::send_trigger(editor_form_ffi::tab(form, EditorPage::Triggers), TriggerCommand::RefreshScreen, sim_world);
}

/// PlayerCombo::ChangeSelection refreshed the current trigger page. Release the
/// model lock before refreshing because this callback can read the same form.
#[cfg(not(test))]
pub(crate) fn select_object_player(
    form: Option<FormKey>,
    role: crate::editor::editor_object::ObjectPlayer,
    line: u32,
    sim_world: &mut ee_sim::World,
) {
    editor_form_ffi::update_model(form, |m| role.select(&mut m.object_fields, line));
    refresh_trigger_screen(form, sim_world);
}

#[cfg(not(test))]
pub(crate) fn cycle_object_filter(form: Option<FormKey>, filter: crate::editor::editor_object::ObjectFilter) {
    editor_form_ffi::update_model(form, |m| m.object_fields.cycle(filter));
}

/// Family and class changes regenerate an automatic object name immediately.
#[cfg(not(test))]
pub(crate) fn select_object_category(
    form: Option<FormKey>,
    category: crate::editor::editor_object::ObjectCategory,
    line: usize,
    sim_world: &mut ee_sim::World,
) {
    editor_form_ffi::update_model(form, |m| category.select(&mut m.object_fields, line));
    with_pages(form, |pages| pages.update_object_selection(sim_world));
}

#[cfg(not(test))]
pub(crate) fn compare_condition_player(form: Option<FormKey>, compare: bool) {
    editor_form_ffi::update_model(form, |m| m.trigger_draft.set_comparison(compare));
}

#[cfg(not(test))]
pub(crate) fn select_effect_choice(
    form: Option<FormKey>,
    (index, line): (usize, usize),
    sim_world: &mut ee_sim::World,
) {
    let (mut found, mut ai_attribute) = (false, false);
    editor_form_ffi::update_model(form, |m| {
        let choices = &mut m.trigger_draft.effect_choices;
        let Some(field) = choices.get_mut(index) else { return };
        field.select(line as u32);
        found = true;
        ai_attribute = m.trigger_types.effect == Some(EffectKind::Computer)
            && choices[0].selected == Some(ComputerAction::Variable.code());
    });
    if !found {
        return;
    }
    with_pages(form, |pages| match index {
        0 => pages.change_effect_action(sim_world),
        1 if ai_attribute => pages.show_ai_attribute(sim_world),
        4 | 5 => pages.page_event(SUB_EFFECT, PageEvent::Refresh, sim_world),
        _ => {}
    });
}

#[cfg(not(test))]
pub(crate) fn select_effect_target(
    form: Option<FormKey>,
    (index, line): (usize, usize),
    sim_world: &mut ee_sim::World,
) {
    let mut selected = false;
    editor_form_ffi::update_model(form, |m| {
        let Some(field) = m.trigger_draft.effect_targets.choices.get_mut(index) else { return };
        if field.bounds.is_some() && line < field.lines.len() {
            field.select(line as u32);
            selected = true;
        }
    });
    if !selected {
        return;
    }
    with_pages(form, |pages| match index {
        0 => pages.change_effect_action(sim_world),
        _ => pages.page_event(SUB_EFFECT, PageEvent::Refresh, sim_world),
    });
}

#[cfg(not(test))]
pub(crate) fn select_effect_player(
    form: Option<FormKey>,
    role: crate::editor::editor_tscreen::TriggerPlayer,
    line: u32,
    sim_world: &mut ee_sim::World,
) {
    editor_form_ffi::update_model(form, |m| m.trigger_draft.effect_players[role as usize].select(line));
    refresh_trigger_screen(form, sim_world);
}

#[cfg(not(test))]
pub(crate) fn select_condition_player(
    form: Option<FormKey>,
    role: crate::editor::editor_tscreen::TriggerPlayer,
    line: u32,
    sim_world: &mut ee_sim::World,
) {
    editor_form_ffi::update_model(form, |m| m.trigger_draft.condition_players.select(role as usize, line));
    refresh_trigger_screen(form, sim_world);
}

#[cfg(not(test))]
pub(crate) fn select_condition_trigger(form: Option<FormKey>, index: usize, sim_world: &mut ee_sim::World) {
    editor_form_ffi::update_model(form, |m| m.trigger_draft.condition_trigger.select(index));
    refresh_trigger_screen(form, sim_world);
}

#[cfg(not(test))]
pub(crate) fn set_condition_check(form: Option<FormKey>, index: usize, checked: bool) {
    if index >= 3 {
        return;
    }
    editor_form_ffi::update_model(form, |m| {
        m.trigger_draft.condition_checks[index] = checked;
        if m.trigger_types.condition == Some(ConditionKind::GameAttribute) {
            m.trigger_draft.show_game_fields();
        }
    });
}

#[cfg(not(test))]
pub(crate) fn update_condition_hour(
    form: Option<FormKey>,
    change: impl FnOnce(&mut crate::editor::editor_tscreen::ConditionHour),
) {
    editor_form_ffi::update_model(form, |m| change(&mut m.trigger_draft.hour));
}

#[cfg(not(test))]
pub(crate) fn choose_effect_radio(form: Option<FormKey>, index: usize, sim_world: &mut ee_sim::World) {
    if index < 6 {
        with_pages(form, |pages| pages.choose_effect_radio(index, sim_world));
    }
}

/// Publish the requested scenario type before any hide/show callback re-enters the editor.
#[cfg(not(test))]
pub(crate) fn select_trigger_type(
    form: Option<FormKey>,
    choice: crate::editor::editor_subscreens::TypeChoice,
    sim_world: &mut ee_sim::World,
) {
    let mut valid = false;
    editor_form_ffi::update_model(form, |m| valid = choice.select(&mut m.trigger_types));
    if !valid {
        return;
    }
    with_pages(form, |pages| pages.change_type(choice, sim_world));
}

/// Changing a parent regenerates the object's name.
#[cfg(not(test))]
pub(crate) fn select_object_reference(
    form: Option<FormKey>,
    reference: crate::editor::editor_object::ObjectReference,
    line: u32,
    sim_world: &mut ee_sim::World,
) {
    use crate::editor::editor_object::ObjectReference;
    editor_form_ffi::update_model(form, |m| reference.select(&mut m.object_fields, line));
    if reference != ObjectReference::Parent {
        return;
    }
    with_pages(form, |pages| pages.update_object_selection(sim_world));
}

/// Enter on either object count commits the entry before recalculating its automatic name.
#[cfg(not(test))]
pub(crate) fn commit_object_counts(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    with_pages(form, |pages| {
        pages.page_event(SUB_OBJECT, PageEvent::Store, sim_world);
        pages.update_object_selection(sim_world);
    });
}

/// Iced passes the complete mode so the two anchor types remain distinct when the scenario is saved.
#[cfg(not(test))]
pub(crate) fn select_area_mode(form: Option<FormKey>, mode: crate::editor::editor_area::AreaMode) {
    with_pages(form, |pages| pages.set_area_mode(mode));
}

/// The CRT's `sprintf(text, format, value)` of one floating conversion (`%f`, `%e`, `%g` with the flags `-`, `+`,
/// space, `#`, `0`, a width and a precision; `%%`), the rest of the format copied: the slider labels' formats
/// ("%2.0f", "%#2.1f", "%g").
pub fn c_float_text(format: &[u8], value: f64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < format.len() {
        if format[k] != b'%' {
            out.push(format[k]);
            k += 1;
            continue;
        }
        let start = k;
        k += 1;
        let (mut left, mut plus, mut space, mut alt, mut zero) = (false, false, false, false, false);
        while let Some(&c) = format.get(k) {
            match c {
                b'-' => left = true,
                b'+' => plus = true,
                b' ' => space = true,
                b'#' => alt = true,
                b'0' => zero = true,
                _ => break,
            }
            k += 1;
        }
        let mut width = 0usize;
        while let Some(c) = format.get(k).filter(|c| c.is_ascii_digit()) {
            width = width * 10 + (c - b'0') as usize;
            k += 1;
        }
        let mut precision = None;
        if format.get(k) == Some(&b'.') {
            k += 1;
            let mut n = 0usize;
            while let Some(c) = format.get(k).filter(|c| c.is_ascii_digit()) {
                n = n * 10 + (c - b'0') as usize;
                k += 1;
            }
            precision = Some(n);
        }
        while matches!(format.get(k), Some(b'l' | b'L' | b'h')) {
            k += 1;
        }
        let Some(&conversion) = format.get(k) else {
            out.extend_from_slice(&format[start..]);
            break;
        };
        k += 1;
        let body = match conversion {
            b'%' => {
                out.push(b'%');
                continue;
            }
            b'f' | b'F' => fixed(value.abs(), precision.unwrap_or(6), alt),
            b'e' | b'E' => exponent(value.abs(), precision.unwrap_or(6), alt, conversion == b'E'),
            b'g' | b'G' => general(value.abs(), precision.unwrap_or(6), alt, conversion == b'G'),
            _ => {
                out.extend_from_slice(&format[start..k]);
                continue;
            }
        };
        let sign: &[u8] = if value.is_sign_negative() && !value.is_nan() {
            b"-"
        } else if plus {
            b"+"
        } else if space {
            b" "
        } else {
            b""
        };
        let length = sign.len() + body.len();
        let pad = width.saturating_sub(length);
        if left {
            out.extend_from_slice(sign);
            out.extend_from_slice(&body);
            out.extend(core::iter::repeat_n(b' ', pad));
        } else if zero && value.is_finite() {
            out.extend_from_slice(sign);
            out.extend(core::iter::repeat_n(b'0', pad));
            out.extend_from_slice(&body);
        } else {
            out.extend(core::iter::repeat_n(b' ', pad));
            out.extend_from_slice(sign);
            out.extend_from_slice(&body);
        }
    }
    out
}

/// `%.Nf` of a non-negative value (`#`: the point kept with no digits after it).
fn fixed(v: f64, precision: usize, alt: bool) -> Vec<u8> {
    if !v.is_finite() {
        return if v.is_nan() { b"nan".to_vec() } else { b"inf".to_vec() };
    }
    let mut t = format!("{v:.precision$}").into_bytes();
    if alt && precision == 0 {
        t.push(b'.');
    }
    t
}

/// `%.Ne` of a non-negative value: the exponent signed, at least two digits.
fn exponent(v: f64, precision: usize, alt: bool, upper: bool) -> Vec<u8> {
    if !v.is_finite() {
        return fixed(v, precision, alt);
    }
    let t = format!("{v:.precision$e}");
    let (mantissa, e) = t.split_once('e').unwrap_or((&t, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let mut out = mantissa.as_bytes().to_vec();
    if alt && precision == 0 {
        out.push(b'.');
    }
    out.push(if upper { b'E' } else { b'e' });
    out.push(if e < 0 { b'-' } else { b'+' });
    out.extend_from_slice(format!("{:02}", e.unsigned_abs()).as_bytes());
    out
}

/// `%.Ng` of a non-negative value: N significant digits (at least 1), the fixed form for an exponent from -4 to
/// N-1, else the exponent form; trailing zeros (and a bare point) dropped unless `#`.
fn general(v: f64, precision: usize, alt: bool, upper: bool) -> Vec<u8> {
    if !v.is_finite() {
        return fixed(v, precision, alt);
    }
    let p = precision.max(1);
    // the exponent after rounding to p digits
    let e = if v == 0.0 {
        0
    } else {
        let t = format!("{:.*e}", p - 1, v);
        t.split_once('e').map_or(0, |(_, e)| e.parse::<i32>().unwrap_or(0))
    };
    let mut out = if e < -4 || e >= p as i32 {
        exponent(v, p - 1, alt, upper)
    } else {
        fixed(v, (p as i32 - 1 - e) as usize, alt)
    };
    if !alt {
        let (digits, tail) = match out.iter().position(|&c| c == b'e' || c == b'E') {
            Some(at) => (out[..at].to_vec(), out[at..].to_vec()),
            None => (out.clone(), Vec::new()),
        };
        let mut digits = digits;
        if digits.contains(&b'.') {
            while digits.last() == Some(&b'0') {
                digits.pop();
            }
            if digits.last() == Some(&b'.') {
                digits.pop();
            }
        }
        digits.extend_from_slice(&tail);
        out = digits;
    }
    out
}

#[cfg(test)]
#[path = "editor_tabsx_tests.rs"]
mod tests;
