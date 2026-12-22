# empire_earth_next: the modern-compiler port

This repository is a fork of `empire_earth` (remote `upstream`), the source reconstruction of *Empire Earth: The Art
of Conquest*. It starts from upstream's `fixes-all` branch (the reconstruction plus every original-bug fix) and builds
the game with a current toolchain. Behaviour may diverge from the original; the long-term goal is a portable game.

## Upstream sync

Upstream rewrites `fixes-all` on every update (its fix commits are replayed onto the new upstream `main`). Take
upstream changes by merging, never by rebasing, so this repository's history is never rewritten:

```
git fetch upstream
git merge upstream/fixes-all
```

Source changes merge normally. The build tooling is this fork's own: upstream's VC6 build files (`tools/build.py`,
`relink.py`, `exe_roundtrip.py`, `implib.py`, `exe_fulllink.py`, `exe_units.py` (deleted here), `rsrc_rebuild.py`, `verify.py`, `ee.py`,
the fetch scripts, `include/dinkum/`) and the exe's link tables (`link/exe/*.tsv`, `names.txt`, every `imports.txt`:
deleted here, keep them deleted) were rewritten or deleted here. When upstream changes one of them, keep this fork's version
(`git checkout --ours <file>`) and port anything relevant by hand. Upstream's matching stand-ins
(`include/LostDebug.h`, `EE_LOST_*`) are deleted here too: resolve new uses by dropping them.
Upstream's sources still carry the original binaries' address markers (`// FUNCTION: EXE 0x...` and kin), which
this fork no longer keeps: after a merge, run `python -I tools/strip_markers.py` and commit what it removes.

## Where the port stands (2026-11-04)

1. **Compiler swap, validated.** The source was made to compile with clang-cl and link with lld-link next to the
   original VC6 build. Both builds were compared game tick by game tick: one-bit float differences (x87 rounding
   points) from the first tick, integer state identical for about 3,000 ticks (RNG to PT 3,066, AI to PT 2,856), then
   chaotic drift. No logic difference appeared inside that window, and the clang build played whole games. The VC6
   build has since been removed.
2. **Dinkum 2.33 replaced by the MSVC STL and the UCRT** (every module at once: STL objects and heap memory cross the
   DLL boundaries). All 846 units compile and all 8 images link with clang-cl, lld-link and the Windows SDK only.
   The game passes the menu/settings tour, plays, and plays AI games to their time cap in the harness.
3. **The test harness is this fork's own** (`tools/harness/`, ported from the reconstruction project): it stages a
   test-profile build and reads game memory by member name from the build's own record layouts.
4. **One static exe** (plan step 1 below, done): every game DLL and the language resources are linked into
   `EE-AOC.exe` with the static runtime; the plug-ins are a static registry. Tour, play and a 2-AI game to the time
   cap pass, also under full page heap.
5. **x86_64 only** (2026-11-05): the exe, wgpu-native and the harness are x86_64; the i686 build is gone
   (PORT_LEARNINGS.md "x64 only").
6. **A plain link** (2026-11-05): every symbol the exe uses is defined in source (member aliases are references to
   the members, the ICF/vtable-slot aliases are bodies); the exe is one lld-link with no stubs and no link tables
   (PORT_LEARNINGS.md "Plain link"). Since 2026-11-08 the WON library is built from upstream's source as well (module
   `won`; PORT_LEARNINGS.md "The WON library from source"), replacing the stand-ins it had. That library, ported
   to Rust (ee_won_net, ee_won_core, ee_won_lobby), was deleted in 2026-12 once the Internet, LAN and Direct
   Connect pages ran on the lobby protocol (docs/progress/lan-on-lobby-protocol-plan.md L6).
7. **Self-contained data and settings** (2026-11-05, branch nossa): the game reads one loose `Data` folder in its own
   directory (`tools/open_data.py`: both retail archives and the original game's loose data merged, db tables as
   text, models glTF, textures PNG; packed as a private bundle), needs neither a `data.ssa` nor the original Empire
   Earth, and keeps its settings in `config.yaml` next to it (no registry, `platform/PlatConfig.h`). PORT_LEARNINGS.md
   "No data.ssa, no original install, no registry".

## Rules of the build

- Compiler flags (`tools/clang_build.py`): x86_64 (SSE2 floating point), MSVC 19.44 compatibility, C++17, `/GS-`,
  `-fno-strict-aliasing -fwrapv`. The last two tame undefined behaviour the code relies on; removing them is planned
  work (`-fno-delete-null-pointer-checks` went once the sanitizer games came back clean) (`tools/clang_ubdiff.py`, `build.py --sanitize-null`; see
  PORT_LEARNINGS.md).
- One image, one plain lld-link: every module's objects (engine and plug-ins first), the image libraries, the
  Windows SDK import libraries (and a one-line .def for DINPUT.dll), the static libraries and runtime. The engine and renderer
  units still declare their classes `dllexport` (clang-cl's vector deleting destructors; PORT_LEARNINGS.md "One
  static exe"), so the exe has an export table. A unit's `// UNIT-FLAGS:` line only adds its defines now.
- `link/` holds only the units' lists (`<module>/units.txt`, link order). The frozen VC6 layout reference
  `tools/harness/vc6_layout.json.gz` serves the harness (VC6 offsets translated by member name).
- Test-only builds (`--test-profile`, `--sanitize-null`) change only staged copies of a few units; `src/` is never
  edited by a build.
- No address markers (owner, 2026-11-15: the port is past the original exe). Functions and globals carry no
  `// FUNCTION:`/`TEMPLATE:`/`SYNTHETIC:`/`ICF-FOLDED:` line, mangled-name note or trailing `// 0x...` address; new
  code adds none. `tools/strip_markers.py` removes them (idempotent; `--check` reports any left). The harness finds
  functions by mangled name in the link map, not by markers.

## Next steps

- The remaining UB flags: `-fwrapv` (`clang_ubdiff.py` + `-fsanitize=signed-integer-overflow` games), then
  `-fno-strict-aliasing`.
- The C++ itself is being ported to Rust: [docs/PORTING.md](docs/PORTING.md). Later work (crate swaps, the save
  format, cross-platform determinism) is in [docs/MODERNIZATION_PLAN.md](docs/MODERNIZATION_PLAN.md).

The plans this file used to hold (x64 only, one static exe, DirectX to wgpu, the cross-platform census, open model
and texture formats) are done; they are in git history (`git log -p -- PORT.md`) and PORT_LEARNINGS.md.
