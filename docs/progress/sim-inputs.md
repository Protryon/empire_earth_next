# Simulation input audit

This audit covers production `ee_sim` through round 51. Recheck with `python3 -I tools/port/sim_globals.py --list`. Replay checks are separate.

## Process state

- The census found **one remaining global service**. The `HOOKS` registration in `world/game_hooks.rs` still provides mutable World access. It remains a dependency for callers that lack a session. The other 15 statics are immutable. Sight offsets for radii 0–32 are checked and generated at compile time in x-then-y order. The ratchet also rejects growth in one-time caches.
- The game supplies the capture writer, raw path events, combat trace options, renderer adapter and published record addresses. A standalone World defaults to disabled recording and no renderer. Global service access is still possible through the registered World. The test-only `test-world` feature also has a thread-local fallback. Run `cargo test -p ee_sim --test standalone_world` separately to exercise the configuration without that feature.
- Eight environment-dependent one-time caches were removed. Game startup supplies AI settings to `ai::Session` before player creation. A standalone world defaults to its manifest and rules. Configure a new session for different scripts, permissions or overrides. The game supplies heap allocation and link diagnostics to each unit arena at creation. These persist across arena drains.
- The game supplies the visual terrain seed to `TerrainField::new`. Live maps retain their wall-clock colour variation. Captures use seed 1 whenever `EE_SIM_CAPTURE` is present, including an empty value. The seed is saved with the terrain. Supply a fixed value when comparing serialized maps or pixels.

The game signals shutdown on its own session before running the teardown callbacks. A second World can keep running. Production code no longer polls the process shutdown flag or asks whether the game is installed. The census checks these calls and direct wall-clock reads separately from mutable storage. It cannot identify every indirect call through other crates.

## Replay boundaries

- Physics uses the session clock and shared random stream. Map generation and Lua have separate seeded generators. Lua fixes its hash seed and default sort order, and removes `math.random`. Pin script and map contents as well as seeds. Custom Lua comparators using string relations still need locale-independent keys.
- AI response arrival is an external input. Keep live LLM transport disabled for deterministic runs unless the harness supplies identical responses at identical ticks. Network latency and reconnect timing are host inputs too. Replay the same ordered commands at the same ticks.
- `ee_game` supplies presentation milliseconds on UI messages, interface updates and physics ticks. Selection changes and last-unit retirement use the latest session sample. Acknowledgements use that same sample for comparing and recording the delay. This can change sound timing within one input interval. Offline sessions default to zero. To compare presentation state, replay those timestamps in the original order. No production reader of `mLastUnitGoneTime` was found. Keep these timestamps out of gameplay decisions and checksums. Media release waits in `units/upgrade_media.rs` use a real sleep.
- The game starts and stops the random map and AI profiling timers. Elapsed time feeds diagnostics. Exclude those durations when comparing runs.
