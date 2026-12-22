//! The loading screen's lines, the device lists, the campaigns' files and progress and the lobby's names, each made of
//! several of the one-statement calls of [`Cpp`] (`game_cpp.rs`).

use crate::ui_host::game_calls::string;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut as Out};

/// The loading screen's encrypted title and copyright lines.
const TT_TITLE: &[u8] = b"B7B2265DB7B2265D2C11B5F7AC114576B5A95DCC84F90596C4116DB6D6B115C626B327BEB7B274D5";
const TT_COPYRIGHT: &[u8] =
    b"B7B227FDB7B227FD1CC12D1714F15D2EFC610D9EB419BD94242B2506FCD147BEA49B253E24C9BD96AC19859696B327BEB7B25FB5";
/// The engine choices (`ee/EECPEngine.h`) and the lobby's string of the first ("Classic", then "Random").
const TT_ENGINE_CLASSIC: u32 = 0;
const TT_ENGINE_RANDOM: u32 = 1;
const TT_ENGINE_CLASSIC_STRING: u32 = 33170;

/// A decrypted line (`UEDecryptUString` into a `UString`: up to its first 0).
pub(crate) fn decrypted(text: &[u8]) -> Vec<u8> {
    // Loading lines historically display the decoded bytes even when the
    // stored checksum is wrong.
    let (mut out, _) = ee_base::codec::encryption::decrypt_ustring(text);
    if let Some(n) = out.iter().position(|b| *b == 0) {
        out.truncate(n);
    }
    out
}

/// A shim's out text.
pub(crate) fn out_text(f: impl FnOnce(Out)) -> Vec<u8> {
    let mut t = Vec::new();
    f(Out::of(&mut t));
    t
}

/// The names in the shims' list.
fn listed<C: Cpp + ?Sized>(c: &mut C) -> Vec<Vec<u8>> {
    (0..c.tt_list_count()).map(|i| out_text(|o| c.tt_list_item(i, o))).collect()
}

/// The current campaign's scenarios.
pub(crate) fn campaign_scenarios<C: Cpp + ?Sized>(c: &mut C) -> Vec<Vec<u8>> {
    c.tt_cs_scenarios();
    listed(c)
}

/// The scenarios of the current campaign the default user has completed, none when the progress does not load.
pub(crate) fn completed_scenarios<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
    c.tt_list_clear();
    c.tt_cs_progress_new();
    if c.tt_cs_progress_load(sim_world) == 0 {
        c.tt_cs_progress_completed();
    }
    c.tt_cs_progress_delete();
    listed(c)
}

/// The campaign's progress line.
pub(crate) fn campaign_progress<C: Cpp + ?Sized>(c: &mut C, completed: usize, scenarios: usize) -> Vec<u8> {
    c.tt_cs_progress_format();
    c.tt_cs_progress_print(completed as u32, scenarios as u32);
    out_text(|o| c.tt_text_out(o))
}

/// The files of data\Campaigns with the campaign extension.
pub(crate) fn campaign_files<C: Cpp + ?Sized>(c: &mut C) -> Vec<Vec<u8>> {
    c.tt_cf_files_clear();
    c.tt_cf_directory_reset();
    c.tt_cf_path_new();
    c.tt_cf_directory_volume();
    c.tt_cf_directory_campaigns();
    c.tt_cf_path_add();
    c.tt_cf_list_campaigns();
    c.tt_cf_path_dereference();
    (0..c.tt_lines_count()).map(|i| out_text(|o| c.tt_line(i, o))).collect()
}

/// The loading screen's "registered to" line.
pub(crate) fn registered_line() -> Vec<u8> {
    decrypted(TT_TITLE)
}
/// The loading screen's copyright line.
pub(crate) fn copyright_line() -> Vec<u8> {
    decrypted(TT_COPYRIGHT)
}

/// The network adapters' names.
pub(crate) fn network_adapters<C: Cpp + ?Sized>(c: &mut C) -> Vec<Vec<u8>> {
    c.tt_list_clear();
    c.tt_adapters_protocol_clear();
    c.tt_adapters_protocol();
    if c.tt_adapters_has_protocol() {
        c.tt_adapters_enumerate();
    }
    listed(c)
}

/// The audio output devices' names, at most 16.
pub(crate) fn output_devices<C: Cpp + ?Sized>(c: &mut C) -> Vec<Vec<u8>> {
    let count = c.tt_output_devices().min(16);
    (0..count).map(|i| out_text(|o| c.tt_output_device(i, o))).collect()
}

