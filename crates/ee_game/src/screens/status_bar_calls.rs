//! Status button layout and copying for the icon, bar and two value labels.
use crate::screens::game_cpp::Cpp;

/// The value labels (`kSBAValues`): the bar's value under it, the second over it.
const SBA_VALUE: u32 = 0;
const SBA_VALUE2: u32 = 1;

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
