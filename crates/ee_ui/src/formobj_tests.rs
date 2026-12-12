use super::*;

#[test]
fn activation_music_distinguishes_keep_stop_and_track_names() {
    let form = EeUiForm::new(Host::new(core::ptr::null_mut(), None), 0, 11, true);
    assert!(form.activation_music().is_empty());
    form.set_activation_music(b"none\0");
    assert_eq!(form.activation_music(), b"none");
    form.set_activation_music("sounds/été.mp3".as_bytes());
    assert_eq!(form.activation_music(), "sounds/été.mp3".as_bytes());
    form.set_activation_music(b"\0unused");
    assert!(form.activation_music().is_empty());
}
