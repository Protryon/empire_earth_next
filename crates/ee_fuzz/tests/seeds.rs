//! The seeds reach deep: each format's reader accepts at least one of them (a session over seeds that are all
//! refused at the first field would prove little).

use ee_fuzz::seeds;
use ee_models::model_store::SharedFrames;
use ee_sim::astar::graph::{GraphKind, GraphStorage};
use ee_sim::astar::storage::{Storage, StorageKind};
use ee_sim::save_versions::SaveVersion;
use ee_sim::units::world_save::{NativeChunks, NativeHeader, NativeRoster, NativeSeats, NativeStart, NativeTerrain};

fn data(name: &str, seeds: Vec<Vec<u8>>, ok: impl Fn(&[u8]) -> Result<(), String>) -> Option<String> {
    let refused: Vec<String> =
        seeds.iter().enumerate().filter_map(|(i, s)| ok(s).err().map(|e| format!("  seed {i}: {e}"))).collect();
    (!refused.is_empty()).then(|| format!("{name}: {} of {}\n{}\n", refused.len(), seeds.len(), refused.join("\n")))
}

fn text<T>(result: Result<T, ee_data::text::Failure>) -> Result<(), String> {
    result.map(drop).map_err(|e| String::from_utf8_lossy(&e.text).into_owned())
}

#[test]
fn saved_game_seeds_are_whole() {
    let version = |s: &[u8]| if s == seeds::save_start()[0] || s == seeds::save_roster()[0] { 283 } else { 293 };
    let refused: String = [
        data("save_header", seeds::save_header(), |s| NativeHeader::read(&mut &s[..]).map(drop).map_err(Into::into)),
        data("save_start", seeds::save_start(), |s| {
            let mut rest = s;
            NativeStart::read(&mut rest, SaveVersion::minor(version(s)))?;
            if rest.is_empty() {
                Ok(())
            } else {
                Err(format!("{} bytes left", rest.len()))
            }
        }),
        data("save_roster", seeds::save_roster(), |s| {
            let mut rest = s;
            let seats = NativeSeats::read(&mut rest)?;
            NativeRoster::read(&mut rest, SaveVersion::minor(version(s)), seats)?;
            if rest.is_empty() {
                Ok(())
            } else {
                Err(format!("{} bytes left", rest.len()))
            }
        }),
        data("save_terrain", seeds::save_terrain(), |s| {
            let length = u32::from_le_bytes(s[..4].try_into().unwrap()) as usize;
            NativeTerrain::from_suffix(&s[4..4 + length], &s[4 + length..], SaveVersion::CURRENT)
                .map(drop)
                .map_err(Into::into)
        }),
        data("save_regions", seeds::save_regions(), |s| {
            let mut file = ee_base::fs::MemoryBuffer::over(s.to_vec().into(), 1024, true);
            ee_sim::astar::cm_file::load(&mut file).map(drop).map_err(|e| format!("{e:?}"))
        }),
        data("path_storage", seeds::path_storage(), |s| {
            let kinds = [StorageKind::Hashed, StorageKind::Bounded, StorageKind::Terrain];
            kinds.iter().any(|k| Storage::from_bytes(*k, s).is_some()).then_some(()).ok_or("no kind reads it".into())
        }),
        data("graph_storage", seeds::graph_storage(), |s| {
            let kinds = [GraphKind::Hashed, GraphKind::Terrain];
            let read = |k| {
                GraphStorage::from_bytes(k, s, &mut |index| ee_sim::ids::AreaHandle::from_raw(u64::from(index as u32)))
                    .is_some()
            };
            kinds.into_iter().any(read).then_some(()).ok_or("no kind reads it".into())
        }),
        data("save_effects", seeds::save_effects(), |s| {
            ee_sim::World::new().restore_native_effects(s, SaveVersion::CURRENT).map(drop).map_err(Into::into)
        }),
        data("ai_blocks", seeds::ai_blocks(), |s| {
            use ee_sim::ai::{lua_value, next_save, next_value, units_save};
            let read = match s[0] {
                0 => lua_value::decode(&s[1..], &mut 0).is_ok(),
                1 => next_save::decode(&s[1..], next_value::MAX_ORDERS).is_some(),
                _ => units_save::decode(&s[1..], &ee_fuzz::targets::saves::UNITS_LIMITS).is_some(),
            };
            read.then_some(()).ok_or("not read".into())
        }),
        data("input_batches", seeds::input_batches(), |s| {
            use ee_sim::units::tick_driver::offline::{InputTape, RestoredBatch};
            RestoredBatch::restore(s).map(drop).or_else(|_| InputTape::at_save(s, 0).map(drop)).map_err(Into::into)
        }),
        data("match_archive", seeds::match_archive(), |s| {
            ee_fuzz::targets::saves::install_match(s).map_err(Into::into)
        }),
        data("save_file", seeds::save_file(), |s| NativeChunks::read(s).map(drop).map_err(Into::into)),
    ]
    .into_iter()
    .flatten()
    .collect();
    assert!(refused.is_empty(), "{refused}");
}

#[test]
fn model_seeds_are_whole() {
    let read = |s: &[u8]| {
        let model = ee_models::gltf_to_model(s, None, SharedFrames(&[(0, 1)]));
        model.map(drop).map_err(|e| String::from_utf8_lossy(&e.0).into_owned())
    };
    let refused: String =
        [data("gltf", seeds::gltf(), read), data("glb", seeds::glb(), read)].into_iter().flatten().collect();
    assert!(refused.is_empty(), "{refused}");
}

#[test]
fn picture_seeds_are_whole() {
    let refused = data("png", seeds::png(), |s| {
        let texture = ee_base::png::png_to_texture(&[s]);
        texture.map(drop).map_err(|e| format!("{e:?}"))
    });
    assert_eq!(refused, None);
    let refused = data("jpeg", seeds::jpeg(), |s| {
        let pixels = ee_base::jpeg::decode_argb(&mut ee_base::jpeg::SliceInput { data: s, pos: 0 });
        pixels.map(drop).map_err(|e| format!("{e:?}"))
    });
    assert_eq!(refused, None);
}

#[test]
fn table_and_rule_seeds_are_read() {
    use ee_data::generated::specs_gen::TABLES;
    use ee_fuzz::targets::data as targets;
    // epochs is a part of dbtechtree and has no compiled form of its own
    let mut seeds = seeds::db_tables();
    seeds.retain(|s| TABLES[usize::from(s[0])].name != "epochs");
    let tables = data("db_tables", seeds, |s| text(targets::compile(&TABLES[usize::from(s[0])], &s[1..])));
    let rules = data("rules", seeds::rules(), |s| {
        let name = targets::documents().nth(usize::from(s[0])).unwrap();
        text(targets::load(name, &s[1..])).map_err(|e| format!("{name}: {e}"))
    });
    let refused: String = [tables, rules].into_iter().flatten().collect();
    assert!(refused.is_empty(), "{refused}");
}
