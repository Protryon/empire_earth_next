//! Runs a Mods folder over the game's tables, without the game: what each mod did, and whether the merged tables load.
//!
//!   ee_mods <Mods folder> [--db data/db] [--strings data/lang/en/strings.csv] [--only FOLDER]... [--out DIR]
//!           [--media DIR] [--skip-unsupported]
//!
//! `--only` runs just the named mods (else those that are on), `--out` writes the merged tables,
//! `--media` imports the mods' models, pictures and sounds into a folder, and `--skip-unsupported` goes on past what this game has not yet: for trying a mod's tables, not for play. The exit
//! code is 0 when every mod that should run did and the merged tables load.

use ee_data::content::Content;
use ee_data::generated::specs_gen::TABLES;
use ee_data::rules::Rules;
use ee_mods::{load, strings, Options, Source};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

struct Command {
    mods: PathBuf,
    db: PathBuf,
    strings: PathBuf,
    only: Vec<String>,
    out: Option<PathBuf>,
    media: Option<PathBuf>,
    skip_unsupported: bool,
}

fn command() -> Option<Command> {
    let mut args = std::env::args().skip(1);
    let mut c = Command {
        mods: args.next().filter(|a| !a.starts_with('-'))?.into(),
        db: "data/db".into(),
        strings: "data/lang/en/strings.csv".into(),
        only: Vec::new(),
        out: None,
        media: None,
        skip_unsupported: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--db" => c.db = args.next()?.into(),
            "--strings" => c.strings = args.next()?.into(),
            "--only" => c.only.push(args.next()?),
            "--out" => c.out = Some(args.next()?.into()),
            "--media" => c.media = Some(args.next()?.into()),
            "--skip-unsupported" => c.skip_unsupported = true,
            _ => return None,
        }
    }
    Some(c)
}

/// The strings of a language's strings.csv (`id,text`) by number.
fn game_texts(path: &PathBuf) -> BTreeMap<u32, String> {
    let Some(csv) = fs::read(path).ok().and_then(|text| ee_data::text::parse_csv(&text).ok()) else {
        return BTreeMap::new();
    };
    let text = |cell: &[u8]| String::from_utf8_lossy(cell).into_owned();
    csv.rows.iter().filter_map(|row| Some((text(row.first()?).parse().ok()?, text(row.get(1)?)))).collect()
}

/// Whether the game would load the merged data: every table and every rules document -> the first error.
fn loads(source: &Source) -> Result<(), String> {
    let text = |e: ee_data::text::Failure| String::from_utf8_lossy(&e.text).into_owned();
    let source = source.clone();
    let mut content = Content::new(Box::new(move |name| source(name)));
    for table in TABLES.iter().filter(|t| !t.text_only) {
        content.compile(table).map_err(text)?;
    }
    Rules::default().load(&mut content).map_err(text)
}

fn main() -> ExitCode {
    let Some(c) = command() else {
        eprintln!(
            "usage: ee_mods <Mods folder> [--db DIR] [--strings CSV] [--only FOLDER]... [--out DIR] \
             [--media DIR] [--skip-unsupported]"
        );
        return ExitCode::from(2);
    };
    let db = c.db.clone();
    let base: Source =
        Arc::new(move |name| ["yaml", "csv"].iter().find_map(|ext| fs::read(db.join(format!("{name}.{ext}"))).ok()));
    let texts = game_texts(&c.strings);
    let mut options = Options {
        mods: c.mods.clone(),
        order: Vec::new(),
        language: strings::ENGLISH,
        game_text: Arc::new(move |id| texts.get(&id).cloned()),
        media: c.media.clone(),
        game_ai: c.db.parent().map(|data| data.join("ai")),
        skip_unsupported: c.skip_unsupported,
    };
    if !c.only.is_empty() {
        let folders = ee_mods::manifest::find_mods(&c.mods, &mut Vec::new()).into_iter().map(|m| m.folder);
        options.order = folders.map(|f| (f.clone(), c.only.contains(&f))).collect();
    }
    let loaded = match load(&base, &options) {
        Ok(loaded) => loaded,
        Err(e) => {
            println!("FAIL the mods' tables: {e}");
            return ExitCode::FAILURE;
        }
    };
    for line in &loaded.log {
        println!("{line}");
    }
    for t in &loaded.civilizations.traits {
        let (units, looks) = (t.replacements.len(), t.looks.len());
        println!("trait {} for {}: {units} unit(s) replaced, {looks} look(s)", t.name, t.tags.join(", "));
    }
    for d in &loaded.civilizations.declared {
        println!("civilization {}, computers {:?}:\n{}", d.file, d.computers, String::from_utf8_lossy(&d.text));
    }
    if let Some(out) = &c.out {
        for (name, text) in loaded.texts.iter() {
            let ext = if text.starts_with(b"#eedata") { "csv" } else { "yaml" };
            if let Err(e) = fs::create_dir_all(out).and_then(|()| fs::write(out.join(format!("{name}.{ext}")), text)) {
                eprintln!("{}: {e}", out.display());
                return ExitCode::from(2);
            }
        }
    }
    if let Err(e) = loads(&loaded.source(&base)) {
        println!("FAIL the merged tables do not load: {e}");
        return ExitCode::FAILURE;
    }
    let (ran, left_out) = (loaded.running.len(), loaded.left_out.len());
    println!("{} mod(s) ran, {left_out} did not, {} table(s) written", ran, loaded.texts.len());
    if left_out == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
