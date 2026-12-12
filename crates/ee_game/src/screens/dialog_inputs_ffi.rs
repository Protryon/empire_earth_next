//! Construct the toolkit shell with one owned request. The close message takes only its chosen answer.

use crate::screens::dialog::request::Request;
use crate::screens::dialog::Display;
use core::ffi::c_void;

pub(crate) fn show(manager: *mut c_void, kind: u32, request: Request, flag: bool) {
    use crate::screens::shells_dialog::{
        model::{Modal, Model},
        CppDialog, Dialog,
    };
    let display = Display { mode: kind, flag };
    let iced = crate::iced_ui::ScreenId::ModalDialog.is_enabled();
    let shell: Box<dyn crate::screens::shells::Kind> = if iced {
        let mut model = Model::new(request, display, |id| {
            String::from_utf8_lossy(crate::screens::hud_direct::resource_string(id.into()).unwrap_or_default())
                .into_owned()
        });
        model.wrap_message();
        Box::new(Modal(core::cell::RefCell::new(Some(model))))
    } else {
        Box::new(Dialog::new(CppDialog::new(request)))
    };
    // SAFETY: the game's manager is live while it displays a box.
    let dialog = unsafe { crate::screens::ui_make::make_dialog(manager, shell, if iced { 0 } else { 7 }) };
    if iced {
        return crate::screens::ui15a_direct::ui_switch_to_form(dialog);
    }
    crate::screens::shells_ffi::with_kind(dialog, |shell, c| shell.display_dialog(c, display));
}
