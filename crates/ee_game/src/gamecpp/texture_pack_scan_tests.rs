//! The texture pack's ratchet (docs/DATA_FORMATS.md "Texture packs"): every picture the game draws from `textures\`
//! comes from the pack's `textures-4x\` while the pack is on and has it. The loaders that can read a `textures\` file
//! past `texture_files`' decision are listed here, file by file, with why each one is right; a new one (a raw
//! `Data/Textures/` path, a PNG decode, a search-path read, a `textures\` literal handed to the renderer's name cache,
//! a load that turns the pack off) fails this test until it goes through the pack (`theme::texture`,
//! `preferences::pack_texture_png`, the library's `texture_files`) or is added here with its reason. At run
//! time `EE_TEXTURE_PACK_LOG=1` logs the reads that still bypass the pack (`ee_render::renderer::texture_pack_log`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The source patterns of a texture read that can bypass the pack.
const PATTERNS: [&str; 10] = [
    "Data/Textures/",
    "find_texture_in_path(",
    "find_texture_file_in_path(",
    "png_to_texture(",
    "texture_png(",
    "model_texture_file(",
    "pass_texture_file(",
    "use_pack: false",
    "named(\"textures",
    "named_keyed(\"textures",
];

/// (file under `crates/`, pattern, lines with it, why they are right).
const ALLOWED: &[(&str, &str, usize, &str)] = &[
    ("ee_base/src/png.rs", "png_to_texture(", 1, "the decoder itself"),
    (
        "ee_render/src/openformats/find.rs",
        "png_to_texture(",
        2,
        "the search path's decode, under find_texture_in_path; and a mod's texture layer (Layers\\, not textures\\)",
    ),
    ("ee_render/src/openformats/find.rs", "find_texture_in_path(", 1, "find_texture_file_in_path's pixels"),
    (
        "ee_render/src/openformats/find.rs",
        "find_texture_file_in_path(",
        2,
        "the search path: every read is reported to EE_TEXTURE_PACK_LOG",
    ),
    ("ee_render/src/bin/texture_blocks.rs", "png_to_texture(", 1, "compresses a pack's files, draws nothing"),
    (
        "ee_render/src/bin/eemodel_gate.rs",
        "png_to_texture(",
        1,
        "the model gate tool hashes the media files, draws nothing",
    ),
    (
        "ee_fuzz/src/targets/media.rs",
        "png_to_texture(",
        1,
        "a fuzz target decodes the bytes it is given, draws nothing",
    ),
    ("ee_mods/src/media.rs", "png_to_texture(", 1, "a mod's picture is checked when it is imported, draws nothing"),
    (
        "ee_render/src/renderer/textures.rs",
        "Data/Textures/",
        1,
        "the name cache's fallback after its reader missed (reported)",
    ),
    ("ee_render/src/renderer/textures.rs", "png_to_texture(", 1, "the same fallback"),
    (
        "ee_game/src/gamecpp/preferences.rs",
        "texture_png(",
        1,
        "pack_texture_png: the pack's file for the readers outside the manager",
    ),
    ("ee_game/src/gamecpp/preferences.rs", "find_texture_in_path(", 1, "pack_texture_png's read of the pack's file"),
    (
        "ee_game/src/gamecpp/ro_models.rs",
        "find_texture_file_in_path(",
        2,
        "TextureLibrary::load_animated chooses the pack and keeps the frames. model_texture_file reads a chosen file",
    ),
    (
        "ee_game/src/gamecpp/ro_models.rs",
        "texture_png(",
        2,
        "texture_png (model_texture_file's pixels) and the sky fallback",
    ),
    (
        "ee_game/src/gamecpp/ro_models.rs",
        "model_texture_file(",
        3,
        "model_texture_file, its wrapper, and DottedLine (a line pattern outside the pack)",
    ),
    ("ee_game/src/gamecpp/ro_models.rs", "named(\"textures", 1, "DottedLine: not in the pack (a 1-D line pattern)"),
    (
        "ee_game/src/gamecpp/ro_views.rs",
        "pass_texture_file(",
        6,
        "the pack's file when the GE texture was the pack's (decoded_as / te_texture_named)",
    ),
    (
        "ee_game/src/gamecpp/ro_views.rs",
        "texture_png(",
        4,
        "sky_texture_png only as the sky's fallback (reported) and for AreaEffect (not in the pack)",
    ),
    ("ee_game/src/gamecpp/ro_views.rs", "Data/Textures/", 1, "sky_texture_png: the fallback above (reported)"),
    ("ee_game/src/gamecpp/ro_views.rs", "png_to_texture(", 1, "sky_texture_png's decode"),
    (
        "ee_game/src/gamecpp/ro_views.rs",
        "named(\"textures",
        1,
        "AreaEffect's fallback: not in the pack (an exact-pixel grid pattern)",
    ),
    (
        "ee_game/src/gamecpp/texture_layers.rs",
        "find_texture_in_path(",
        1,
        "the file the library loaded the unit's texture from (MadeFrom::file): the pack's when that was the pack's",
    ),
    (
        "ee_game/src/iced_ui/minimap_flare.rs",
        "texture_png(",
        2,
        "the pack's flare first (pack_texture_png), else the original",
    ),
    (
        "ee_game/src/rts/frame.rs",
        "texture_png(",
        1,
        "the pointer: the pack's file first (pack_texture_png), else the original",
    ),
    ("ee_game/src/rts/frame.rs", "find_texture_in_path(", 1, "the pointer's original, after the pack missed"),
    (
        "ee_game/src/iced_ui/theme.rs",
        "Data/Textures/",
        1,
        "theme::texture: the original after the pack's file (resolve_texture_path)",
    ),
    ("ee_game/src/iced_ui/theme.rs", "png_to_texture(", 1, "theme::texture's decode of the resolved file"),
    (
        "ee_game/src/iced_ui/lobby_screens/skin.rs",
        "png_to_texture(",
        1,
        "the WON lobby's own skin pictures (not textures\\)",
    ),
    (
        "ee_game/src/iced_ui/scenario_intro.rs",
        "png_to_texture(",
        1,
        "a scenario's map backdrop (Scenarios\\, not textures\\)",
    ),
];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !matches!(path.file_name().and_then(|n| n.to_str()), Some("tests" | "target" | "snapshots")) {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// A test file (its own file, or the module after `#[cfg(test)] mod ...;`/`{` in the file) is not the game's.
fn is_test_file(name: &str) -> bool {
    name.ends_with("_tests.rs") || name == "tests.rs" || name.starts_with("golden") || name.ends_with("_golden.rs")
}

/// The game's lines of a source file: up to its inline test module, without comment-only lines.
fn game_lines(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]")
            && lines.get(i + 1).is_some_and(|next| next.trim_start().starts_with("mod tests {"))
        {
            break;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        out.push(trimmed);
    }
    out
}

