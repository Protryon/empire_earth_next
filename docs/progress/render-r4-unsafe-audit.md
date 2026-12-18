# Renderer unsafe audit, batch 15

The review covers the renderer at `81aa335bc1` plus the batch 15 effect and window changes.
The count of explicit unsafe blocks under `crates/ee_render/src` fell from 16 to 15 in
production and from 5 to 1 in test files. This is a source review. Tests can check the
paths exercised, but cannot prove the lifetime and aliasing assumptions below.

## Changes

The game window now stays in its original box until shutdown. The game obtains the
shell address through `Box::as_mut_ptr` under the existing owner lock. The former
atomic raw owner and manual reclamation are gone. The screen must still release its
shell before the window is dropped. The unused `EeGeWin` and `EeGeTStage` aliases are gone.

Tests now use typed callbacks that panic if called unexpectedly, instead of casting
one function pointer to unrelated signatures. The effect manager test operates on
its own manager and rejects a lookup through the global callback. The GX readback
test checks the returned address against the pixel allocation and reads its first
byte through a slice. The texture replay owns its manager as a box through the
matching free operation.

## Remaining sites

| File under `crates/ee_render/src` | Blocks | Assumption and follow-up |
| --- | ---: | --- |
| `ge/cppobj.rs` | 9 | The counted header, texture and surface allocations outlive their shells. The final reference destroys each allocation once. A screen can be reclaimed only after its users have released it. The mutable accessors also require serialized callers. Replace the unconstrained lifetimes on shell getters with borrows that cannot escape the owning operation. |
| `ge/rastobj.rs` | 2 | Startup publishes two distinct allocations for the session. Access to each rasterizer must remain exclusive during a call. The atomic pointers only publish the addresses. They do not enforce exclusivity. |
| `ge/game_hosts.rs` | 1 | The texture manager still has non-owning handles back to its owner and to screens and textures. Destruction consumes the owner after access is stopped. Replace those handles with ownership-aware references before moving this manager across threads as a Rust value. |
| `dx7/surfobj.rs` | 1 | A locked GX pixel allocation must remain valid for the reported pitch times height, with a single writable view until unlock. A GX lock guard carrying the slice would remove this conversion. |
| `gfx/effect_reads.rs` | 1 | `Gobj::record` treats a graphic object address as a live record. The returned static lifetime exceeds what the type system can establish. A future change should retain a row from the session's graphic library and keep reads within that borrow. Graphic object addresses are distinct from the graphic effect IDs changed in this batch. |
| `renderer/present.rs` | 1 | The presenter must keep the native window and display alive for the swap surface. AppKit creation runs on the main thread. A safe replacement needs a window owner accepted directly by wgpu. |
| `ge/texobj_tests.rs` | 1 test | The golden trace can issue nested calls into the same manager. The remaining raw borrow relies on that call order. The current interface does not establish exclusive access across re-entry. Split the host callback from the manager edit before replacing that borrow with a checked one. |

## Effect identity and saves

Scenario delivery now carries `GraphicEffectId` from table lookup to presentation.
Projectile admission and linked impacts carry optional IDs until a link resolves,
then the scheduled impact holds a nonzero ID. Offline holders retain the typed row
until their final release. The existing generic effect request and low-level table
accessors still accept numeric handles at their boundaries.

The PRJ1 and PRJ2 sections still store table indices, definition signatures and the
same numeric flight fields. A missing link retains its two sentinel words. Restore
resolves the current table IDs before validating the flight and never writes a
process address to the checkpoint.
