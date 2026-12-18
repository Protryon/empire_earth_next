# Renderer unsafe audit after batches 26 through 29

The renderer library now declares `#![forbid(unsafe_code)]`. This includes its
unit tests. The scan from [Idiomatic Rust](../idiomatic.md) finds zero explicit
unsafe blocks, zero raw pointer type matches and zero suspect mutable return
lifetimes in `crates/ee_render`. The previous counts including tests were
10, 11 and 8. The lint covers this crate. Platform code, wgpu and other
dependencies have their own safety boundaries.

## How the remaining operations work

- A copyable window, screen or manager shell carries a unique key. Its owner
  retires the entry on teardown. An edit guard pins the object, and Rust ties
  references to that guard. A key cannot be reused after retirement.
  HUD, scenario and activation code read the published dimensions without
  taking an exclusive edit on the window.
- Texture and surface headers track the existing GE reference counts under a
  table lock. The last release checks for a live edit before changing the
  count. It removes the entry and unlocks the table before running the
  destructor, which can release more objects. Explicit releases still need GX.
- The guards reject conflicting edits immediately. Capture handles and drop
  the guard before calling a host that may edit the same texture. Nested
  manager calls reborrow the active manager. The golden replay uses the same
  rule when a mock host calls back into its caller.
- The rasterizer owns both halves directly under its reentrant lock. The
  checked cells still allow activation to enter the other half.
- GX returns a byte offset into locked storage. The pixel data stays behind
  scoped borrows. Some trace and identity tests still compare numeric addresses.
  These values never grant access to storage.
- The presenter gives wgpu a strong reference to the winit window. Win32
  and AppKit create surfaces on the window thread. The surface retains the
  target until it is dropped.

The runtime checks can still expose invalid call sequences as panics.
The table locks protect lookup and retirement. They are released before
callbacks and do not replace GX serialization or the manager's operation lock.
The cost of the new lookups has not been measured on production hardware.

---

# Renderer unsafe audit, batch 24

At the integration of batches 22 through 24, `crates/ee_render/src` contains
nine production unsafe blocks and one test block. Batch 19 had twelve and
one respectively. The count covers explicit blocks. Tests exercise selected
paths and cannot prove lifetime or aliasing assumptions.

## Batches 22 through 24

- **22**. `Gobj::of` resolves a handle in the session library. A successful
  lookup retains the row through queued draws. Reads borrow the record under
  its storage mutex. Tag lists needed after that borrow are copied. Callers
  must avoid re-entering the same storage mutex from a read callback.
- **23**. One initialization publishes both rasterizer halves. A reentrant
  lock serializes callers across threads. Each half has a separate checked
  borrow, allowing GE to call DX7 during activation. Re-entering an edit of
  the same half fails immediately. Operations needing GX acquire GX first.
- **24**. GX lends slices for the duration of locked pixel operations.
  Self-copies use one allocation. Separate source and destination accesses
  cannot produce two mutable borrows of a single buffer.

## Batch 19 changes

Counted headers now own their texture and surface boxes. The final reference
consumes the payload directly, eliminating raw reconstruction of both boxes.
A surface borrow carries a guard tied to its shell. A second mutable borrow
fails immediately. If a copied shell attempts the final release while the guard
is live, the header restores the reference count and panics before freeing any
storage. A test exercises both failures and checks that the later valid release
reaches GX exactly once. Surface copies targeting themselves reuse one borrow.

The screen owner now holds its box throughout startup and teardown. A test
checks that moving the owner preserves the shell address and rasterizer index.
The screen shell remains a raw view, so the owner must still outlive all users.

These changes preserve the existing serialized access requirement. The atomic
count allows references to be transferred across threads. It does not synchronize
payload operations. The texture host still permits re-entry, so its getter uses
a raw pointer to the owned box's contents. The brief borrow of the box does
not guard the resulting reference.

## Batch 15 changes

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

## Remaining sites at batch 24

| File under `crates/ee_render/src` | Blocks | Assumption and follow-up |
| --- | ---: | --- |
| `ge/cppobj.rs` | 6 | Header access and final reclamation assume every live shell has a counted reference behind it. Texture, window, manager and screen getters still require serialized access and live owners. Bind those borrows to the owning operation and separate re-entrant callbacks before removing their pointer access. |
| `ge/rastobj.rs` | 1 | One private pointer refers to the permanent pair. The guard covers the shared reference and both checked cells. Screen, window and surface shells still depend on GX serialization and owner lifetimes. Revisit the pointer when those shells have ownership-aware replacements. |
| `ge/game_hosts.rs` | 1 | The texture manager still has non-owning handles back to its owner and to screens and textures. Destruction consumes the owner after access is stopped. Replace those handles with ownership-aware references before moving this manager across threads as a Rust value. |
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
