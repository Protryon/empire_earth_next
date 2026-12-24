//! `EE_TEXTURE_PACK_LOG`: the texture loads that bypass the texture pack, in the game's log (docs/DATA_FORMATS.md
//! "Texture packs"). While the pack is on, every picture the game draws from `textures\<name>` should come from the
//! pack's `textures-4x\<name>` when the pack has it; a loader that reads the original anyway draws it at a quarter of
//! the pack's detail. The loaders that read `textures\` files outside the texture manager's decision report each read
//! here ([`original`]); with the variable set, a read of an original the pack has is logged as
//!
//! `texture pack: <loader> read textures\<name> although the pack has textures-4x\<name>`
//!
//! `EE_TEXTURE_PACK_LOG=all` also logs every read (`texture pack: <loader> read <file> (pack|original)`). Unset, empty
//! or `0`: nothing is checked (no file is looked for). The pictures the game reads as data (the palettes, the volcano)
//! are never the pack's and never logged. The pack is the one the game set last ([`set_pack`]). Each line is logged
//! once a run.

use std::sync::{Mutex, OnceLock};

use super::texture_files::TexturePack;

/// The environment variable.
pub const VARIABLE: &str = "EE_TEXTURE_PACK_LOG";

/// What the log reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Off,
    /// the reads of an original the pack has
    Bypass,
    /// every read
    All,
}

impl Level {
    /// The variable's value as a level.
    pub fn parse(value: Option<&str>) -> Level {
        match value.map(str::trim) {
            None | Some("") | Some("0") => Level::Off,
            Some(v) if v.eq_ignore_ascii_case("all") || v == "2" => Level::All,
            Some(_) => Level::Bypass,
        }
    }
}

/// The level, read once.
pub fn level() -> Level {
    static LEVEL: OnceLock<Level> = OnceLock::new();
    *LEVEL.get_or_init(|| Level::parse(std::env::var(VARIABLE).ok().as_deref()))
}

static PACK: Mutex<Option<TexturePack>> = Mutex::new(None);

/// The pack the game loads through now (`SetTexturePack`, the settings' resolution).
pub fn set_pack(pack: &TexturePack) {
    *PACK.lock().unwrap_or_else(|e| e.into_inner()) = Some(pack.clone());
}

fn pack() -> Option<TexturePack> {
    PACK.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The log line for a read of `name` by `loader`, None when there is nothing to report: `has(packed)` tells whether
/// the pack's file `packed` (a name as `textures-4x\x`) exists. `from_pack`: `name` is the pack's file.
pub fn line(
    level: Level,
    pack: Option<&TexturePack>,
    loader: &str,
    name: &[u8],
    from_pack: bool,
    has: impl FnOnce(&[u8]) -> bool,
) -> Option<String> {
    let shown = String::from_utf8_lossy(name);
    if level == Level::Off {
        return None;
    }
    if !from_pack {
        if let Some(packed) = pack.and_then(|p| p.enabled_pack_name(name)) {
            if has(&packed) {
                let packed = String::from_utf8_lossy(&packed);
                return Some(format!("texture pack: {loader} read {shown} although the pack has {packed}"));
            }
        }
    }
    (level == Level::All)
        .then(|| format!("texture pack: {loader} read {shown} ({})", if from_pack { "pack" } else { "original" }))
}

/// A loader read the picture `name` (`textures\x`, with or without its extension) from the originals: logged when the
/// pack is on and has it. `has` looks for the pack's file (only called while the log is on).
pub fn original(loader: &str, name: &[u8], has: impl FnOnce(&[u8]) -> bool) {
    let level = level();
    if level == Level::Off {
        return;
    }
    let name = name.strip_suffix(b".png").or_else(|| name.strip_suffix(b".PNG")).unwrap_or(name);
    if let Some(text) = line(level, pack().as_ref(), loader, name, false, has) {
        emit(text);
    }
}

/// A loader read the pack's file `name` (logged at [`Level::All`]).
pub fn packed(loader: &str, name: &[u8]) {
    if level() == Level::All {
        if let Some(text) = line(Level::All, None, loader, name, true, |_| false) {
            emit(text);
        }
    }
}

/// Logs `text` once a run (a texture is read again by each user of its name, a pointer each time it changes).
fn emit(text: String) {
    static SEEN: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
    if SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(text.clone()) {
        crate::renderer::log::log_line(&text);
    }
}

/// Whether the pack's file `packed` (`textures-4x\x`) is under the data root's `Data` folder (as `Data/Textures-4x`
/// or `Data/textures-4x`): the loaders that read files by path, not through the search path.
pub fn pack_file_on_disk(packed: &[u8]) -> bool {
    let Some(split) = packed.iter().position(|&c| c == b'\\' || c == b'/') else { return false };
    let file = String::from_utf8_lossy(&packed[split + 1..]);
    let file = file.strip_suffix(".png").unwrap_or(&file);
    ["Data/Textures-4x", "Data/textures-4x"]
        .iter()
        .any(|dir| ["png", "dds"].iter().any(|kind| std::path::Path::new(&format!("{dir}/{file}.{kind}")).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(on: bool) -> TexturePack {
        let mut p = TexturePack::default();
        p.set(b"textures-4x", 2, 0);
        p.enabled = on;
        p
    }

    #[test]
    fn levels_from_the_variable() {
        assert_eq!(Level::parse(None), Level::Off);
        assert_eq!(Level::parse(Some("")), Level::Off);
        assert_eq!(Level::parse(Some("0")), Level::Off);
        assert_eq!(Level::parse(Some("1")), Level::Bypass);
        assert_eq!(Level::parse(Some("ALL")), Level::All);
    }

    #[test]
    fn an_original_the_pack_has_is_a_bypass() {
        let on = pack(true);
        let line = line(Level::Bypass, Some(&on), "minimap flare", b"textures\\Flare", false, |p| {
            assert_eq!(p, b"textures-4x\\Flare");
            true
        });
        assert_eq!(
            line.as_deref(),
            Some("texture pack: minimap flare read textures\\Flare although the pack has textures-4x\\Flare")
        );
    }

    #[test]
    fn nothing_to_report_without_the_pack_its_file_or_for_data() {
        let (on, off) = (pack(true), pack(false));
        let quiet =
            |pack: Option<&TexturePack>, name: &[u8], has: bool| line(Level::Bypass, pack, "x", name, false, |_| has);
        assert_eq!(quiet(Some(&on), b"textures\\dither", false), None, "a picture the pack does not hold");
        assert_eq!(quiet(Some(&off), b"textures\\Flare", true), None, "the pack off");
        assert_eq!(quiet(None, b"textures\\Flare", true), None, "no pack set");
        assert_eq!(quiet(Some(&on), b"textures\\ColorPalette", true), None, "data, never the pack's");
        assert_eq!(quiet(Some(&on), b"Scenarios\\map", true), None, "outside textures\\");
        assert_eq!(line(Level::Off, Some(&on), "x", b"textures\\Flare", false, |_| true), None);
    }

    #[test]
    fn all_logs_every_read() {
        let on = pack(true);
        let l = line(Level::All, Some(&on), "sky", b"textures\\dither", false, |_| false);
        assert_eq!(l.as_deref(), Some("texture pack: sky read textures\\dither (original)"));
        let l = line(Level::All, Some(&on), "sky", b"textures-4x\\stars", true, |_| unreachable!());
        assert_eq!(l.as_deref(), Some("texture pack: sky read textures-4x\\stars (pack)"));
    }
}
