use super::*;
use crate::lle_cpp::Fake;

fn run(fake: &mut Fake, op: Op, abcd: [isize; 4], f: &mut [f32; 4]) -> Option<isize> {
    let args = HostArgs::new(0x100, op, abcd, *f);
    let result = manager_call(fake, &args);
    *f = args.f4();
    result
}

#[test]
fn window_size_packs_two_numbers() {
    let mut fake = Fake::default();
    fake.answer("window_width", &[800]).answer("window_height", &[600]);
    let mut f = [0.0; 4];
    assert_eq!(run(&mut fake, Op::MgrWindowSize, [0; 4], &mut f), Some(800 | 600 << 32));
}

#[test]
fn texture_load_reads_the_screen_then_loads_references_and_sets_the_stages() {
    let mut fake = Fake::default();
    fake.answer("mgr_texture_manager", &[0x77]).answer("mgr_ui_depth", &[16]).answer("texture_load_ui", &[0x99]);
    let mut f = [0.0; 4];
    assert_eq!(run(&mut fake, Op::MgrTextureLoad, [0; 4], &mut f), Some(0x99));
    assert_eq!(
        fake.calls(),
        "mgr_rasterizer_screen(256)\nmgr_texture_manager(256)\nmgr_ui_depth(256)\n\
         texture_load_ui(119, \"textures\\\\UIControls\", 16, true)\ntexture_reference(153)\n\
         texture_stage_alpha(153, 2)\ntexture_stage_color(153, 2)\ntexture_stage_min(153, 1)\n\
         texture_stage_mag(153, 1)\ntexture_stage_mip(153, 1)\ntexture_stage_bias(153, -0.75)\n\
         texture_stage_address(153, 0)"
    );
}

#[test]
fn bitmap_coords_are_the_rectangle_corners() {
    let mut fake = Fake::default();
    let mut f = [0.1, 0.2, 0.3, 0.4];
    assert_eq!(run(&mut fake, Op::MgrBitmapCoords, [7, 0, 0, 0], &mut f), Some(0));
    assert_eq!(fake.calls(), "bitmap_set_opacity(7, 1.0)\nbitmap_set_uvs(7, 0.1, 0.2, 0.3, 0.2, 0.1, 0.4, 0.3, 0.4)");
}

#[test]
fn events_pick_by_b() {
    let mut fake = Fake::default();
    let mut f = [0.0; 4];
    run(&mut fake, Op::FormEventCall, [3, 1, 0, 0], &mut f);
    run(&mut fake, Op::FormEventCall, [3, 0, 0, 0], &mut f);
    assert_eq!(fake.calls(), "event_dereference(3)\nevent_reference(3)");
}

#[test]
fn translated_key_copies_one_character_then_asks_the_form() {
    let mut fake = Fake::default();
    fake.answer("form_translated_key", &[2]);
    let mut f = [0.0; 4];
    assert_eq!(run(&mut fake, Op::MgrTranslatedKey, [5, 6, 3, 0], &mut f), Some(2));
    assert_eq!(fake.calls(), "key_copy(6)\nform_translated_key(5, 3)");
}

#[test]
fn a_failed_lock_is_verified_at_its_line() {
    let mut fake = Fake { lock_handle: 0x30, ..Fake::default() };
    let mut f = [0.0; 4];
    assert_eq!(run(&mut fake, Op::MgrLockNew, [1743, 0, 0, 0], &mut f), Some(0x30));
    assert_eq!(
        fake.calls(),
        "lock_create(out)\nes_verify(1743, \"TSScheduler::CreateCriticalSection(theLock) == keseOK\")"
    );
    let mut fake = Fake { lock_handle: 0x40, ..Fake::default() };
    fake.answer("lock_create", &[1]);
    assert_eq!(run(&mut fake, Op::MgrLockNew, [1, 0, 0, 0], &mut f), Some(0x40));
    assert_eq!(fake.calls(), "lock_create(out)");
}

#[test]
fn other_ops_are_the_cpp_hosts() {
    let mut fake = Fake::default();
    let mut f = [0.0; 4];
    assert_eq!(run(&mut fake, Op::MgrFormCall, [0; 4], &mut f), None);
    assert_eq!(run(&mut fake, Op::BitmapRelease, [0; 4], &mut f), None);
    assert!(fake.log.is_empty());
}

#[test]
fn replay_dimensions_replace_only_the_first_two_values() {
    let mut fake = Fake::default();
    fake.answer("texture_width", &[1024]).answer("texture_height", &[256]);
    let mut values = [0., 0., 3., 4.];
    assert_eq!(run(&mut fake, Op::MgrTextureSize, [7, 0, 0, 0], &mut values), Some(0));
    assert_eq!(values, [1024., 256., 3., 4.]);
}