/// A random map generator's shown name.
pub(crate) fn generator_display<C: Cpp + ?Sized>(c: &mut C, index: u32) -> Vec<u8> {
    out_text(|o| c.tt_generator_display(index, o))
}
/// A random map generator's own name, the map type the options keep.
pub(crate) fn generator_name<C: Cpp + ?Sized>(c: &mut C, index: u32) -> Vec<u8> {
    out_text(|o| c.tt_generator_name(index, o))
}

/// An engine choice: the strings Classic and Random, or an AI's manifest name.
pub(crate) fn engine_name<C: Cpp + ?Sized>(c: &mut C, engine: u32) -> Vec<u8> {
    let ai = if engine == TT_ENGINE_CLASSIC { 0 } else { c.tt_engine_ai(engine.into()) };
    if ai != 0 {
        out_text(|o| c.tt_engine_ai_name(ai, o))
    } else {
        string(TT_ENGINE_CLASSIC_STRING + u32::from(engine == TT_ENGINE_RANDOM))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn the_loading_screens_lines_decrypt() {
        let lines = [registered_line(), copyright_line()];
        assert!(lines.iter().all(|line| !line.is_empty() && !line.contains(&0)));
        assert_ne!(lines[0], lines[1]);
    }

    #[test]
    fn loading_text_keeps_later_blocks_and_retains_bytes_on_checksum_failure() {
        use ee_base::codec::encryption::{decrypt_ustring, encrypt_ustring};
        // Each four-byte block stops at NUL, and the next block still contributes.
        let mut line = encrypt_ustring(b"ab\0Xtail", 32);
        assert_eq!(decrypted(&line), b"abtail");
        line.truncate(line.len() - 8);
        assert!(!decrypt_ustring(&line).1);
        assert_eq!(decrypted(&line), b"abtail");
        assert!(decrypted(b"").is_empty());
    }

    #[test]
    fn the_lists_and_the_campaigns_progress() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        f.answer("tt_adapters_has_protocol", &[1]).answer("tt_list_count", &[2]);
        f.text("tt_list_item", b"a").text("tt_list_item", b"bc");
        assert_eq!(network_adapters(&mut f), [b"a".to_vec(), b"bc".to_vec()]);
        assert!(f.calls().contains("tt_adapters_protocol()\ntt_adapters_has_protocol()\ntt_adapters_enumerate()"));
        let mut f = Fake::default();
        f.answer("tt_output_devices", &[20]);
        f.text("tt_output_device", b"Speakers");
        let devices = output_devices(&mut f);
        assert_eq!((devices.len(), devices[0].as_slice()), (16, &b"Speakers"[..]));
        let mut f = Fake::default();
        f.answer("tt_lines_count", &[1]).text("tt_line", b"x.eec");
        assert_eq!(campaign_files(&mut f), [b"x.eec"]);
        let mut f = Fake::default();
        f.answer("tt_cs_progress_load", &[1]);
        assert!(completed_scenarios(&mut f, sim_world).is_empty());
        assert!(!f.calls().contains("tt_cs_progress_completed"));
        let mut f = Fake::default();
        f.answer("tt_list_count", &[2]).text("tt_list_item", b"a").text("tt_list_item", b"bc");
        assert_eq!(campaign_scenarios(&mut f), [b"a".to_vec(), b"bc".to_vec()]);
        campaign_progress(&mut f, 2, 5);
        assert!(f.calls().contains("tt_cs_progress_print(2, 5)\ntt_text_out(out)"));
    }

    #[test]
    fn an_engine_is_its_ai_name_or_the_classic_and_random_strings() {
        let mut f = Fake::default();
        assert_eq!(engine_name(&mut f, 0), string(TT_ENGINE_CLASSIC_STRING));
        assert!(f.log.is_empty());
        assert_eq!(engine_name(&mut f, 1), string(TT_ENGINE_CLASSIC_STRING + 1));
        f.answer("tt_engine_ai", &[0x20]).text("tt_engine_ai_name", b"Bob");
        assert_eq!(engine_name(&mut f, 3), b"Bob");
        assert!(f.calls().contains("tt_engine_ai(3)"));
    }

    #[test]
    fn a_generator_has_a_shown_name_and_its_own() {
        let mut f = Fake::default();
        f.text("tt_generator_display", b"Islands (small)").text("tt_generator_name", b"islands");
        assert_eq!(generator_display(&mut f, 2), b"Islands (small)");
        assert_eq!(generator_name(&mut f, 3), b"islands");
        assert_eq!(f.calls(), "tt_generator_display(2, out)\ntt_generator_name(3, out)");
    }
}
