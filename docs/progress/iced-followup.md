# iced: follow-up brief (2026-12-07)

The brief for the next agents on the iced UI migration. The spec is
[iced-migration-plan.md](iced-migration-plan.md) (Decisions, Testing "everything is unit tested", Playbook). Its
Status section is out of date (it stops at the main menu): bringing it current is part of this brief. This brief
records the state, the owner's rules and the work left, in order.

## The owner's rules

1. **Near-exact parity (2026-12-07).** Every iced screen matches the original toolkit screen near exactly: the same
   layout, textures, icons, fonts and every function. "A different design" is a failure. Only text rasterization and
   hover states may differ, and every remaining difference is named in the report.
2. **Everything unit tested**, in the same merge: logic (`update` per message, texts over a fake host, layout),
   interaction (`iced_test::Simulator` on `iced_tiny_skia`), snapshot goldens. A missing golden now fails unless
   `EE_ICED_NEW_GOLDENS=1`.
3. 0 unsafe in iced code; idiomatic Rust; no `repr(C)`; no addresses as handles; no new global mutable state; every
   `ui_iced.*` switch stays off by default until its screen passes the parity gate.

**Why parity failed so far:** the gates run with every iced switch off; the snapshot goldens compare iced with
itself; `tools/iced_compare.py` only reports. The iced HUD merged at 16% different, as a placeholder, and was called
"a different design". The parity gate below closes that.

## State on `rust` (after the iced-fix1 round 2 merge)

- 29 screens behind `ui_iced.*` switches, all off by default. Screen changes clear the frame (no leftover screen);
  a screen stack (HUD under dialogs, input to the top); keys, text, IME composition and the clipboard reach a
  focused iced input (HUD hotkeys still reach the game); the built-in serif font in game and tests.
- Fixed in round 2: the scenario editor drawn once (a set of form ids, no pseudo ids); the editor's sub-dialogs pass
  map clicks through; an action batch re-reads the top screen (RAII `UiLock`); one `ScreenSet` bitset instead of 29
  flags; missing goldens fail.
- All-29-switches compare over the tour (round 1, measured while the 3D world was blank, so the gameplay number is
  void): main menu 1.83%, single player 2.52%, random map 3.97%, settings 1.3-4.9%, gameplay 16.18%.
- The iced screens are still skins over live, hidden toolkit forms: they read and write the forms' controls.

## Work left, in order

### 1. The parity gate (first; everything else is measured by it)

- `tools/iced_compare.py`: `--max-diff` (default 2.0%) and a per-milestone override table with a reason column;
  exit non-zero when a milestone is over. Gameplay milestones also require both runs to show the same state (PT,
  selection; the fixture's telemetry / `summary.json` has the data).
- Coverage: the WIP branch `origin/iced-fix1-wip` has an untested `fixture_game.py --exercise iced` that visits the
  single-player shells, campaign screens, load game, scenario picker, random map, the HUD, pause / chat log / chat
  input / diplomacy / save over the HUD, resign to post game, game tools, civ builder and its name dialog, the
  editor's tabs and the campaign editor. Run it, fix it (its event codes, the resign path, the editor tab keys are
  unverified), add a milestone with a unit selected (command grid, portrait), and make every milestone comparable
  under the gate. Splash and the lobbies are not covered.
- Then measure every screen with its switch on, with the 3D world drawn, and list every screen that fails.

### 2. The HUD: rebuild to near-exact parity

The iced HUD (`iced_ui/hud.rs`) is a placeholder: flat text buttons ("Menu", "Dipl", "Tech", "Chat"), a plain
resource text strip, control-group buttons instead of the command panel, a "Minimap" box. It has no command grid, no
portraits, no minimap, no resource icons, no idle-citizen button. The original: a stone top bar with icon buttons
and the epoch plaque; a stone resource bar with icons; a carved-stone bottom panel with the selected unit's
command grid (3 x 3: controls 78-86, plus Cancel UI Mode 244), portraits and shortcuts; the real minimap in a spear
frame.

Recommended approach (from the HUD lane's study): a **data-driven mirror of form 11** (`scott_main_game_form`).
Walk the toolkit's live control list in draw order and draw each visible control with its current texture cut,
rectangle, text, font and colour through `ee_iced` skins; clicks keep going to the toolkit control
(`TriggerControl` / `event_for_control`). That brings the command buttons and their enabled state, the portraits,
the idle-citizen and resource icons over at once, because the toolkit sets them per frame. Check first that the
control state carries the current texture and cut (`ee_ui` `controlobj` / `draw`). Hand-building each panel is
unlikely to reach 2%.
- Sources: `data/db` `dbuiforms.csv` (form 11), `dbuicontrols.csv` (type, rectangles as fractions, textures and
  cuts, fonts, colours, help ids), `dbuiback.csv`, `dbuicontrolevents.csv`; `ee_game/src/screens` `hud*.rs`,
  `hud_ctl`, `command_panel`, `command_units`, `icon_bar`, `main_game*`, `status_box`, `portrait`, `mini_map`;
  `ee_ui` `controlobj`, `buttonobj`, `draw`, `draw2d`, `background`, `status`. Control ids already named in
  `hud.rs`.
- The minimap: draw it the toolkit's way now (its CPU cells, `screens/mini_map*`) behind a seam for the renderer's
  minimap texture (renderer R3.8, [renderer-followup.md](renderer-followup.md)).
- World clicks pass through as today (`takes_mouse`, tested).
- Target: at most 2% at the gameplay milestone with the world drawn, the rest named (text rasterization).

### 3. Every other screen to parity

From the gate's list in step 1: fix each screen that fails, menus first (closest: main menu, single player,
settings, campaign, load / scenario picker, random map), then the in-game dialogs, the civ builder, the editor
family.

