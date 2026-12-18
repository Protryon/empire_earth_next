# Removing unsafe code from ee_sim

## Scope and acceptance

At `2682e029c3`, the census reports 13 production blocks. That count misses callback signatures, foreign declarations and some tests. The finish line is a Cargo package lint forbidding unsafe code in the library, tests, integration tests and examples. Keep the deterministic replay and save fixtures unchanged. Audit native dependencies separately. A safe simulation crate does not make the native Lua runtime memory-safe.

## Removal order

1. Give the unit class fixture a typed zero value. Require the compiler to verify each field supports zero initialization.
2. Replace the AI's copied address and manual drop with owned player state. Release access before reentrant Lua callbacks, preserve save/load and test replacement and teardown.
3. Borrow arena records from their owners. Publish typed world headers and options, keep standalone scenario writes observable and reject stale publications. Do not expose a safe function that accepts an arbitrary address to dereference.
4. Isolate the vendored Lua 5.5 interface in a runtime crate independent of the game. Keep simulation policy, scripts, bindings, budget decisions and ordering in ee_sim. The runtime owns allocation, callback entry, library loading, stack access, string storage and close. Never expose a raw state constructor. Check callback ownership, allocation failure, nested execution, sorting, script errors and golden replays. Report all remaining native code in this dependency.
5. Enforce the lint and run the full package and downstream checks, release checksums, reload, editor, LAN and live UI checks. Compare the workspace census including the native runtime. Document any difference before pushing the merged rust branch.
