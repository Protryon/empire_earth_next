//! Replay recorded EE-SIM input on a private World, without a game or renderer.
//! cargo run -p ee_sim --example native_match -- Data save-2-1900.ees inputs-2.eeib
#[path = "support/native_catalog.rs"]
mod native_catalog;

use ee_sim::{
    ai::llm::ReplyReplay,
    units::{tick_driver::offline::InputTape, world_save::NativeChunks},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths = std::env::args_os().skip(1).collect::<Vec<_>>();
    let [root, archive, recording] = paths.as_slice() else {
        return Err("usage: native_match DATA_DIRECTORY SAVE INPUT_TAPE".into());
    };
    let chunks = NativeChunks::read(&std::fs::read(archive)?)?;
    let bytes = std::fs::read(recording)?;
    let db = native_catalog::Catalog::read(std::path::Path::new(root));
    let mut world = db.world();
    db.ai.install(&mut world, chunks.seed);
    let setup = chunks.prepare(world, &db.objects, &db.tech, &db.engines, false)?;
    let mut pt = setup.physics_tick();
    let mut tape = InputTape::at_save(&bytes, pt)?;
    let mut session = setup.into_session(Default::default())?;
    let mut replies = ReplyReplay::default();
    println!("LOADED {:?}", session.sample());
    while tape.finish(pt).is_err() {
        let mut batch = tape.next_batch(pt)?;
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
            println!("CT {sample:?} inputs={}", session.processed_inputs());
        }
    }
    Ok(())
}
