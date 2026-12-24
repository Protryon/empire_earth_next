# empire_earth_next: the port from C++ to Rust

This repository began as a fork of `empire_earth` (remote `upstream`), the source reconstruction of *Empire Earth: The
Art of Conquest* in C++. It started from upstream's `fixes-all` branch (the reconstruction plus every original-bug fix).
The port is complete: the game is a Cargo workspace (`crates/`), and `src/` holds only the Windows resource script and
its icon, cursor and bitmap. Behaviour may diverge from the original; the long-term goal is a portable, moddable game.

- How work goes today: [docs/PORTING.md](docs/PORTING.md).
- What is left to improve in the Rust: [docs/idiomatic.md](docs/idiomatic.md) and
  [docs/MODERNIZATION_PLAN.md](docs/MODERNIZATION_PLAN.md).
- Every problem met on the way: [PORT_LEARNINGS.md](PORT_LEARNINGS.md). The files and functions it names are those of the
  day it was written.

## Upstream sync

Upstream is still C++, and nothing of it is built here, so a merge brings no working code: **a fix from upstream is
ported by hand** into the crate that has the class now. Search the crates for the C++ name: most comments keep it.

If upstream is merged all the same, so that its history is in ours:

- Merge, never rebase. Upstream rewrites `fixes-all` on every update (its fix commits are replayed onto its new
  `main`), and this repository's history is never rewritten.
- Every C++ file, header, link table and VC6 build script that upstream changed is deleted here: keep it deleted.
  `python -I tools/port/resurrect_check.py <merge commit>` fails on any that came back.
- Never push to `upstream`.

## How the port went

1. **Compiler swap** (November 2026). The source was made to compile with clang-cl and link with lld-link next to the
   original VC6 build. Both builds were compared game tick by game tick: one-bit float differences (x87 rounding
   points) from the first tick, integer state identical for about 3,000 ticks, then chaotic drift. No logic difference
   appeared inside that window, and the clang build played whole games. The VC6 build was then removed.
2. **Dinkum 2.33 replaced by the MSVC STL and the UCRT.**
3. **The test harness** (`tools/harness/`), ported from the reconstruction project. It read game memory by member name
   from the build's record layouts. The gates now use the fixture that the game itself carries
   ([tools/harness/README.md](tools/harness/README.md)).
4. **One static exe**: every game DLL and the language resources in `EE-AOC.exe`, with the static runtime.
5. **x86_64 only** on Windows (2026-11-05; PORT_LEARNINGS.md "x64 only").
6. **A plain link** without stubs or link tables (2026-11-05). The WON library was built from source as well
   (2026-11-08), ported to Rust, and deleted in December once the Internet, LAN and Direct Connect pages ran on the
   lobby protocol (docs/progress/lan-on-lobby-protocol-plan.md L6).
7. **Self-contained data and settings** (2026-11-05): one loose `Data` folder with open formats only, no `data.ssa`, no
   original installation, no registry; the settings are in `config.yaml` (`crates/ee_base/src/plat_core/config.rs`).
8. **C++ to Rust**, class by class, from November 2026. The last C++ went on 2026-12-04, and
   since 2026-12-07 the build is Cargo's alone.
9. **The simulation as an owned `World`**, without process globals, locks or unsafe code (December 2026;
   docs/progress/sim-no-locks.md).

## Rules that came out of it

- No address markers (owner, 2026-11-15: the port is past the original exe). Functions and globals carry no
  `// FUNCTION:`/`TEMPLATE:`/`SYNTHETIC:`/`ICF-FOLDED:` line, mangled-name note or trailing `// 0x...` address; new
  code adds none.
- There are no compatibility goals with the retail data, saves or multiplayer.
- A name from the C++ in a comment says where the code came from. It need not exist any more.