### 4. The LAN and WON screens (branch `iced-won`)

- On `rust` (merge of `iced-won` 270913e79): the LAN/WON hosts in `iced_ui/won/`; `ee_won_lobby::lanview` (typed
  LAN reads and actions); the lobby bridge on the screen stack (while the WON lobby is up the stack is its one iced
  screen, or empty while one of the lobby's own modal dialogs is up; a set-once wait filter pumps iced inside the
  lobby's own message loops; lobby actions run outside the UI lock because they can enter those loops); the LAN
  lobby screen on the real LAN logic; `lobbystrings` (lobby texts by the old GUI's ids, en and de tested); LAN texts
  translated; `lan_game.py --config ui_iced.lan_lobby=true` drives both ends through iced (host, join, ready, start,
  60 s of play: PASS on the branch). Fixed on the way: the LAN game list never refreshed; the LAN games tab opened
  staging. Known cosmetic: the "Player Options" heading overlaps the panel's corner ornament.
- On `origin/iced-won-wip` (never run in the game, not merged): translations for `won_staging`, `won_internet`,
  `won_dialogs`, each with a no-literal-English test. They also dropped controls as "invented" (civilization per
  slot, AI difficulty, the population picker, Victory, cheats/record, fake MOTD/news): check every drop against the
  original screen before merging. Found there: Start Game never launched on `won_staging` (no countdown tick was ever
  sent; now `StartCountdown` starts, the countdown is leftover to remove); `lobbystrings::parse` does not join
  `"..."+\` continuation lines (`GettingStartedCtrl.DescText` is cut short); the Internet list header reads
  "Games: 3 ((No Filter))"; the dialogs' connection-state words borrow the nearest ids.
- Left: merge and run the WIP (rebuild; the LAN gate with `ui_iced.lan_lobby=true ui_iced.won_staging=true`;
  `gates.sh`; the rust gate; the ratchet); the WON dialogs as iced dialogs in the stack (the lobby's
  `Op::MessageBox | MessageBoxRows | YesNo` and `RunOpWithStatus*` in `lobbyops.rs`); the Internet screens on the
  real routing/login logic (real failure states, no fake data, no invented protocol); and **parity with the original
  lobby screens** (`ee_won_gui`'s `.cfg` screens): the LAN layout is its own design so far; compare each screen with
  the gate and match it.

### 5. Remaining review items (from the iced review)

- Every screen's button events checked against the toolkit form's `event_for_control` (6 of 28 test files do it).
- Layout tests at 800 x 600 and 1920 x 1080.
- Review the ~70 goldens re-baselined in bulk by 69cc70261 / bc075029a against in-game captures.
- The theme as data with serde; a bad file is an error that names it.
- The sound cache keyed by the sound manager's address: a typed owner instead.
- Remaining global state (theme `OnceLock`s): fold in or document.
- `iced_ui/mod.rs` (3,000+ lines of parallel per-screen enums) into one module per screen behind a trait; poll a
  screen's snapshot only when its form changed.
- A HUD frame-time measurement, toolkit vs iced.
- Docs: the plan's Status (every merge, a screen-to-switch table with test and harness coverage and parity numbers),
  README and `tools/harness/README.md` (`ui_iced`, `iclick`, `itype`, the iced exercise), PORT_LEARNINGS.

### 6. Then: default on, and Phase 3

A screen's switch defaults on only after it passes the gate, its tests, a tour and a macOS menu run. Phase 3 then
moves each screen's state and logic off the hidden toolkit forms into Rust screen models, and deletes `ee_ui`,
`ee_won_gui`, the GUI half of `ee_won_lobby`, the dx7 2D paths, `ttf.rs` and the switches. After that, winit
(MODERNIZATION_PLAN E1/E2).

## Checks before each merge

Both builds (`tools/build_game.py`, normal and `--test-profile`); `tools/rust_build.py gate` with Windows clippy and
rustfmt; the census ratchet against `origin/rust`; `gates.sh` (switches off); the parity gate for every screen the
merge touches, with every PNG looked at; for lobby work, the LAN gate with the iced switches on.

## Pitfalls met

- Windows Python writes CRLF: write bytes or `newline='\n'`.
- The 3D world was not drawn on `rust` from 59b022549 to b74a06659: any gameplay capture from then is void.
- A rebuild during a compare run mixes builds: copy the exe aside.
- iced_wgpu uploads large images on a worker thread and draws nothing until done: preload backgrounds.
- The toolkit redraws menus only when something changed: ask for a redraw when iced screens open or close.
