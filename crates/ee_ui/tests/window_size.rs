//! Exercise the live form path without a graphics device or the replay host.
use ee_ui::direct;
use ee_ui::formobj::{ee_ui_form_free, ee_ui_form_new, EeUiFormCall};
use ee_ui::managerobj::{ee_ui_manager_free, ee_ui_manager_new};

#[test]
fn reopening_a_world_form_reads_the_new_client_size() {
    thread_local! {
        static SIZE: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) };
    }
    let (mut manager_token, mut form_token) = (0u8, 0u8);
    let manager_id = std::ptr::from_mut(&mut manager_token).cast();
    let form_id = std::ptr::from_mut(&mut form_token).cast();
    let manager = ee_ui_manager_new(manager_id, None, 2, || SIZE.get());
    let form = ee_ui_form_new(form_id, None, 0, 0, manager_id, 11, false);
    for (width, height) in [(800, 600), (1280, 960)] {
        SIZE.set((width, height));
        direct::form_call(form_id, EeUiFormCall::Open, 0, 0);
        let rect = form.rectangle();
        assert_eq!((rect.left, rect.top), (0., 0.));
        assert_eq!((rect.right, rect.bottom), ((width - 1) as f32, (height - 1) as f32));
        direct::form_call(form_id, EeUiFormCall::Close, 0, 0);
    }
    ee_ui_form_free(&form);
    ee_ui_manager_free(&manager);
}
