//! The civilization list box (`EECBUIListBox`) as a model: its lines, its selection and its members, for the
//! model-backed screens' lists (the civilization choice's and the builder's; no toolkit list box of the class is
//! made any more).

/// A civilization list box whose lines live in Rust (a model-backed screen's: the screen has no toolkit form, so the
/// list has no toolkit control): the toolkit's `UILBString` base (its lines, its selection) with the `EECBUIListBox`
/// members beside them; the class's logic ([`crate::civilization::civ_list`]) runs on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CivListBox<L> {
    pub lines: Vec<L>,
    /// `mCurrentSelection`, `mHasSelection`.
    pub selection: u32,
    pub has_selection: bool,
    /// `mAutoSelect`.
    pub auto_select: bool,
    pub upgrades_only: bool,
    pub show_points: bool,
    pub sort: bool,
    pub tabable: bool,
    /// The first line shown (the scroll bar's value; the screen scrolls it).
    pub scroll: usize,
    /// The list's selection-changed trigger fired since [`CivListBox::take_fired`] (a selection change asked to
    /// fire): the screen runs the trigger's event after the change.
    fired: bool,
}

impl<L> Default for CivListBox<L> {
    fn default() -> Self {
        CivListBox {
            lines: Vec::new(),
            selection: 0,
            has_selection: false,
            auto_select: false,
            upgrades_only: false,
            show_points: false,
            sort: false,
            tabable: false,
            scroll: 0,
            fired: false,
        }
    }
}

impl<L> CivListBox<L> {
    /// `EECBUIListBox(..)`: upgrades only, the points shown, sorted, `tabable` (its table's start-checked flag); its
    /// constructor's `ChangeSelectionIndex(0, false, false)` selects nothing in an empty list.
    pub fn new(tabable: bool) -> Self {
        CivListBox { upgrades_only: true, show_points: true, sort: true, tabable, ..CivListBox::default() }
    }

    /// The selected line, when there are lines and a selection (`GetCurrentSelection`'s OK).
    pub fn current(&self) -> Option<u32> {
        (!self.lines.is_empty() && self.has_selection).then_some(self.selection)
    }

    /// The selected line.
    pub fn current_line(&self) -> Option<&L> {
        self.lines.get(self.current()? as usize)
    }

    /// `UIListBox::ChangeSelectionIndex(index, fire, ..)`: past the end the last line; a change fires.
    pub fn select(&mut self, index: u32, fire: bool) {
        let count = self.lines.len() as u32;
        let index = if count > 0 && index >= count { count - 1 } else { index };
        if !self.has_selection || self.selection != index {
            self.selection = index;
            self.fired |= fire;
            self.has_selection = true;
        }
    }

    /// `DeleteAllEntries`: no line, no selection.
    pub fn delete_all(&mut self) {
        self.lines.clear();
        self.selection = 0;
        self.has_selection = false;
    }

    /// `DeleteLine(i)`: the line gone, the selection kept on its line.
    pub fn delete(&mut self, i: u32) {
        if (i as usize) < self.lines.len() {
            self.lines.remove(i as usize);
        }
        let count = self.lines.len() as u32;
        if self.has_selection && (self.selection > i || count > 0 && self.selection == count) {
            self.selection -= 1;
        }
    }

    /// Whether the selection-changed trigger fired since the last call.
    pub fn take_fired(&mut self) -> bool {
        std::mem::take(&mut self.fired)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_selects_and_deletes() {
        let mut l = CivListBox::new(true);
        assert_eq!(l.current(), None);
        l.select(3, true);
        // no line: line 3 kept, but no current selection
        assert_eq!((l.selection, l.current(), l.take_fired(), l.take_fired()), (3, None, true, false));
        l.lines = vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()];
        l.select(9, false);
        assert_eq!((l.current(), l.take_fired()), (Some(2), false));
        l.delete(0);
        assert_eq!((l.current(), l.lines.len()), (Some(1), 2));
        l.delete(1);
        assert_eq!(l.current(), Some(0));
        l.delete_all();
        assert_eq!((l.current(), l.has_selection), (None, false));
    }
}