/// (file, pattern) -> the lines with it, in the game's sources of every crate.
fn found() -> BTreeMap<(String, &'static str), Vec<String>> {
    let root = crates_dir();
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    let mut out: BTreeMap<(String, &'static str), Vec<String>> = BTreeMap::new();
    for file in files {
        let rel = file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        if is_test_file(file.file_name().unwrap().to_str().unwrap()) || !rel.contains("/src/") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for line in game_lines(&text) {
            for pattern in PATTERNS {
                if line.contains(pattern) {
                    out.entry((rel.clone(), pattern)).or_default().push(line.to_owned());
                }
            }
        }
    }
    out
}

#[test]
fn every_texture_read_past_the_manager_honours_the_pack_or_is_listed() {
    let found = found();
    let mut problems = Vec::new();
    for ((file, pattern), lines) in &found {
        match ALLOWED.iter().find(|(f, p, _, _)| f == file && p == pattern) {
            None => problems.push(format!("{file}: new `{pattern}` (go through the texture pack, or list it):\n    {}", lines.join("\n    "))),
            Some((_, _, count, _)) if *count != lines.len() => problems.push(format!(
                "{file}: `{pattern}` {} times, {count} listed (go through the texture pack, then fix the count):\n    {}",
                lines.len(),
                lines.join("\n    ")
            )),
            Some(_) => {}
        }
    }
    for (file, pattern, _, _) in ALLOWED {
        if !found.contains_key(&(file.to_string(), *pattern)) {
            problems.push(format!("{file}: `{pattern}` listed but gone: remove it from ALLOWED"));
        }
    }
    assert!(
        problems.is_empty(),
        "texture reads past the pack (docs/DATA_FORMATS.md \"Texture packs\"):\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_scan_sees_a_bypass() {
    let lines = game_lines("fn f() {\n    // Data/Textures/ in a comment\n    std::fs::read(\"Data/Textures/x.png\");\n}\n#[cfg(test)]\nmod tests {\n    Data/Textures/\n}\n");
    let hits: Vec<_> = lines.iter().filter(|l| l.contains(PATTERNS[0])).collect();
    assert_eq!(hits, [&"std::fs::read(\"Data/Textures/x.png\");"]);
    assert!(is_test_file("hud_tests.rs") && is_test_file("tests.rs") && !is_test_file("hud.rs"));
}
