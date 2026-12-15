# Simulation input audit

Scope covers production `ee_sim` at `ff518ddfe`. Recording, capture and the game hook registration are tracked separately. Recheck with `python3 -I tools/port/sim_globals.py --list`. This is a source audit, not a cross-platform replay result.

## Process state

- The census found **zero mutable statics** and 14 immutable tables of functions, schemas, names and kinds. The sole one-time data cache, `units/tile_sight.rs::sight_rings`, builds fixed offsets for radii 0–32 in x-then-y order. It takes no world or host input.
- Eight environment-dependent one-time caches were removed. Game startup supplies AI settings to `ai::Session` before player creation. A standalone world defaults to its manifest and rules. Configure a new session for different scripts, permissions or overrides. The game supplies heap allocation and link diagnostics to each unit arena at creation. These persist across arena drains.
- The game supplies the visual terrain seed to `TerrainField::new`. Live maps retain their wall-clock colour variation. Captures use seed 1 whenever `EE_SIM_CAPTURE` is present, including an empty value. The seed is saved with the terrain. Supply a fixed value when comparing serialized maps or pixels.

## Replay boundaries

- Physics uses the session clock and shared random stream. Map generation and Lua have separate seeded generators. Lua fixes its hash seed and default sort order, and removes `math.random`. Pin script and map contents as well as seeds. Custom Lua comparators using string relations still need locale-independent keys.
- AI response arrival is an external input. Keep live LLM transport disabled for deterministic runs unless the harness supplies identical responses at identical ticks. Network latency and reconnect timing are host inputs too. Replay the same ordered commands at the same ticks.
- `units/group_host.rs` timestamps selection changes for sound acknowledgement throttling. `units/eu_more.rs` writes the real-time last-unit timestamp in `uc_rest`. No production reader of `mLastUnitGoneTime` was found. Keep these timestamps out of gameplay decisions and checksums. Media release waits in `units/upgrade_media.rs` use a real sleep.
- Random map elapsed time in `rmap/object.rs` and AI profiling in `ai/next_schedule.rs` feed diagnostics. Exclude those durations when comparing runs.
