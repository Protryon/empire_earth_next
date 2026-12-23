//! A mod's models, pictures, sounds and random map scripts: the files of its `Data` folders in the forms the game reads
//! (glTF, PNG), kept in a folder of the game's own that its search path has in front of `Data`.
//!
//! glTF and PNG are the forms for a mod; `.cem`, `.sst` and `.tga`, the original game's, are read for the mods that
//! exist. A model of either form is checked here and becomes one `.glb`.
//!
//! The mod's files are read at every start, and converted again when one of them or the conversion has changed: the
//! folder's `imported.txt` says what is in it.

use crate::manifest::find_file;
use crate::texture::{sst_to_png, tga_to_png};
use ee_base::png::{png_to_texture, Failure};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Goes up when the conversion gives other files.
const CONVERSION: u32 = 1;
const LISTING: &str = "imported.txt";
/// The folders of `Data` a mod may have files in, each with the forms it takes: the best first, for a file that is
/// there in more than one.
const KINDS: [(&str, &[&str]); 5] = [
    ("models", &["glb", "gltf", "cem", BUFFER]),
    ("textures", &["png", "tga", "sst"]),
    ("sounds", &["wav", "mp3"]),
    ("layers", &["png"]),
    (MAPS, &["rmv"]),
];

/// The random maps' scripts, and those that they include from folders below.
pub const MAPS: &str = "random map scripts";

/// A glTF's buffer: not a file of its own, but the mod has changed when it has.
const BUFFER: &str = "bin";

/// The media of one mod.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Media {
    /// The folder that has them, laid out as `Data`.
    pub folder: PathBuf,
    /// The mod's files, by their names in lower case (`models/amb_bear_00.cem`), each with a hash of its bytes.
    pub files: BTreeMap<String, u64>,
    /// Its random maps' scripts, without their extension, as the mod writes them.
    pub maps: Vec<String>,
}

/// What a mod's media may be.
pub struct Rules {
    /// Another player may not run it: its random map scripts are not read.
    pub cosmetic: bool,
    /// The folders of `Data` this game does not read from a mod are passed over.
    pub skip_unsupported: bool,
}

/// FNV-1a, 64 bits.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// What is in `folder`, by name; a folder that cannot be read is empty.
pub(crate) fn entries(folder: &Path) -> Vec<(String, PathBuf)> {
    let found = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<_> = found.filter_map(|e| Some((e.file_name().into_string().ok()?, e.path()))).collect();
    found.sort();
    found
}

/// The `Data` folder of a mod's folder, in any case.
pub(crate) fn data_folder(folder: &Path) -> Option<PathBuf> {
    entries(folder).into_iter().find(|(name, path)| name.eq_ignore_ascii_case("Data") && path.is_dir()).map(|e| e.1)
}

/// A file of a mod: where it is, its name without the extension (`models/amb_bear_00`), the extension, and its bytes.
struct Source {
    path: PathBuf,
    stem: String,
    extension: &'static str,
    /// Its extension's place in its kind's list: the lowest is used.
    rank: usize,
}

