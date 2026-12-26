//! Replay recorded EE-SIM input on a private World, without a game or renderer.
//! cargo run -p ee_sim --example native_match -- Data save-2-1900.ees inputs-2.eeib
#[path = "support/native_catalog.rs"]
mod native_catalog;

use ee_sim::{
    ai::llm::ReplyReplay,
    units::{tick_driver::offline::InputTape, world_save::NativeChunks},
};

// Match EE-SIM's continued trace so ordinary diff tools can compare runs.
fn print_sample(label: &str, sample: &ee_sim::units::world_save::NativeSample, inputs: u32) {
    println!(
        "{label} pt={} tick={} ms={} rng={:08x} oos={:08x} units={}/{:08x} ai={:08x} inputs={inputs}",
        sample.completed, sample.tick, sample.ms, sample.rng, sample.oos, sample.units.0, sample.units.1, sample.ai
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths = std::env::args_os().skip(1).collect::<Vec<_>>();
    #[derive(PartialEq)]
    enum Mode {
        Replay,
        Check,
        Install,
        Resume,
    }
    const USAGE: &str = "usage: native_match DATA_DIRECTORY SAVE INPUT_TAPE [--calamities] [--check-portable|--check-install|--resume-portable]";
    let [root, archive, recording, flags @ ..] = paths.as_slice() else { return Err(USAGE.into()) };
    let mut mode = Mode::Replay;
    let mut casts = None;
    for flag in flags {
        match flag.to_str() {
            Some("--calamities") if casts.is_none() => {
                casts = Some(ee_sim::tech::calamity_cast_world::CastSchedule::loaded_game());
            }
            Some("--check-portable") if mode == Mode::Replay => mode = Mode::Check,
            Some("--check-install") if mode == Mode::Replay => mode = Mode::Install,
            Some("--resume-portable") if mode == Mode::Replay => mode = Mode::Resume,
            _ => return Err(USAGE.into()),
        }
    }
    let chunks = NativeChunks::read(&std::fs::read(archive)?)?;
    let bytes = std::fs::read(recording)?;
    #[cfg(target_os = "emscripten")]
    {
        // The worker mounts the same game text as the desktop standalone replay.
        ee_base::plat_core::sim::set_driver_paths("/", "/config.yaml");
        ee_base::util::strings::initialize_language().map_err(std::io::Error::other)?;
    }
    let db = native_catalog::Catalog::read(std::path::Path::new(root));
    let mut world = db.world();
    db.ai.install(&mut world, chunks.seed);
    let setup = chunks.prepare(world, &db.objects, &db.tech, &db.engines, false)?;
    let mut session = setup.into_session(Default::default())?;
    // The recording counts completed ticks. A scenario can start with a
    // nonzero simulation clock before its first recorded physics tick.
    let loaded = session.sample();
    let mut pt = loaded.completed;
    let mut tape = InputTape::at_save(&bytes, pt)?;
    let mut replies = ReplyReplay::default();
    let mut ct = 0_u64;
    print_sample("LOADED", &loaded, session.processed_inputs());
    while let Some(mut batch) = tape.next_batch_or_end(pt)? {
        let (ticks, steps) =
            session.replay_batch(&mut batch, db.ai.scripts(&db.engines, &mut replies), Default::default())?;
        for step in steps {
            let outcome = step.tick.map_err(|error| format!("PT {pt}: {error:?}"))?;
            if outcome.is_some() {
                pt = pt.checked_add(1).ok_or("physics tick overflow")?;
            } else if ticks != 0 {
                return Err(format!("unexpected stop at PT {pt}").into());
            }
        }
        if ticks != 0 {
            let sample = session.sample();
            if sample.completed != pt {
                return Err(format!("expected PT {pt}, got {}", sample.completed).into());
            }
            if ct == 0 && mode != Mode::Replay {
                if mode != Mode::Check {
                    let bytes = session.portable_checkpoint()?;
                    let mut candidate = db.world();
                    db.ai.install(&mut candidate, chunks.seed);
                    let restored = ee_sim::units::world_save::NativeSession::from_portable(
                        candidate,
                        &bytes,
                        session.transport_counters(),
                    )?;
                    let actual = restored.sample();
                    if actual != sample || restored.processed_inputs() != session.processed_inputs() {
                        print_sample("SOURCE", &sample, session.processed_inputs());
                        print_sample("RESTORED", &actual, restored.processed_inputs());
                        return Err("fresh session differs at the checkpoint".into());
                    }
                    if mode == Mode::Install {
                        println!("INSTALLED pt={pt} bytes={}", bytes.len());
                        return Ok(());
                    }
                    session = restored;
                    if session.portable_checkpoint()? != bytes {
                        return Err(format!("portable resave differs at PT {pt}").into());
                    }
                } else {
                    let size = session
                        .check_portable_checkpoint()
                        .map_err(|e| format!("checkpoint at PT {pt} failed: {e}"))?;
                    println!("CHECKPOINT pt={pt} bytes={size}");
                    return Ok(());
                }
            }
            ct += 1;
            print_sample(&format!("CT {ct}"), &sample, session.processed_inputs());
            if let Some(orders) = casts.as_mut().and_then(|clock| clock.after_tick(sample.ms)) {
                session.cast_calamities(orders);
            }
        }
    }
    if mode != Mode::Replay && ct == 0 {
        return Err("no advancing batch for portable checkpoint".into());
    }
    Ok(())
}
