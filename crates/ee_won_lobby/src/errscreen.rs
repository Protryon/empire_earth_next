//! Scripted reference for the original lobby initialization failure controls.

/// The host's ops: each one C++ statement.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonErrScreenOp {
    /// `gLobbyData.get() != NULL` (0 or 1).
    PrvExists = 1,
    /// `(Container*)gLobbyData->mLobbyContainer.get()`.
    PrvContainer,
    /// `gLobbyInitFailed` (0 or 1).
    InitFailed,
    /// `gLobbyFailureDialog.get() != NULL` (0 or 1).
    FailureExists,
    /// `(Container*)gLobbyFailureDialog.get()`.
    FailureGet,
    /// `sErrDialog = new Dialog`.
    DialogNew,
    /// `sErrDialog->SetEndOnEscape(0)`.
    DialogNoEscape,
    /// `sErrBackground = WONShellNew(EeWonShellKind::MsDlgBack)`.
    BackgroundNew,
    /// `sErrLabel = new Label`.
    LabelNew,
    /// `sErrLabel->SetWrap(true)`.
    LabelWrap,
    /// `sErrLabel->SetHorzAlign(HorzAlign_Center)`.
    LabelCenter,
    /// `sErrLabel->SetAdjustHeightToFitText(true)`.
    LabelFit,
    /// `sErrText = GUIString("Lobby Error\n\n")`.
    TextNew,
    /// `sErrText.append(gLobbyInitError)`.
    TextAppendError,
    /// `sErrLabel->SetText(sErrText, true)`.
    LabelSetText,
    /// `sErrOkText = GUIString("Ok")`.
    OkTextNew,
    /// `sErrButton = static_cast<Button*>(WONShellNew(EeWonShellKind::MsButton, (intptr_t)&sErrOkText))`.
    ButtonNew,
    /// `sErrButton->SetButtonFlags(0x100, true)`.
    ButtonFlags,
    /// `sErrButton->SetSizeAtLeast(100, 0)`.
    ButtonSize,
    /// `sErrButton->RequestFocus()`.
    ButtonFocus,
    /// `sErrDialog->Fn2F6140(sErrBackground.get(), 3, sErrDialog.get(), 0, 0, 0, 0, 0)`.
    LayoutBackground,
    /// `sErrDialog->Fn2F6140(sErrLabel.get(), 0x1001, sErrDialog.get(), 10, 0, -20, 0, 0)`.
    LayoutLabel,
    /// `sErrDialog->AddChildLayout(new CenterLayout(sErrDialog.get(), sErrButton.get(), true, false), 0)`.
    CenterButton,
    /// `sErrDialog->Fn2F6140(sErrButton.get(), 0x200, sErrLabel.get(), 0, 20, 0, 0, 0)`.
    LayoutButton,
    /// `sErrVertical = new CenterLayout(sErrDialog.get(), sErrLabel.get(), false, true)`.
    VerticalNew,
    /// `sErrVertical->Add(sErrButton.get())`.
    VerticalAdd,
    /// `sErrDialog->AddChildLayout(sErrVertical, 0)`.
    VerticalLayout,
    /// `sErrDialog->AddChild(sErrBackground.get())`.
    AddBackground,
    /// `sErrDialog->AddChild(sErrLabel.get())`.
    AddLabel,
    /// `sErrDialog->AddChild(sErrButton.get())`.
    AddButton,
    /// `gLobbyFailureDialog = sErrDialog`.
    FailureSet,
    /// `sErrButton = NULL`.
    ButtonDrop,
    /// `sErrOkText = GUIString()`.
    OkTextDrop,
    /// `sErrText = GUIString()`.
    TextDrop,
    /// `sErrLabel = NULL`.
    LabelDrop,
    /// `sErrBackground = NULL`.
    BackgroundDrop,
    /// `sErrDialog = NULL`.
    DialogDrop,
}

/// LobbyGetContainer over `out`.
fn container(out: &dyn Fn(EeWonErrScreenOp) -> isize) -> isize {
    use EeWonErrScreenOp as O;
    if out(O::PrvExists) != 0 {
        return out(O::PrvContainer);
    }
    if out(O::InitFailed) == 0 {
        return 0;
    }
    if out(O::FailureExists) == 0 {
        // the dialog and its parts, in the original's statement order; then its locals' ends, last made first
        let build = [
            O::DialogNew,
            O::DialogNoEscape,
            O::BackgroundNew,
            O::LabelNew,
            O::LabelWrap,
            O::LabelCenter,
            O::LabelFit,
            O::TextNew,
            O::TextAppendError,
            O::LabelSetText,
            O::OkTextNew,
            O::ButtonNew,
            O::ButtonFlags,
            O::ButtonSize,
            O::ButtonFocus,
            O::LayoutBackground,
            O::LayoutLabel,
            O::CenterButton,
            O::LayoutButton,
            O::VerticalNew,
            O::VerticalAdd,
            O::VerticalLayout,
            O::AddBackground,
            O::AddLabel,
            O::AddButton,
            O::FailureSet,
            O::ButtonDrop,
            O::OkTextDrop,
            O::TextDrop,
            O::LabelDrop,
            O::BackgroundDrop,
            O::DialogDrop,
        ];
        for op in build {
            out(op);
        }
    }
    out(O::FailureGet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn run(prv: bool, failed: bool, exists: bool) -> (isize, Vec<EeWonErrScreenOp>) {
        let log = RefCell::new(Vec::new());
        let r = container(&|op| {
            log.borrow_mut().push(op);
            match op {
                EeWonErrScreenOp::PrvExists => prv as isize,
                EeWonErrScreenOp::PrvContainer => 11,
                EeWonErrScreenOp::InitFailed => failed as isize,
                EeWonErrScreenOp::FailureExists => exists as isize,
                EeWonErrScreenOp::FailureGet => 22,
                _ => 0,
            }
        });
        (r, log.into_inner())
    }

    #[test]
    fn the_container_the_dialog_or_nothing() {
        assert_eq!(run(true, true, false).0, 11);
        assert_eq!(run(false, false, false), (0, vec![EeWonErrScreenOp::PrvExists, EeWonErrScreenOp::InitFailed]));
        let (r, log) = run(false, true, true);
        assert_eq!(r, 22);
        assert_eq!(log.len(), 4);
        let (r, log) = run(false, true, false);
        assert_eq!(r, 22);
        assert_eq!(log.len(), 4 + 32);
        assert_eq!(log[3], EeWonErrScreenOp::DialogNew);
        assert_eq!(log[log.len() - 2], EeWonErrScreenOp::DialogDrop);
    }
}
