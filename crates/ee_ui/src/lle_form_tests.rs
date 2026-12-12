use super::*;
use crate::lle_cpp::Fake;

fn run(fake: &mut Fake, op: Op, abcd: [isize; 4], f: &mut [f32; 4]) -> Option<isize> {
    form_call(fake, &HostArgs::new(0x100, op, abcd, f))
}

#[test]
fn help_string_is_emptied_then_asked() {
    let mut fake = Fake::default();
    fake.answer("control_help_string", &[1]);
    let mut f = [0.0; 4];
    assert_eq!(run(&mut fake, Op::FormHelpGet, [5, 0, 0, 0], &mut f), Some(1));
    assert_eq!(fake.calls(), "form_help_clear()\ncontrol_help_string(5)");
}

#[test]
fn hot_key_events_events_and_mouse_asks_pick_by_b() {
    let mut fake = Fake::default();
    let mut f = [0.0; 4];
    for b in 0..4 {
        run(&mut fake, Op::FormHotKeySetEvent, [7, b, 9, 0], &mut f);
    }
    for b in 0..4 {
        run(&mut fake, Op::FormEventCall, [3, b, 0, 0], &mut f);
    }
    fake.answer("entity_value", &[2]);
    for b in 0..4 {
        run(&mut fake, Op::FormMouseAsk, [4, b, 0, 0], &mut f);
    }
    assert_eq!(
        fake.calls(),
        "hot_key_set_just_pressed(7, 9)\nhot_key_set_pressed(7, 9)\nhot_key_set_just_unpressed(7, 9)\n\
         hot_key_set_double_pressed(7, 9)\nevent_uninitialize(3)\nevent_dereference(3)\nevent_reference(3)\n\
         event_initialize(3)\nentity_value(4)\nentity_just_pressed(4)\nentity_just_unpressed(4)\n\
         entity_just_double_pressed(4)"
    );
}

#[test]
fn keys_and_lock() {
    let mut fake = Fake::default();
    let mut f = [0.25, 0.5, 0.75, 1.0];
    run(&mut fake, Op::FormKeysFetch, [0; 4], &mut f);
    run(&mut fake, Op::FormLockNew, [0; 4], &mut f);
    assert_eq!(
        fake.calls(),
        "form_fetch_tab_key()\nform_fetch_shift_key()\nlock_create(out)\n\
         es_verify(1743, \"TSScheduler::CreateCriticalSection(theLock) == keseOK\")"
    );
    assert_eq!(run(&mut fake, Op::FormCtlType, [0; 4], &mut f), None);
}

fn from_memory(bytes: Vec<u8>) -> Result<Option<DbForm>, i32> {
    use ee_base::fs::{path_obj, spec::FsFileRef, CppFile, EeFsMemFile};
    let data = EeFsMemFile::over(bytes.into_boxed_slice(), 1000, true);
    let mut file = CppFile(path_obj::new_memory_file(Box::into_raw(Box::new(data))));
    let result = hud_layout(&mut file, 11);
    let closed = matches!(file.as_file(), FsFileRef::Mem(m) if !m.state().unwrap().is_open());
    path_obj::delete_found_file_handle(file.0.expose_provenance());
    assert!(closed);
    result
}

#[test]
fn hud_file_closes_even_when_the_count_fails_or_the_id_is_absent() {
    assert!(from_memory(vec![0, 1]).is_err());
    let mut bytes = 2u32.to_le_bytes().to_vec();
    bytes.resize(4 + 2 * RECORD_SIZE, 0);
    assert!(from_memory(bytes.clone()).unwrap().is_none());
    let offset = 4 + RECORD_SIZE + 0xcc;
    bytes[offset..offset + 4].copy_from_slice(&11u32.to_le_bytes());
    assert_eq!(from_memory(bytes).unwrap().unwrap().form_id, 11);
}

#[test]
fn keyboard_passes_answer_ok_without_a_control_but_the_open() {
    let mut fake = Fake::default();
    assert_eq!(pass_to_keyboard(&mut fake, 1, 0, 2, 0, 0), 0);
    assert_eq!(pass_to_keyboard(&mut fake, 1, 3, 0, 0, 0), 9);
    let mut fake = Fake::default();
    fake.answer("form_keyboard_captured", &[5, 5, 5, 5, 5]).answer("control_ime_change", &[4]);
    pass_to_keyboard(&mut fake, 1, 0, 2, 0, 0);
    assert_eq!(pass_to_keyboard(&mut fake, 1, 1, 2, 3, 6), 4);
    pass_to_keyboard(&mut fake, 1, 2, 0, 0, 0);
    pass_to_keyboard(&mut fake, 1, 3, 0, 0, 0);
    pass_to_keyboard(&mut fake, 1, 4, 8, 0, 2);
    assert_eq!(
        fake.calls(),
        "form_keyboard_captured(1)\ncontrol_ime_result(5, 2)\nform_keyboard_captured(1)\ncontrol_ime_change(5, 2, 3, 6)\n\
         form_keyboard_captured(1)\ncontrol_ime_close(5)\nform_keyboard_captured(1)\ncontrol_ime_open(5)\n\
         form_keyboard_captured(1)\ncontrol_translated_key(5, 8, 2)"
    );
}

#[test]
fn packs_are_sixteen_bits_each() {
    assert_eq!(ee_ui_form_pack_keys(1, 2, 0x7fff, 0x10000), (1u64 | 2 << 16 | 0x7fff << 32 | 0xffff << 48) as isize);
    assert_eq!(ee_ui_form_pack_types(0x10001, 2, 3, 4), (1u64 | 2 << 16 | 3 << 32 | 4 << 48) as isize);
    assert_eq!(ee_ui_float_pair_bits(1.0, 2.0), (0x3f80_0000u64 | 0x4000_0000u64 << 32) as isize);
}

#[test]
fn hud_comes_from_the_first_matching_record_and_retains_world_input_geometry() {
    let mut ids = [-1i32, 3, 900, 11, 11].into_iter();
    let data = read_hud(5, 11, |bytes| {
        bytes[0xcc..0xd0].copy_from_slice(&ids.next().unwrap().to_le_bytes());
        bytes[0x64..0x68].copy_from_slice(b"GAME");
        bytes[0xd0..0xd4].copy_from_slice(&326u32.to_le_bytes());
        bytes[0xd4..0xd8].copy_from_slice(&8u32.to_le_bytes());
        bytes[0xdc..0xe0].copy_from_slice(&12.5f32.to_le_bytes());
        bytes[0xe8..0xec].copy_from_slice(&1024u32.to_le_bytes());
        bytes[0xec..0xf0].copy_from_slice(&768u32.to_le_bytes());
        bytes[0x109] = 1;
        bytes[0x10a] = 1;
        ERROR_OK
    })
    .unwrap()
    .unwrap();
    assert_eq!(ids.next(), Some(11));
    assert_eq!(data.form_id, 11);
    assert_eq!(&data.music_file[..4], b"GAME");
    assert_eq!((data.control_count, data.control_group_count), (326, 8));
    assert_eq!((data.designed_width, data.designed_height, data.right_offset), (1024, 768, 12.5));
    assert!(data.use_tool_tips && data.use_exclusive_coords && !data.tabbing_on);
}

#[test]
fn a_failed_hud_read_never_installs_a_partial_record() {
    let mut bytes = 1u32.to_le_bytes().to_vec();
    bytes.resize(4 + RECORD_SIZE - 1, 0);
    bytes[4 + 0xcc] = 11;
    assert!(from_memory(bytes).is_err());
}
