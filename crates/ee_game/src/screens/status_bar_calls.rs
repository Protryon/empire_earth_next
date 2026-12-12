//! Status button layout and copying for the icon, bar and two value labels.
use crate::screens::game_cpp::Cpp;

/// `kScenarioEditorInset`, `kInset`: the bar's inset in the button's height.
const SBA_EDITOR_INSET: f32 = 0.43;
const SBA_INSET: f32 = 0.46;
/// The value labels (`kSBAValues`): the bar's value under it, the second over it.
const SBA_VALUE: u32 = 0;
const SBA_VALUE2: u32 = 1;

/// A value label's look: right aligned, white, transparent.
fn sba_value_style(c: &mut impl Cpp, bar: usize, which: u32) {
    c.sba_value_right(bar, which);
    c.sba_value_white(bar, which);
    c.sba_value_transparent(bar, which);
}

/// The constructor's body (`rect` its `GERectangle*`, `form` its `UIForm*`): the icon, the green bar and the two
/// value labels laid out for the main game (`large_icon`: the icon as high as the inset) or the scenario editor.
pub(crate) fn construct(c: &mut impl Cpp, bar: usize, rect: usize, form: usize, editor: bool, large_icon: bool) {
    let (left, top, right, bottom) =
        (c.sba_rect_left(rect), c.sba_rect_top(rect), c.sba_rect_right(rect), c.sba_rect_bottom(rect));
    let height = c.sba_rect_height(rect);
    c.sba_set_pressed(bar, false);
    let (inset, icon, bar_left);
    if editor {
        inset = height * SBA_EDITOR_INSET;
        icon = inset;
        bar_left = left + c.sba_border(bar);
    } else if large_icon {
        inset = height * SBA_INSET;
        icon = inset;
        bar_left = left + c.sba_border(bar);
    } else {
        inset = height * SBA_INSET;
        let width = c.sba_rect_width(rect);
        let size = if width < height { width } else { height };
        let icon_size = size - (c.sba_border(bar) * 2.0 + 0.125);
        icon = icon_size;
        bar_left = left + icon;
    }
    let border = c.sba_border(bar);
    let icon_left = left + border;
    let icon_top = top + border;
    c.sba_icon_new(bar, form, icon_left, icon_top, icon_left + icon, icon_top + icon);
    c.sba_bar_new(bar, form, bar_left, top + inset, right - (border + 2.0), bottom - inset);
    c.sba_bar_verify(bar);
    c.sba_bar_green(bar);
    c.sba_bar_grey(bar);
    c.sba_bar_opaque(bar);
    let value_top = c.sba_bar_bottom(bar) + 2.0;
    let value_bottom = bottom - border;
    let font = c.sba_closest_font((value_bottom - value_top) as u32);
    c.sba_value_new(bar, SBA_VALUE, font, form, left + border, value_top, right - border, value_bottom);
    c.sba_value_verify(bar);
    sba_value_style(c, bar, SBA_VALUE);
    let value2_top = top + border + 2.0;
    let value2_bottom = c.sba_bar_top(bar);
    let font = c.sba_closest_font((value2_bottom - value2_top) as u32);
    c.sba_value_new(bar, SBA_VALUE2, font, form, left + border, value2_top, right - border, value2_bottom);
    c.sba_font_dereference(font);
    sba_value_style(c, bar, SBA_VALUE2);
    if editor {
        c.sba_black(bar);
        c.sba_bg_opaque(bar);
    }
}

/// The destructor's body.
pub(crate) fn destroy(c: &mut impl Cpp, bar: usize) {
    c.sba_bar_delete(bar);
    c.sba_icon_delete(bar);
    c.sba_value_delete(bar, SBA_VALUE);
    c.sba_value_delete(bar, SBA_VALUE2);
}

/// Copy the control and children in order, preserving the last label's result.
pub(crate) fn copy_data(c: &mut impl Cpp, bar: usize) -> i64 {
    c.sba_base_copy_data(bar);
    c.sba_bar_copy_data(bar);
    c.sba_icon_copy_data(bar);
    c.sba_value_copy_data(bar, SBA_VALUE);
    c.sba_value_copy_data(bar, SBA_VALUE2)
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use crate::screens::game_cpp::Ffi;

    /// `EEUIFMGStatusBar`'s constructor's body (`rect` the `GERectangle*`, `form` the `UIForm*`).
    pub fn ee_screens_sba_construct(bar: usize, rect: usize, form: usize, editor: bool, large_icon: bool) {
        super::construct(&mut Ffi, bar, rect, form, editor, large_icon)
    }
    /// `~EEUIFMGStatusBar`'s body.
    pub fn ee_screens_sba_destroy(bar: usize) {
        super::destroy(&mut Ffi, bar)
    }
    /// `EEUIFMGStatusBar::CopyData`.
    pub fn ee_screens_sba_copy_data(bar: usize) -> i64 {
        super::copy_data(&mut Ffi, bar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::game_cpp::Fake;

    const BAR: usize = 0xb0;

    #[test]
    fn the_main_game_layout() {
        let mut f = Fake::default();
        // a 100 x 50 button at (10, 20), border 1: the icon as wide as the height less the border's
        f.answer("sba_rect_left", &[10]).answer("sba_rect_top", &[20]).answer("sba_rect_right", &[110]);
        f.answer("sba_rect_bottom", &[70]).answer("sba_rect_height", &[50]).answer("sba_rect_width", &[100]);
        f.answer("sba_border", &[1, 1]).answer("sba_bar_bottom", &[50]).answer("sba_bar_top", &[43]);
        f.answer("sba_closest_font", &[5, 6]);
        construct(&mut f, BAR, 1, 2, false, false);
        let calls = f.calls();
        assert!(calls.contains("sba_icon_new(176, 2, 11.0, 21.0, 58.875, 68.875)"));
        assert!(calls.contains("sba_bar_new(176, 2, 57.875, 43.0, 107.0, 47.0)"));
        assert!(calls.contains("sba_closest_font(17)\nsba_value_new(176, 0, 5, 2, 11.0, 52.0, 109.0, 69.0)"));
        assert!(calls.contains("sba_value_new(176, 1, 6, 2, 11.0, 23.0, 109.0, 43.0)\nsba_font_dereference(6)"));
        assert!(calls.ends_with("sba_value_transparent(176, 1)"));
    }

    #[test]
    fn the_editor_layout_is_black() {
        let mut f = Fake::default();
        f.answer("sba_rect_height", &[100]);
        construct(&mut f, BAR, 1, 2, true, false);
        assert!(f.calls().contains("sba_bar_new(176, 2, 0.0, 43.0, -2.0, -43.0)"));
        assert!(f.calls().ends_with("sba_black(176)\nsba_bg_opaque(176)"));
    }

    #[test]
    fn copy_and_destroy_keep_the_editor_children_in_order() {
        let mut f = Fake::default();
        f.answer("sba_value_copy_data", &[0, 9]);
        assert_eq!(copy_data(&mut f, BAR), 9);
        destroy(&mut f, BAR);
        assert_eq!(
            f.calls(),
            "sba_base_copy_data(176)\nsba_bar_copy_data(176)\nsba_icon_copy_data(176)\n\
         sba_value_copy_data(176, 0)\nsba_value_copy_data(176, 1)\n\
         sba_bar_delete(176)\nsba_icon_delete(176)\n\
         sba_value_delete(176, 0)\nsba_value_delete(176, 1)"
        );
    }
}
