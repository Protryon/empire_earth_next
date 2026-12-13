# Removing simulation globals

The target is zero mutable global state in `ee_sim`, including static locks, atomics and thread-local storage. Give persistent game state to the world and temporary buffers to the operation that uses them. Pass those owners explicitly through the call chain. Release any borrow before a callback that can re-enter the simulation.

## Tracking

Run `python3 -I tools/port/sim_globals.py --list` to locate declarations and `python3 -I tools/port/sim_globals.py --ratchet origin/rust` to compare changes. Pull requests check for growth in either mutable or unclassified production storage. The source scan does not expand macros or resolve arbitrary Rust types. Review opaque types, callback registrations and storage hidden behind helpers manually. Tests and examples have a separate count.

Keep tracking indirect access with `python3 -I tools/port/unsafe_census.py --ratchet origin/rust`. Moving state into a world still leaves work wherever the caller looks up the current world. The [world threading plan](world-threading-plan.md) describes how to pass references through callers.

| Checkpoint | Mutable production | TLS | Mutex or indirect mutex | Atomic | Ambiguous | Test and example mutable | Indirect world sites in sim |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Baseline at e9dfe114d | 142 | 95 | 19 | 28 | 1 | 31 | 1,683 |
| 15 at bd27b0bd7 | 107 | 88 | 7 | 12 | 1 | 29 | 1,651 |

## Checkpoint 15

World ownership now covers patrol IDs, sound alternation, AI session data, scenario controls, technology epochs, path waiters, terrain fallback and unit diagnostics. Combat and network messages read simulation facts without the previous StoreHost and UnitOrders dispatch tables. The AI registration still exposes a weak session reference for reentrant callers. It counts as mutable until those paths receive the session explicitly. The effects trait registration remains unclassified.

Linux ran 7,587 tests with eight ignored. Both release configurations built and Windows cross-Clippy passed in both configurations. The live tour, AI game, LAN, editor and campaign reopen passed. The iced tour covered 26 forms and 70 milestones. Editor output matched all 9,358 lines. Seed 2 matched 106 simulation and three effects digests, with four additional simulation digests lacking a reference.