/// The files below a folder of `Data`; what the game cannot use is told in `log`.
fn sources(folder: &Path, name: &str, forms: &[&'static str], out: &mut Vec<Source>, log: &mut Vec<String>) {
    for (file, path) in entries(folder) {
        let full = format!("{name}/{}", file.to_lowercase());
        if path.is_dir() {
            sources(&path, &full, forms, out, log);
        } else if let Some((stem, rank)) = full
            .rsplit_once('.')
            .and_then(|(stem, extension)| Some((stem.to_string(), forms.iter().position(|form| *form == extension)?)))
        {
            out.push(Source { path, stem, extension: forms[rank], rank });
        } else {
            log.push(format!("Data/{full}: not a file the game reads"));
        }
    }
}

/// A file in the forms the game reads: each one's name after the stem, and its bytes.
fn convert(source: &Source, data: Vec<u8>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let told = |Failure(why): Failure| String::from_utf8_lossy(&why).into_owned();
    let model = |file: Result<Vec<u8>, Failure>| Ok::<_, String>(vec![(".glb".to_string(), file.map_err(told)?)]);
    Ok(match source.extension {
        BUFFER => Vec::new(),
        "glb" | "gltf" => {
            let mut buffer = |name: &[u8]| {
                let name = std::str::from_utf8(name).ok().filter(|n| n.to_lowercase().ends_with(".bin"))?;
                fs::read(find_file(source.path.parent()?, name)?).ok()
            };
            model(ee_models::cem::gltf_to_glb(&data, &mut buffer))?
        }
        "cem" => model(ee_models::cem::cem_to_glb(&data))?,
        "tga" => vec![(".png".to_string(), tga_to_png(&data)?)],
        "sst" => {
            let name = |i: usize| if i == 0 { ".png".to_string() } else { format!("@{i}.png") };
            sst_to_png(&data)?.into_iter().enumerate().map(|(i, file)| (name(i), file)).collect()
        }
        "png" => {
            png_to_texture(&[&data]).map_err(told)?;
            vec![(".png".to_string(), data)]
        }
        extension => vec![(format!(".{extension}"), data)],
    })
}

/// The random maps among a mod's files: the scripts that are in no folder below.
fn maps(files: &BTreeMap<String, Source>) -> Vec<String> {
    let map = |source: &Source| {
        let name = source.stem.strip_prefix(MAPS)?.strip_prefix('/')?;
        (!name.contains('/')).then(|| source.path.file_stem()?.to_str().map(str::to_string))?
    };
    files.values().filter_map(map).collect()
}

fn write(file: &Path, data: &[u8]) -> Result<(), String> {
    let folder = file.parent().unwrap_or(file);
    let written = fs::create_dir_all(folder).and_then(|()| fs::write(file, data));
    written.map_err(|e| format!("{}: {e}", file.display()))
}

/// Ends each picture's frames (`bear.png`, `bear@1.png`, ...) with an empty one: the game's picture of that name may
/// have more, and they would follow.
fn end_frames(media: &Media) -> Result<(), String> {
    let stems = media.files.keys().filter(|name| name.starts_with("textures/")).filter_map(|n| n.rsplit_once('.'));
    for (stem, _) in stems.filter(|(stem, _)| !stem.contains('@')) {
        let mut frames = (1..).map(|i| media.folder.join(format!("{stem}@{i}.png")));
        if let Some(end) = frames.find(|file| !file.exists()) {
            write(&end, b"")?;
        }
    }
    Ok(())
}

/// Brings the media of a mod's `folders` (its own, then those it uses on top, which win) into `into`. None: it has
/// none.
pub(crate) fn import(
    folders: &[PathBuf],
    into: &Path,
    rules: &Rules,
    log: &mut Vec<String>,
) -> Result<Option<Media>, String> {
    let mut files: BTreeMap<String, Source> = BTreeMap::new();
    for (layer, data) in folders.iter().filter_map(|f| data_folder(f)).enumerate() {
        let mut found = Vec::new();
        for (name, path) in entries(&data) {
            match KINDS.iter().find(|(kind, _)| name.eq_ignore_ascii_case(kind) && path.is_dir()) {
                Some((MAPS, _)) if rules.cosmetic => {
                    log.push(format!("Data/{name}: not read, a cosmetic mod brings no random map"));
                }
                Some((kind, forms)) => sources(&path, kind, forms, &mut found, log),
                None if name.eq_ignore_ascii_case("ai") && path.is_dir() => {} // (`computers` reads it)
                None if path.is_file() => log.push(format!("Data/{name}: not a file the game reads")),
                None if rules.skip_unsupported => log.push(format!("SKIPPED its Data/{name}")),
                None => return Err(format!("its Data/{name}: this game does not read that from a mod yet")),
            }
        }
        let mut best: BTreeMap<String, Source> = BTreeMap::new();
        for source in found {
            // (the folder below keeps the buffer of its glTF)
            let buffer = source.extension == BUFFER;
            let key = if buffer { format!("{}.{BUFFER} {layer}", source.stem) } else { source.stem.clone() };
            if best.get(&key).is_none_or(|b| source.rank < b.rank) {
                best.insert(key, source);
            }
        }
        files.extend(best);
    }
    if files.is_empty() {
        return Ok(None);
    }
    let mut media = Media { folder: into.join("Data"), files: BTreeMap::new(), maps: maps(&files) };
    let mut read = Vec::with_capacity(files.len());
    for source in files.into_values() {
        let data = fs::read(&source.path).map_err(|e| format!("{}: {e}", source.path.display()))?;
        let sum = media.files.entry(format!("{}.{}", source.stem, source.extension)).or_default();
        *sum = sum.rotate_left(1) ^ hash(&data);
        read.push((source, data));
    }
    let mut listing = format!("conversion {CONVERSION}\n");
    for (name, hash) in &media.files {
        listing += &format!("{hash:016x} {name}\n");
    }
    if fs::read_to_string(into.join(LISTING)).is_ok_and(|there| there == listing) {
        return Ok(Some(media));
    }
    if into.exists() {
        fs::remove_dir_all(into).map_err(|e| format!("{}: {e}", into.display()))?;
    }
    let count = read.len();
    for (source, data) in read {
        let converted = convert(&source, data).map_err(|e| format!("{}: {e}", source.path.display()))?;
        for (end, file) in converted {
            write(&media.folder.join(format!("{}{end}", source.stem)), &file)?;
        }
    }
    end_frames(&media)?;
    // (last: a start that was cut short converts again)
    write(&into.join(LISTING), listing.as_bytes())?;
    log.push(format!("{count} media file(s) imported"));
    Ok(Some(media))
}
