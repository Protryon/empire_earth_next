# The UI cluster lane (the main game HUD, the menus, the UI events, the LLE UI's hosts)

The lane's state. Each round rewrites this file to the current state; the round's story goes in PORT_LEARNINGS.md
("The UI cluster lane, round 1" .. "round 5", "The UI lane, round 6" .. "round 16").

**Scope (the lane scopes of 2026-11-19).** `src/Empire Earth/User Interface Thread/*` but the editor-only
controls (`EESE*`, `EEUIFSE*`), `EEFOFindNewTargetNearOldTarget.cpp` (the units' lane) and the WON boxes
(`EEUICWonNet*`, `EEWonNetAvailableGameFormManager.cpp`: the WON lanes'); `src/Empire Earth/UI Events` but the WON
events (`EEUIEWonNet*`); `src/Low-Level Engine/User Interface`; `include/lle/UI*`; their `include/ee` headers
(`EEUI*`, `EEScreens*`, `EEUserInterface*`); the shells (`ee/EEUIShell.h`, `EEUIShell.cpp`, ee_game
`screens/shells*.rs`) and the `ee_ui`/`ee_game` screens. From round 11 also `src/Empire Earth/Civilization Builder`
(the builder, the civilization manager and files, the area effects; the brief's).

## The method (rounds 7 to 13): C++ logic in Rust over one-statement C++ shims

- **`game_cpp.rs`** (ee_game screens): the `shims!` macro. One list of `fn name(args) -> ret = symbol;` makes the
  trait `Cpp` (the moved logic is generic over it), its FFI implementation `Ffi` (the `extern "C"` block; absent
  from a test binary) and the recording `Fake` (every call logged as `name(args)`, answers, out numbers and out
  texts from per-shim queues). Argument types: numbers, pointers as `usize`, `EeScreensShimText` (bytes handed in),
  `EeScreensShimOut` (a `Vec<u8>` the C++ appends to through `ee_screens_shim_out`), out numbers. The C++ side's
  helpers: `ee/EEScreensShims.h` (`EEShimText`, `EEShimString`, `EEShimOut`).
- **A shim** (`ee_screenscpp_<name>`) is one C++ statement in the host's own file, no choice: a two-way case is two
  shims and the `if` in Rust; a local the C++ built or wrote is a file static reset by a shim where the local was
  made; an array of members is a member-pointer table (`kMGBoxSlots`, `kMMLines`, `kSBAValues`). A protected member
  a shim needs became public in the class (`EEUIMiniMap`, `EEUICCommandUnits`) or a `using` (the base's
  `CaptureMouse`, `GetMouseLocation`). Pointers cross as the class C++ hands on: a control as `UIControl*`, an
  event as `UIEvent*` (`static_cast` in the shim, never a raw derived pointer).
- **Where the logic plugs in**: a host's Rust adapter asks the `*_calls.rs` module before (or instead of) the C++
  host; a C++ member's body is one forward to an `ee_screens_*` Rust function. When every case of a host is in
  Rust the C++ host goes and the adapter answers 0 for an op that is none of them (round 9: `ee_screenscpp_call`,
  `_text`, `_put_text`, `_main_form`).
- Private members of another lane's class (`EESMMediaStrings`' strings) are read through its public accessors
  (`GetSection`) or a one-statement accessor in the lane's own class (`EEUISCIFormManager::MapFileName`): a free
  shim is no friend.
- **The toolkit's own list (round 10)**: `ee_ui` `lle_cpp.rs` is the same macro for the LLE toolkit (`ee_uicpp_*`
  shims in `src/Low-Level Engine/User Interface`, `EeUiShim*` types, C++ helpers `lle/UIShims.h`), gated
  `not(any(test, feature = "no_cpp"))`. The moved host cases plug in as Rust hosts: the class hands Rust
  `ee_ui_<class>_host` (`lle_host!`), which answers the moved ops ([`HostArgs`]) and passes the rest to the C++
  `HostOp` through one statement (`ee_uicpp_<class>_host`); the goldens build their objects over their own hosts.
- **A shim's callee that is Rust** (the sweep): the shim list entry names the Rust symbol itself (`fn world_pause(..)
  = ee_gamecpp_world_pause;`) and the C++ shim goes; a composition of Rust calls (`EEUISCIFormManager::Get()->X()`)
  is written in Rust.
- **A simulation host** (round 11: `EECivHostCall`, `EECivFileCall`, `EEAEHost::Call`) stays the function pointer
  the simulation's Rust is handed; its body is one statement passing the call to an `ee_screens_*` Rust host whose
  cases call the shims. A class's own op host (`RustOp`) is deleted and its Rust adapter answers the ops first.
- **A class's objects whole** (round 12: the area effects): every member a one-statement forward to an
  `ee_screens_*` export taking the object's address; the Rust reads the object's numbers through the shims' base
  pointers (`static_cast<EeAreaEffectFields*>`) and copies them per call; a host struct the simulation's Rust was
  handed (`EEAEHost`) goes once its caller is Rust (a Rust type implements the simulation's host trait). C++ walkers
  that take functor objects keep one functor class whose `Apply` forwards the pass (`EEAEPassFunctor`).
- The generator and the case cutter were scratch (build/ui8/gen, build/ui9/gen, build/ui11, build/ui12: `gen.py`
  spec lines `name(arg: T) [-> R] | C++ statement` -> the Rust list entry and the `extern "C"` one-liner).

## Round 13 (branches `rust-ui13a` toolkit, `rust-ui13b` game, merged on `rust-ui13`, 2026-11-22)

The theme: the toolkit's and the game's class declarations, which rounds 10-12 could not shrink. Plan:
build/ui13/plan.md (the classes in dependency order, the fields other code reads, the call records, the statics).

| Piece | What moved |
|---|---|
| inline members (both) | about 450 toolkit and 208 game one-statement out-of-line members are inline forwards in their classes; their `.cpp` definitions and the hosts' call helpers they used are gone |
| ee_ui `ids.rs` | the toolkit's enums (UIControl's trigger ids, types, display modes; UIControlsTable's db control types; UIForm's event types; UILayoutType, UITiling, UICheckState) as Rust `#[repr(u32)]` enums, `/// cbindgen:enum-class=false` (cbindgen emits an unscoped `enum X : uint32_t`, the C++ uses them unchanged) |
| ee_ui keys | UIControl's 24 key statics, UIForm's and UIManager's key and mouse statics: one Rust record read through `UIControl::Key(EeUiKey::...)`; the key predicates (`ShiftKeyPressed`...) in Rust |
| ee_ui records | `UILayoutUtility` over `EeUiLayout`; `UIDbDataForms` is the Rust `DbForm` (cbindgen rename; tools/eedata overlay.py and specs.json point at it) |
| UIListBox | the subclass accessors and lines public, `UILBString::GetCopiedGEText` (a host in another file needs no `using`) |
| ee_game `ui_ids.rs` | EEUIManager.h's form ids and control-index enums (Rust constants that duplicated them use them) |
| ee_game `hud_more.rs` | the attribute and status buttons' bodies, EEUserInterface's posts, the main game form's `Load`, `Save`, `SetErrorString` |
| dead code | unused members and forward declarations of the game UI's headers; `EEAreaEffectData` is a typedef of the Rust `EeAreaEffectData` |

The totals are in PORT_LEARNINGS.md "The UI lane, round 13".

## Round 14 (branches `rust-ui14a` toolkit, `rust-ui14b` game, merged on `rust-ui14`, 2026-11-22)

| Piece | What moved |
|---|---|
| ee_ui `lle_hosts.rs`, `lle_hosts_tables.rs`, `lle_hosts_shims.rs` | the toolkit's host switches (UIControl, UIObjHost, UIForm, the backgrounds, the list boxes, the file lists, the hot keys, the font and background tables) as Rust tables over one-statement `EE_UI_CASE`/`EE_UI_VOID` shims (lle/UIShims.h); the toolkit classes' members public |
| toolkit records | the float buffers one `UIF4`; UIControl's construction and its border colours Rust's; the UI database's file names (`DB_NAMES`) Rust's; UIListBox's constructor and destructor inline |
| ee_game `EEUIShellOf<B, D>` | the seven shell classes one template over the toolkit base: every override one statement, BaseCall's common cases once, the kind's extras `D::Extra`; `Make`, `Op` (by address) and the base-call routing in Rust (shells_ffi.rs); `EEShellText` a shell virtual |
| ee_game screens | the settings record's copy (settings_form_ffi.rs over `EeAppSettingsFields`), the question answers and their tables (question_answers_ffi.rs), the message box's Display inputs (dialog_inputs_ffi.rs), the lobby's option setter, the placements' Initialize/Terminate/ClearGhostUnits (placement_ffi.rs), `UpdateCursorKind`, the main form's constructor, the mini map's RustOp (mini_map_calls.rs), the selection box's constructor and destructor |
| call records | the main form's, status box's, improvement button's and UI manager's call records made at the call (a constructor and `Ptr()` on a temporary): every member one forward; the UI manager's and the action queues' hosts one-statement shims |
| static_asserts | the game UI's constant asserts as Rust tests reading the headers (hud_cpp_consts_tests.rs) |
| `EECBUIListBox` | its ten `using` lines gone |

The totals are in PORT_LEARNINGS.md "The UI lane, round 14".

## Round 15 (branches `rust-ui15a` toolkit, `rust-ui15b` game, merged on `rust-ui15`, 2026-11-23)

| Piece | What moved |
|---|---|
| ee_ui `listobj.rs` | the list boxes' lines are the Rust list's: `UIListBox<T>`'s `mData` and `mCopyLineArray` are views (`UILines<T>`: `size()`, `[i]`) of boxed Ts the Rust list owns, made, copied and freed through `UILineOps<T>`; the template host `UIListBoxRust` and the T-dependent line methods are gone; UILBString's draw and type-to-find in Rust |
| ee_ui `slider_change.rs` | `UIESliderChange` whole in Rust (the value texts, the label, the modifier and offset, ProcessEvent); `UIEPolledEvent` deleted (no user) |
| ee_ui hosts | UIForm's and UIManager's bodies of more than one call, the toolkit's remaining host switches and scratch statics, the combo box's C++ host (`UIComboBox::Rust`, `ee_uicpp_combo_host`) in Rust |
| ee_game `scratch.rs` | the game UI files' 154 scratch statics are slots of a Rust-owned table (`EEScratch<T>`, ee/EEScreensShims.h): zeroed memory Rust allocates on first use, the C++ object placement-constructed in it |
| ee_game `hud_fields.rs` | the game UI classes' members as Rust records under the C++ names (a second base): EEUIFMainGame (but `mGroups`, `mStrings`), the improvement button, status bar, mini map, portrait, attribute, status button, select and command units, generic background, unit hack, the SCI form manager's flags; the status box's 50 icons a Rust array (`EEUIFMGIconBitmap` gone) |
| call records | `EEUIFMGFormCall` derives from the Rust `EeScreensFormCallObjects` and keeps its three strings; the upgrade, UI manager and status box call records' pointers Rust records; the cursor's read state `EeScreensCursorRead` |
| ee_game `panel_groups.rs` | the panel groups' texts printed in Rust (`c_printf`: the CRT's `%s/%d/%u` with flags, width and precision), `shown_epoch` |

The totals are in PORT_LEARNINGS.md "The UI lane, round 15".

## Round 17 (the LLE and UI floor lane `lu1`, branch `rust-lleui1`, forks `rust-lleui1-a` (LLE), `rust-lleui1-b` (UI), 2026-11-24)

One lane for the floor of both: include/lle, src/Low-Level Engine, src/Platform/Common, the UI thread, include/ee/EEUI*,
the UI events, src/RTS Engine/Graphics. Lane logic (build/lu1/perfile.py, logic_lines.py's count over those files)
2,162 at fba26cc96 -> 1,572 (-590; target -1,000): the UI half 945 -> 708 (-237), the LLE half 1,217 -> 864 (-353;
docs/progress/lle-shims.md "Round 14"). The story is PORT_LEARNINGS.md "The LLE and UI floor lane, round 1".

| Commit | What | Lane logic |
|---|---|---|
| 23bc3f1b1 | lle/LLEForward.h: one forward list for the LLE and UI headers (168 scattered declarations); no access sections or class friends; `URust<T>` (the owned Rust object) and `URustView` (a view) instead of each class's deleted copy/ctor/dtor | 2,162 -> 1,920 |
| 91047865e (b) | the WON screens' 29 event classes one template by their front-end call; four headers and three units gone | -29 |
| 4c7e1c68a (b) | the game's free UI helpers in Rust (ee_game screens ui_helpers.rs): the string reference, EETranslateString, EEDisplayScenarioIntro, EEPostF9Key | -53 |
| d18522a61 (b) | the toolkit's eight hosts declared by their Rust modules' headers (explicit exports, not `lle_host!`'s macro-made ones cbindgen cannot see) | -8 |
| fcae35047 (b) | the UI units' declarations: two shared globals declared once (ee/EmpireEarth.h), the rectangle's layout one assert, initializer lists, the games box's unread tail | -31 |
| 764602bc0 | the WON events one class holding its call (`EEWonFrontEvent`), made from the event by `ee_won_front_event_call`: the 26 typedefs and FrontNewEvent's switch gone | 1,622 -> 1,596 |
| 0658720d8 | the three WON list boxes' members inline; EEUICWonNetGamesBox.cpp, RoomsBox.cpp, StatBox.cpp deleted | -16 |
| e786ba628 | EEUIFMGStatusBox's five calls inline with their call record in the header | -5 |
| e25c2b9a2 | EEUIManager's keyboard, mouse and editor start inline with `EEUIManagerCall` in the header | -3 |

The LLE half's commits (3f7593ca5, b97ed3c87) are in lle-shims.md. The two forks' pass-1 work was merged on
1400c5d29 with origin/rust bbb0654d2 (batch 24); pass 2 was the lead's alone (no fork could be started: the session's
agent limit).

## What is left after round 17 (the UI half, 708)

EEFOFindNewTargetNearOldTarget.cpp 135 (the units lane's file in this directory); EEUIShell.h 42 and EEUIShell.cpp 10
(as round 16); EEUIFScenarioEditor.h 42 (the editor form's members and the scenario editor's shared externs, read by
37 units of the editor lane); EEUIFMainGame.h 24 and .cpp 12 (`mStrings`, `EEUIFMGFormCall`); the three WON list
boxes' line structs and members (UIListBox<T> templates over C++ strings: a Rust record cannot hold a UWideString's
destructor); EEUIFSETerrain.h 17, UIListBox.h 16, UIObjHost.h 16 (UIF4), EEScreens.cpp 14; the status button's four
members (they need EEUIFMainGame complete: ButtonCall), the main group's constructor (it news the status box).

## Round 15 (LLE/UI round 2, fork B: the UI toolkit; branch `rust-lleui2-b`, 2026-11-25)

The measure is total C++ lines (`tools/port_metrics.py`). The toolkit (src/Low-Level Engine/User Interface,
include/lle/UI*.h): **-909 C++ lines, -20 compiled files** against a102c738e (95,507 / 275; logic -1, shim -104;
classes unchanged). Behaviour: none intended (oracle seeds 2-7 identical; a harness tour with `EE_DIRECT_CHECK` found
every control record by its C++ pointer, 78,691 lookups, none missing).

| Commit | What | cpp_lines |
|---|---|---|
| bbd4fa7b8 | UICheckBox.cpp and UIRadioButton.cpp deleted: they compiled to nothing (includes and a comment their headers carry) | -102 (-2 files) |
| 6cb005e72 | the 18 other units one, `User Interface.cpp`: each a section under its unit's own comment (a reference elsewhere to UIForm.cpp's host or UIButton.cpp's shims names its section), one include list of 40 headers found by trial compiles (the units had 610 include lines); the three `LLE_UI*_CPP` switches gone with the units; `tools/harness/layout_gen.py` dumps the one unit (every class its two units saw, checked) | -668 (-18 files) |
| eef347435 | the controls' and forms' polls (`TMPoll`, whose only member is ee_base's `EeTimePoll`) made, run and freed in Rust (lle_hosts.rs `polls`), and the hot keys' static 50 ms poll | -47 |
| 042eb1a06 | lle_cpp.rs's `shims!` takes a `rust:` part, calls that were one statement on another crate's Rust object (the fake logs them alike, so the goldens stay): the input entities, the shared key slots and the key predicates, Num Lock, the texts' colours (`own`) | -29 |
| 8011fedfc | the tables' ops on the locks (ee_base sections), the clock, the form's Tab, Shift and wheel, the clipboard and the texts' setters (lle_hosts.rs `own`); the UI lock's creation | -23 |
| 43f231d39 | a control's own members (border thickness, type and opacity, index, always-dirty, the button-down flags, a form slot's) read and written in its record, which direct.rs finds by the C++ control (lle_hosts.rs `fields`) | -16 |
| 702a53cf6 | UIButtonState.h (one include of rust/ui/ids.h) gone; UIEMouseWheelScroll and UITiledBackground, included only by the toolkit's unit, in it | -24 |

Lessons: the include lists were most of what was left (610 of 2,100 lines in 21 units): with the classes whole in
Rust, the units are their host shims, and one unit needs one list. A shim of one call on another crate's Rust object
(`TMPoll`, `ISEntity`, `TSCriticalSection`, `GEText`: each a C++ class over one Rust record or pointer) is a Rust call
of that crate's C ABI; the host tables' `x` entries and `shims!`'s `rust:` part take it without changing what a
golden sees (the objects still make the op).

What is left: the shims that call a C++ virtual (the controls', forms', backgrounds' and events' overridable members:
the game's classes override them), the constructors (`new UIButton`, `new GEText(font)`, `new GERhombus`: the C++
object is the host owner the Rust object calls back), the `gISKeyboard`/`gISMouse` lookups (C++ globals of the
input system, fork A's), the strings and string vectors (`UWideString` has a vtable: its record is not at the
object's address), the fonts (a `GEFont` is a `UReferenceCounter`), and the non-virtual members of forms and
managers that Rust could call through direct.rs (`GetManager()->GetScreen()` chains: next).

### Pass 2 (branch `rust-lleui2-d`, from rust-lleui2 61544a7d6 with origin/rust batch 29)

**-462 C++ lines** against 61544a7d6 (87,963 -> 87,501; compiled files unchanged, 251; logic unchanged, shim -381;
classes unchanged; extern_c +5: the harness's six EETestUI* are Rust's now, the 200 removed shims were `EE_UI_CASE`
macros the metric does not count). Behaviour: none intended (oracle seeds 2-7 identical after the background fix
below; a fixture tour, RESULT PASS, with `EE_DIRECT_CHECK`: 1,488,000 lookups by C++ pointer, none missing).

| Commit | What | cpp_lines |
|---|---|---|
| a122d23cf | ee_ui lle_chains.rs: the ~200 host ops whose shim was a chain of non-virtual C++ forwarders (`theForm->GetManager()->GetScreen()`, `ctl->GetForm()->GetTabStop()`, a control's, background's, hot key's or table's member, a scroll bar's slider, the database loaders' statics) make the forwarders' inward calls themselves; direct.rs finds each Rust object by the C++ pointer (new kinds: ScrollBar, Table, HotKey; the hot key's constructors hand Rust the C++ object). The forwarders nothing calls any more and the members no C++ ever called went with them | -311 |
| 3311121dd | the combo box's parts (PartOf's rectangle and border, the edit box's text, UIControl's CopyData/SetRectangle/SetLocation, the base rectangle); the harness's EETestUI* in direct.rs (the unit keeps the `/include:` pragmas); the macros the moved shims used; 21 more members no C++ calls | -81 |
| 9ee87014c | the controls table's setters whose C++ member is a non-virtual forwarder (lle_hosts.rs SET takes a shim or a Rust op), the combo box's list queries, the file lists' selections, the radio button's checked state and bitmaps, the label's fit; five ChangeWidth members no C++ calls | -59 |
| 773698328 | SetupText's texts (the list box's `mText` keeps its shim), the combo box's label and edit texts, the graph text's colour and transparency | -11 |
| 1a2932dd6 | bgobj.rs: a background is registered for direct.rs before its constructor's calls out: its `BgAdd` (now Rust: `AddBackground` of the registry's `UIBackground*`) ran before the registration and handed the form NULL, which the first form Open dereferenced (EE-SIM faulted in `ee_uicpp_form_bg_open` on every seed) | 0 |

Lessons: an op that finds its object through direct.rs needs the object registered before the first call out that
can reach it, and a constructor's own calls out come before `made()`'s registration (the form's and manager's
`new` make none; the background's `init` adds itself to its form; the control's record and the hot key are
registered first). The sim oracle opens the forms, so a NULL from the registry shows there; the lookup check
(`EE_DIRECT_CHECK`) names the op. A virtual stays a shim when any class overrides it (`GetType`: the check, radio and
tri-state boxes; `UnCheck`: the editor's tabs).

What is left (the unit is 1,037 lines): the virtuals (the controls', forms', backgrounds', events' and the manager's
overridable members), the constructors and deletes of C++ objects (controls, texts, rhombi, lines, strings, hot keys,
events, the wheel event), the GE objects' calls (bitmaps, textures, the rasterizer's windows and blending, GEText's
font and string, the rhombi: fork A's), the string table and the C++ strings (`UWideString`, `std::vector`), the file
system's calls (`FSFileSpec`, `FSPath`, the file lists' searches), the sound manager's, `gISKeyboard`/`gISMouse` and
the list box's members over its C++ line views (`mData`, `mCopyLineArray`, `mText`).

### The lead: the game's UI units (branch `rust-lleui2`, 2026-11-26)

The game's UI layer gets pass 1's toolkit treatment: with the controls' logic in Rust, its units are host shims under
long include lists (676 include lines in the UI thread's 20 units), and one unit needs one list.

| Commit | What | cpp_lines |
|---|---|---|
| 645e4e7bc | the UI thread's 18 original units (0x254911..0x27aa0b) and the port's two hosts (EEUIRustControl.cpp, EEUIShell.cpp) one, `EEUserInterface.cpp`: each a section under its comment, one include list of 115 headers (each dropped only when the unit compiled without it and without a warning: build/lleui2 inc_trim.py); two identical file-static `C()` helpers one; EEFOFindNewTargetNearOldTarget.cpp (the units lane's) stays its own unit | -378 (-19 files) |
| 617ecd086 | the UI events' two original units (EEUIEScenarioIntroEvents.cpp, EEUIEWonNetArenaGameEvents.cpp) sections of `EEScreens.cpp`; `ee/EEWonFrontHost.inl` stays below the arena section's statics it reads; EEScreenEvent.cpp stays a leaf | -74 (-2 files) |

The round (fork A, fork B, the two pass-2 forks and the lead), against origin/rust 47e9ad712 (batch 29, merged into the
round): **-2,337 C++ lines, -39 compiled files** (88,934 / 269 -> 86,597 / 230); logic -41, shim -1,007; classes -9.
Merged with batch 30 (126ab1513, whose changes to five UI thread units went into their sections; the unit keeps
EEMiniMap.h, which batch 30 had dropped from EEUserInterface.cpp alone): -2,336 and -39 against it (87,771 / 253 ->
85,435 / 214).

## Round 16 (branches `rust-ui16a` toolkit then civilization builder and UI thread, `rust-ui16b` game UI then HUD, two passes each, merged on `rust-ui16`, 2026-11-23)

The collapse phase: classes deleted, not only bodies moved. Lane classes 115 -> 96 (+2 outside the lane).

| Piece | What moved |
|---|---|
| ee_ui table host | UIControlsTableHost's Make/Text/Set/Op switches as Rust tables over one-statement shims; SetupGEText Rust's |
| ee_ui buttons | UIScalableButton, UIDualButton, UIScrollButton folded into UIButton (dispatch on the Rust record, `Virt*` calls); their headers deleted |
| toolkit skeletons | UIControl's lookups inline, DrawPolygons/MouseLButtonDoublePressed/GetBgOpacity Rust's; a dozen ctors and dtors inline; UICDatabase, UIEventData, UWSNoCaseAlphaSort, UIScrollBarRust gone; the forward declarations one list (lle/UIObjHost.h) |
| ee_game panel groups | EEUIFMGGroup, EEUIFMGGRust deleted; `mMainGroup` plus five Rust kinds by `mCurrentGroup` |
| ee_game `cpp_events.rs` | EEUIECancel, EEUIELoadUnit, EEUIEMGHotKeyStatusButton, EEUIEProcessTimerExpired, EEUIEndCinematicModeEvent as EEScreenEvent codes; EEUIECLEFormManager and EEChatLogEntry gone (the chat line `EeScreensChatEntry`) |
| ee_game placements | EEUIBuildWall/EEUIBuildGate typedefs of the Rust records; EESEUIBuildWall/Gate deleted (cross-lane: EESEUnit, EESimEditor) |
| host switches | the unit hack's, cursor's, UI events', select control's (`select_units_ops.rs`) and improvement button's (`upgrade_ops.rs`) switches as one-statement shims the Rust hosts call |
| HUD constructors | seven HUD classes' constructors inline forwards with their records filled in the initializers; access toggles gone |
| UI thread prototypes | six callees named in Rust by the shim list; three declarations in their callees' own headers; two externs read through their owners |

The totals are in PORT_LEARNINGS.md "The UI lane, round 16".

## What is left (the lane's part)

Lane logic 628 (from 973 at round 15's end), 385 of it in headers. The biggest: EEUIShell.h (44: the shells' Make
cannot move into a shared template constructor, the kind would be built before the derived shell's virtuals exist) and
EEUIShell.cpp (10); lle/UIObjHost.h's forward-declaration list and UIF4 (42); EECBCivilizationFiles' context and
directory code (25); EEUIFMainGame's `mStrings` and `EEUIFMGFormCall` (24 + 12); EEAreaEffect's predicate structs and
Dump (23); UIListBox.h's op switch and UILBNoSort (17, EEUIShell.cpp uses it); UIShims.h's hand-written host
declarations (15, cbindgen cannot see macro-made functions); EEUIManager.h, EEUserInterface.h, EEScreens.cpp's media and
lobby-rule helpers; the status box's call record, the status button's declarations, the command units' and main
group's constructors; the WON glue prototypes (EEIsLobbyOpen, EESetQuitFlag, EELobbyShutdown: WON-lane C++).
- Left on purpose (as rounds 7-15): the printfs of a resource format (`EEAreaEffect::Dump`), qualified base-class
  calls, the collectors' predicates (C++ templates).

## Checks

- Per piece: the build `--sim` 0/0; the moved modules' unit tests (`cargo test -p ee_game --lib screens::`).
- At the round's end: both builds and the test profile 0/0, the oracle seeds 2-3 per simulation commit, `rust_build.py header` and the Rust gate, the oracle
  seeds 2-7, the twelve capture profiles at seeds 2-3, the plain saveload and the matrix with `--expect`,
  scenario_check, sim_editor and `--civbuilder`, the tours (`--exercise tour`, `editor` with its campaign editor
  step, `random-game --box-select --orders --seed 7`) with their captures against the base build's, `bash
  tools/gates.sh`. The LLE toolkit's moves are exercised by every tour (the menus are its forms).

## Round 16 (LLE/UI round 3: branch `rust-lleui3`, forks `rust-lleui3-a` (the LLE), `rust-lleui3-b` (the toolkit and the screens), 2026-11-26)

The measure is total C++ lines (`tools/port_metrics.py`). The round: **-537 C++ lines, -8 compiled files** (79,339 /
249 at origin/rust 38bb1e104 with round 2's -2,336 included -> 76,469 / 202 is -2,870 / -47; the round's own share
is fork A -97 / -8 files and fork B -173 in pass 1, then fork A -23, fork B -187 and the lead -57 after the batch 31
merge, 79d919d95 -> c0892ac68: -267). Classes 682 (unchanged after the merge), extern_c -72, rust_hdrs 367 unchanged.
The LLE's half is in lle-shims.md ("LLE/UI round 3"). Behaviour: none intended (oracle seeds 2-7 identical).

| Commit | What | cpp_lines |
|---|---|---|
| f1cc139f1 (B) | the toolkit's input calls straight to ee_base (key slots, the forms' and hot keys' entities, modifier states, the manager's update polls); ee_base `system_keyboard()`/`system_mouse()` | -28 |
| c9faade3d (B) | a census of every toolkit virtual's overrides (src, include, tests): virtuals with one body made Rust ops in lle_chains.rs (SetDisplayMode, ReleaseCapturedMouse, DrawBorder, RelayoutBackground, FireEvents, the label's scroll checks, the list's Home/End, the combo's Open/CloseListBox, the bitmap and tiled backgrounds' draws) | -50 |
| 241a4fef9 (B) | UIControl virtuals only toolkit classes override dispatched in Rust by the control's kind (`direct::is`): HideControl, the IME members, ChangeFont, MouseWheelTurned gone from the base and every override | -44 |
| 8d5727b4a (B) | the GERhombus, GELine and GEText a toolkit object owns made and freed in Rust (lle_hosts.rs `ge`) | -34 |
| 0e834c92f (B) | UIMultiByte.h, UIEntity.h, UITextureBackground.h folded into their includers | -17 |
| 44c1ca811 (B2) | 80 toolkit-chain shims of EEScreens.cpp and EECivilizationBuilder.cpp answered in Rust (screens scr_direct.rs; `Kind::FileList` in direct.rs) | -145 |
| ae3fcc667, f7eac150a (B2) | UIForm's four IME virtuals gone, UIManager's IME/UpdateUI non-virtual or gone, UIControl's two IME members dispatched by kind; forwarders no C++ calls any more | -42 |
| c0892ac68 (lead) | EEUserInterface.cpp: 22 chain shims made through ee_ui::direct, 36 shims of the game classes' Rust records read in place at the offset `ee_screenscpp_rec_offset` gives (screens uit_direct.rs) | -57 |

Lessons: a game class's Rust record is its second base, at an offset only C++ knows; one C++ table of
`static_cast` offsets (`ee_screenscpp_rec_offset`) lets Rust read every member of nine classes in place, instead of
one shim per member. A virtual is a Rust op once a census shows no override outside the toolkit; overrides inside it
are dispatched by the control's kind (`direct::is`, which writes no check line).

What is left: the shims that reach a game override or a game class's state that is not Rust's (ChangeSelectionIndex,
the backgrounds' Open/Load, EEUIFMainGame's and the civ builder's list fields), `dynamic_cast` checks the kinds cannot
tell apart (list vs combo), UIBitmap (no registry kind), shims making a C++ UWideString/UString in place, `new
GEBitmap` into a record's pointer, and the game-state shims (gWorld, players, units) that are not toolkit chains.

## Round 17 (LLE/UI round 4: branch `rust-lleui4`, forks `rust-lleui4-a` (UI thread records), `-b` (dead Rust exports), `-c` (screens records), `-d` (call records, round trips, UI class members into records), `-e` (shims over Rust's controls and GE objects), 2026-11-27)

- The data records pass, phase 1: EEUserInterface.cpp's 112 and EEScreens.cpp's 67 field-only shims over Rust records read in Rust (uit_direct.rs, scr_rec.rs); `ee_screenscpp_rec_offset` has 20 rows (SciForm 18, ShellSlots 19).
- Phase 2 for five classes: EEUIFMainGame's wall and gate placements, EEUICPortrait's unit (`mUnitID`), EEUIShellControl's slots (`EeScreensShellSlots`), EEUIBGenericBackground's tint, EEUISCIFormManager's open files.
- 41 more record and class-view reads, 14 round trips (C++ shims that only called Rust), 220 shims answered through `ee_ui::direct`, ee_render's `cppobj` and gViewport's storage (obj_direct.rs).
- 114 dead Rust exports and two generated headers deleted (529 more wait in files other lanes change).
- Measure: -717 C++ lines for the round (shim -722), no files; against origin/rust 9d7c720d7: 74,869 / 199 -> 73,616 / 191.
- Left: ~1,770 shims, nearly all over game state, C++ strings in place, `new`/`delete`, reference-counted C++ objects, ambiguous `dynamic_cast`s, the rasterizer's draws (the store gate), EEScratch values and other lanes' classes' members; EEFOFindNewTargetNearOldTarget.cpp's 25 unit-host field cases and RTSGraphics' two empty modes wait for rust-headers4 / rust-playertech4; the NE's message ops, the store gate's surfaces and the toolkit's constructors were not started.

## Round 18 (LLE/UI round 5: branch `rust-lleui5`, forks `rust-lleui5-a` (store gate surfaces), `-b` (toolkit makers, kind tags), `-d` (string shims), `-e` (RTS units), 2026-11-28)

- UString and UWideString are handles: one pointer to a Rust-owned record, every member a Rust call (ee_base ustring handle.rs; commits a8bacc452, 9606ac3e5).
- 81 string-only shims and host cases in Rust (str_direct.rs, cppobj owned, ee_ui); 28 surface host cases (the store gate on Rust surfaces); 18 toolkit constructors, 6 kind tests.
- Units gone: Input System.cpp, RTSMousePointer.cpp, RTSMiniMap.cpp; tests/input/is_system_golden.cpp retired (159 test lines).
- Measure: -363 C++ lines, -3 files for the round; against origin/rust 73a5c9141: 71,523 / 177 -> 70,442 / 174.
- Left: the other RTS units, Sound Engine.cpp, string shims over std::vector and %g sprintf, the NE message ops, EEFOFindNewTargetNearOldTarget's host cases, dead exports.

## Round 19 (LLE/UI round 6: branch `rust-lleui6`, forks `rust-lleui6-a` (unit utilities' record cases), `-b` (Graphics Thread host units), 2026-11-28)

- Units gone (12): EERenderCapture, EEROUserInterface, EEROTerrain, EEMouse, EEOrbital, EEROGroundShadows, EEScreenEvent, Sound Engine, EEGraphics, EEROUnits, EEUnitPicker, EEEffectHost.
- 87 + 28 + 15 unit-utility host cases in Rust (uu_cases.rs), 30 Graphics Thread host cases; EERenderObject.cpp holds the Graphics Thread's C++ remainder.
- Measure: -445 C++ lines, -12 files before batch 34; after merging it (game core 20 folded the same Graphics Thread units), against origin/rust 318d77d04: 65,787 / 94 -> 65,537 / 91 (-250, -3).
- Left: the strings step, NEMessage/Network Engine (NEMessage virtuals), File System.cpp, EEFOFindNewTargetNearOldTarget's C++ calls, EERenderObject.cpp, Graphics Engine.cpp, User Interface.cpp.

## Round 20 (LLE/UI round 7: branch `rust-lleui7`, forks `rust-lleui7-a` (File System), `-b` (strings), 2026-11-29)

- First: round 6 merged with units 17 and scenario 1 (a98f83d28, staged as round 6), then game core 21 (2f3270ff9, staged as 438017f15) and WON GUI 46.
- Units gone (3): File System.cpp (fork A: the C++ files read and written by their kind, FSFile's mKind; the startup strings Rust-owned; the sound and mixer file calls in ee_base), NEMessage.cpp and Network Engine.cpp (the messages Rust objects by kind, ee_game lle nemsg.rs; NEMRecord's members read in place, its inputs a Rust list; the C++ kept to five registered lambdas, kNECppCalls).
- Strings step, part (fork B): the screens' three file lists and the campaign editor's lines Rust lists, four language-string prints formatted in Rust (str_direct.rs c_print).
- Measure: -402 C++ lines, -3 files (fork A -68/-1 staged with 2f3270ff9; against origin/rust 4b8d3fef7: 63,555 / 76 -> 63,221 / 74, -334 / -2).
- Left: the strings step's rest (the vector lists behind other lanes' APIs; the record a Rust buffer once UFormat's vsprintf goes), the Graphics Thread fold (EEGraphics.cpp), Graphics Engine.cpp, User Interface.cpp, EEUserInterface.cpp, EEScreens.cpp, EEFOFindNewTargetNearOldTarget.cpp's C++ calls; the C++ message classes keep their vtables (game core's EEMessage family); the lane's class families.

## Round 21 (LLE/UI round 8: branch `rust-lleui8`, fork `rust-lleui8-a` (the UI control families), 2026-11-29)

- First: origin/rust 7a92a3ff6 (WON lobby/net 44) merged; then c1490ead0 (game core 22, player/tech 8, scenario 3) and, before the report, 47576781c (units 18, WON GUI 48).
- Gates on the tip: both builds 0/0, headers current, rust gate, gates.sh, oracle 2-7 identical, captures oracle/late/app/units PASS, saveload matrix PASS, scenario_check 28/28, sim_editor (re-baselined: two RTTI names) and --civbuilder, won_host_coverage, wontest, nettest, the editor and random-game (box select, orders) tours, harness self test.
- The class families (common.md "Class families"):
  - RTSGraphics -> EEGraphics: **folded**. One class with no virtuals (ee/EEGraphics.h); its only base is the record EeRtsGraphicsFields (rts graphics.rs: RTSGraphics' members, then EEGraphics' mMessageQueueDone and mLockMode, and the render objects' list as kinds). The six overridden slots are direct Rust calls (gamecpp graphics.rs -> rts graphics.rs); EEGraphicsOp's member cases (lock mode, queue-done event, posts, the base calls) are record reads and ee_base ts calls. RTSGraphics.h and RTSGraphics.cpp are gone (Main and the GraphicsCpp shims are EEGraphics.cpp's; the harness's frame cap names `?Main@EEGraphics@@SAKPEAX@Z`). -529 C++ lines with the render objects.
  - RTSRenderObject's passes (EERenderObject and EEROEffects, EEROTerrain, EEROGroundShadows, EEROUnits, EEROWater, EEROUserInterface): **deleted**, a kind list (rts render_objects.rs: each pass a match on (kind, slot) over gamecpp's bodies; the terrain's grid mode and the UI's manager its state). The six render object globals (gU56534C..gU565360) are gone; the screens' and the editor's graphics posts are Rust (screens gfx_direct.rs, editor_sefmx.rs `record`), their 17 C++ shims and 5 host cases gone.
  - EEMedia (EEGraphicObject, EESoundObject, EEMusicObject, EEGraphicEffect): **devirtualized**. mMediaKind sits in the vtable pointer's slot (pointer-sized: every later base keeps its offset); EEMedia::LoadMedia/UnloadMedia are preload_media.rs ee_media_load, a match on it (a sound's Rust, the others the C++ bodies EEDataPreLoading.cpp registers). EESoundObject and EEGraphicObject lost their vtables. +15 lines.
  - EEUIRustControl (8): **devirtualized**, 2 classes deleted (fork A: a kind, an override mask and a Rust match, hud_ctl_ffi.rs ee_screens_rc_virtual; EESEUICCommandUnits and EESEUICTriggerSelectUnits are kinds of their bases). -49 lines.
  - EEUIBUpgrade (3): **devirtualized** (fork A: upgrade_ffi.rs ee_screens_upk_virtual). +13 lines.
  - UIListBox (6) and EEUIShell (12): not this round (UIListBox<T> is a template over the line type, its base virtuals are called qualified by the WON and editor hosts, and lle cannot reach ee_game without a registration).
- Twenty one-statement ee_screenscpp_* shims over Rust exports answered in Rust (screens cpp_direct.rs). -20 lines.
- Measure: against origin/rust 47576781c, 60,016 / 56 -> 59,446 / 55 C++ lines / files (-570 / -1), classes 632 -> 621; code -289, shim -228, logic -61; extern_c +3, unsafe +34. Ten headers and one unit deleted.
- Left: UIListBox, EEUIShell, the easy lle families (UMemoryPool, USingleton: their vtables are in other lanes' records), Graphics Engine.cpp, EEScreens.cpp, User Interface.cpp, EEUserInterface.cpp's other host cases, the Rust-only `extern "C"` exports the deleted classes left (gamecpp's ro_* and gfx_* now plain functions; more in screens).

## Round 22 (LLE/UI round 9: branch `rust-lleui9`, forks `rust-lleui9-a` (EEUIShell), `rust-lleui9-b` (the list shells' host cases), 2026-11-29)

- First: origin/rust 47576781c was already in round 8's tip; before the report 05cc76fd6 (player/tech 8: the builder's
  list's constructor inline, which now passes its kind) merged (88208be47).
- Gates: both builds 0/0 (and --sim), headers current, rust gate PASS (the round's tip and the merged tip), oracle 2-7
  identical (both), captures oracle/late/app/units PASS, saveload matrix PASS, scenario_check 28/28, sim_editor and
  --civbuilder (both tips), won_host_coverage, wontest, nettest; on the merged tip the editor and random-game (box
  select, orders) tours, gates.sh GATES PASS and the harness self test.
- The class families (common.md "Class families"; census rows before -> after in the round's report):
  - UMemoryPool: **devirtualized** (its only virtual was the destructor; its users hold it by value).
  - USingleton (with EECalamityManager): **devirtualized**. The singleton's destructor is plain (the one instance is
    deleted as a T); EECalamityManager's two unoverridden virtuals went, EEPhysics calls their Rust bodies
    (ee_gamecpp_calamity_dump_all, _checksum_all) directly.
  - UIListBox (6, with UILBString, EECBUIListBox, EEUIShellList): **devirtualized**. A list box is of a kind
    (ee_ui listobj.rs EeUiListKind, set through the base constructor's defaulted argument) and its once-virtual
    members are one Rust entry, `ee_ui_list_virtual` (EeUiListSlot: CopyData, DrawPolygons, DrawTextA,
    UpdateTranslatedKey, GetTabable, TabbedTo, AppendStringArray, ChangeSelectionIndex, DeleteLine, ButtonUp): the
    plain and string lists' bodies in ee_ui, the game's kinds through one function ee_game registers in
    `ee_rust_init` (screens list_kinds.rs). UIListBox's own slots (AppendLine .. ProcessUp) are plain; the Rust list
    answers the ops UIListBoxRust<T>::Op answered (deleted: the list's host is ee_ui_list_host). The subclasses
    keep constructors, destructors and members only. The base calls the kinds make are the Rust list's (the WON
    host's BaseCopyData, the editor's four setnx base cases answered in Rust). golden_listobj.txt lost the virtual
    round trips (185 flattened). UIListBox<T> still fills UIControl's slots (the toolkit's vtable).
  - EEUIShell (12): **devirtualized** (fork A). EEUIShell's own slots (BaseCall, SelfCall, Keyboard, Text, the
    destructor) are a base tag (mBase) and EEUIShellAs, which casts a control shell to its class; Keyboard is its
    host case. The shells still fill their toolkit bases' slots (UIControl's, UIButton's, UIForm's...).
- The list shells' host cases (EE_SCREENS_SH_LIST_*, SCROLL_CAPTURED) and the builder's as-list cast are Rust's
  (shells_ffi.rs list_member, scr_direct.rs cbh_as_list over `direct::list_kind`); EEUIShellList::View is gone.
- UIForm.h and UIManager.h lost three getters no caller named.
- Measure: against origin/rust 05cc76fd6, 58,686 / 53 -> 58,626 / 53 C++ lines / files (-60), classes 621 -> 620;
  code -50, shim -57, logic +7; extern_c +2, unsafe +13. The census: polymorphic classes 296 -> 274, hierarchies
  96 -> 91; EEUIShell, UIListBox, EECBUIListBox, USingleton and UMemoryPool no longer listed.
- Left: the lle toolkit's own vtables (UIControl, UIForm and the LLE_API classes: the census cannot see them),
  Graphics Engine.cpp, EEScreens.cpp (571 one-statement shims), User Interface.cpp, EEUserInterface.cpp's other host
  cases.

## Round 23 (LLE/UI round 10: branch `rust-lleui10`, forks `rust-lleui10-a` (EEScreens.cpp shims), `-b` (Graphics Engine.cpp), `-c` (UIManager, UIBackground, UIForm), `-d` (UIEntity, more shims), 2026-11-30)

- First: origin/rust 8b586e88d (round 9) merged; then e4fa5c071 (player/tech 9: EEScreens.cpp's server shims edited on both sides) and, before the report, 445548351 (WON lobby/net 45, clean).
- Gates on the merged tip: both builds 0/0 (and --sim), headers current, rust gate PASS, oracle 2-7 identical, captures oracle/late/app/units PASS, saveload matrix PASS, scenario_check 28/28, sim_editor and --civbuilder PASS, won_host_coverage, wontest and nettest (0 failures), harness self test, the editor and random-game (box select, orders) tours, gates.sh GATES PASS (tour, AI game, LAN game).
- The class families (census rows before -> after: UIManager 2 cls / 12 virt / 193 lines, UIBackground 7/23/117 and UIForm 4/32/421 -> not listed; UIEntity 41/250/1227 -> 41/232/1232, virtuals 32 -> 19, overridden 22 -> 19):
  - UIManager + EEUIManager: **folded** (fork C). One class `UIManager` with no vtable, EEUIManager's fields its base and its five game members plain; `EEUIManager` is a typedef. `gUIManager`'s mangled name is now `?gUIManager@@3PEAVUIManager@@EA` (globals.rs and four harness scripts follow).
  - UIBackground (7): **devirtualized** (fork C). A kind in the Rust record, one match (`bgobj.rs Bg::virt`) for Open, Load, Draw, Unload and the destructor's work; the game's two kinds through `list_kinds.rs bg_virt`, registered in `ee_rust_init`. UIFullBackground (its own root) too.
  - UIForm (4): **devirtualized** (fork C). A form kind (plain, main game, scenario editor, shell form); its 15 virtuals and the destructor dispatch through `ee_ui_form_virtual` / `ee_ui_form_base`, the game kinds through `list_kinds.rs form_virt`; the main game form's slots are Rust (fork D, `main_game_slot`), the scenario editor's and the shells' still one C++ host (`ee_screenscpp_form_kind`). The form casts and typeids are kind checks.
  - UIEntity (41): **started** (fork D). A control kind (`EeUiControlFields.mControlKind`, a u8 in the record's tail padding; `UIControl::GetKind`, `IsA`); 13 members no longer virtual (Check, UnCheck, ChangeSelection, ChangeRange, ProcessEnterKey ask the game's match `list_kinds.rs control_virt`; GetType, SetRectangle, SetDirty by kind); `EEUIShell::Of` and `EEUIShellAs` by kind (no dynamic_cast, no mBase). Twenty User Interface.cpp shims went with them.
- Lines: EEScreens.cpp 1,191 -> about 970 (fork A: 173 shims answered in Rust, screens es_direct.rs); Graphics Engine.cpp **deleted** (fork B: half of it went, the hosts that still `new`/`Dereference` the GE classes moved into User Interface.cpp); the rhombus host cases SH_SELECTED_COLOR and SH_SELECTED_OPACITY are Rust (shells_ffi.rs selected_background, EE-SIM too).
- Measure: against origin/rust 445548351, 56,688 / 44 -> 56,165 / 43 C++ lines / files (-523 / -1), classes 607 -> 605; code -306, shim -420, logic +114; extern_c +11, unsafe +106, layout -5.
- Left: UIEntity's 19 overridden virtuals (ButtonDown/Up, CopyData, DrawPolygons, DrawTextA, GetHelpString, GetTabable, the mouse slots, SetLocation, TabbedFrom/To, UpdateKeyboard, UpdateTranslatedKey, the destructors); the scenario editor's and shells' form host; EEScreens.cpp's 398 shims over real C++ (fork A's survey: file and path virtuals, scratch slots of C++ types, new/delete, EECampaign members); the GE hosts in User Interface.cpp (they wait on the UReferenceCounter family). For game core: EETestFixture.cpp's control casts can use `UIControl::IsA(EeUiControlKind::...)` / `GetKind()`, its form casts `UIForm::GetKind()`.

## Round 24 (LLE/UI round 11: branch `rust-lleui11`, forks `rust-lleui11-u` (UIEntity's virtuals), `-s` (EEScreens.cpp shims), `-d` (UIEntity's destructors, the form host), `-i` (User Interface.cpp shims, UIEvent), 2026-12-01)

- Base: rust-lleui10 7238b16c3 (origin/rust 836ee51c8 already in); before the report origin/rust 172fac7e2 merged (06fcbb2dc: game core 24 deleted EEMessage.cpp, whose one event case went to Empire Earth.cpp's; EEScreens.cpp, User Interface.cpp, game_cpp.rs, scr_direct.rs edited on both sides; EECivilizationBuilder.cpp LF on both sides over a CRLF base, merged with `git merge-file`). resurrect_check PASS on every merge.
- Families (census rows before -> after):
  - UIEntity (41 cls / 232 virt / 1,232 lines, 19 overridden) -> **not listed: devirtualized**. Fork U1: the 19 overridden members (ButtonDown/Up, CopyData, DrawPolygons, DrawTextA, GetHelpString, GetTabable, the seven mouse slots, SetLocation, TabbedTo/From, UpdateKeyboard, UpdateTranslatedKey) are plain UIControl members calling one Rust match (`ee_ui ctlslots.rs ee_ui_control_slot`: the kind's chain up to its base; the game's kinds `ee_game screens/ctl_slots.rs`, the shells' base and self calls `shell_base` / `shell_self`); a base call is `BaseSlot(kind, slot)`. Fork D: the destructors by kind (`ctlslots.rs drop_kinds`, the game's `ctl_slots.rs drop`), UIControl's class `operator delete`; the members that needed a C++ destructor moved into Rust (UIStatusBar's rhombi, UILBString's texts, the mini map's lines, the command units' action, the WON boxes' texts through the front's destruct calls); every control dynamic_cast is a kind check (`UIAs<T>`), the sim driver names controls by `EeUiControlKind::class_name`.
  - UIForm: `ee_screenscpp_form_kind` **gone** (fork D): the scenario editor form's slots (`editor_slot`, a form -> Rust object registry) and the shell forms' slots, base and self calls (`list_kinds.rs shell_form_*`) are Rust.
  - UReferenceCounter 53 / 27 / 829 -> 46 / 16 / 687 (fork I; game core 24's merge took more): UIEvent's ProcessEvent is a kind match (`EeUiEventFields.mEventKind` and `mEventArgs`, `ee_ui_event_process`, the game's kinds `screens/cpp_events.rs`); its seven subclasses (UIEMouseWheelScroll, UIESliderChange, EEScreenEvent, EESEERust, EEUIEWonNetEvent, EELobbyGameDoneEvent, EESimEditorDone) are kinds; UIESliderChange.h and EEUIEWonNetEvent.h deleted. The family stays listed for UReferenceCounter's virtual destructor.
- Lines: EEScreens.cpp 966 -> 725 (fork S: 113 one-statement shims answered in Rust: control members, the display device list (EEDisplayDevices.h gone), hot-key and WON game-info scratch, the campaign form manager's members, the read views, the chat log, the screens' game messages); User Interface.cpp 1,147 -> 1,005 (fork U1: 45 virtual hosts; fork I: 38 list/combo/table setter shims inlined at the Rust call site).
- Measure: against origin/rust 172fac7e2, 50,933 / 37 -> 49,841 / 37 C++ lines / files (**-1,092**), classes 559 -> 548; code -803, shim -715, logic -88; extern_c -1, rust_hdrs +1, unsafe +141, layout +3.
- Gates on 06fcbb2dc: both builds 0/0 (and --sim), headers current, rust gate PASS, oracle 2-7 identical, captures oracle/late/app/units PASS, saveload matrix PASS, scenario_check 28/28, sim_editor and --civbuilder PASS, won_host_coverage PASS, nettest PASS, harness self test ALL PASS, the editor and random-game (box select, orders) tours PASS, gates.sh GATES PASS (tour, AI game, LAN game), lan_capture_compare against origin/rust's exe: only the staging screens' blinking caret (15 px) and the in-game frames. wontest first failed to compile (the WON driver's stand-in world lacked BaseSlot) and then crashed (the games box's labels destroyed twice): fixed in the driver (1ef55b128); then all PASS but won_persistobj (killed at 1,200 s under load), which passed alone.
- Left: -1,500 was not reached (-1,092). EEScreens.cpp's new/delete shims (53), the cem_* and file-spec groups, five control shims (bitmap_set_corners, rc_le_bitmap_on/off, rc_le_ping, tp_question_delete); User Interface.cpp's GE texture/window/bitmap hosts (Rust needs their mRust offset) and hk_process; UReferenceCounter's virtual destructor (the family's next step); UIFormManager (game core 24 took its vtable). Fork S's Rust copies of EECampaignFormManager, EEWonNetGameInfo and GEScreen layouts have no start-up check yet.

## Round 25 (LLE/UI round 12: branch `rust-lleui12`, forks `rust-lleui12-s` (EEScreens.cpp shims), `-d` (the counted objects' Reference/Dereference shims and host cases), `-u` (EEUserInterface.cpp shims), `-g` (EEGraphics.cpp host cases and shims), 2026-12-02)

- Base: rust-lleui11 9a560bcc2 with origin/rust e163e4f15 (92843b590); origin/rust 191a299a7 (round 11 staged, determinism 1), 435034e70 (game core 26, network plumbing 1), 512cb0647 (dependencies 2) and 2f4838e3d (WON 53, player/tech 12) merged in. resurrect_check PASS on every merge.
- Families:
  - **UReferenceCounter (46 cls / 16 virt / 685 lines) -> not listed: devirtualized.** The vtable word is the class's kind (`mRefKind`, `EeRefKind`, ee_base util refcount.rs); every counted class's constructors register its C++ delete for the kind (`URefKind<T>`), the last Dereference is `ee_ref_delete`'s match. Layouts unchanged (UReferenceCounterHead, cppobj.rs CppCounted read the word as the kind). Polymorphic classes 123 -> 77.
  - **RTSMiniMap -> EEMiniMap: folded**, no virtuals (the record the class's first base).
  - UIFormManager: the post-game summary's manager is Rust-made (its kind word alone; EEPGSFormManager.h gone); the form deletes it by its kind in Rust (lle_chains.rs `form_manager_delete`), the game's three other kinds through the C++ deleter.
- Lines: EEScreens.cpp 725 -> 492 (fork S: 108 shims, the archives Rust-made, the campaign editor's strings in place; lead: the counted objects' releases, the lobby rules' epochs and engines, dead macros); EEUserInterface.cpp 2,524 -> 2,235 (fork U: the command units' 50 ops, input, devices, lobby, world tables, mini map, sound, music, communications, the shells' picks, the message box, the game clock); EEGraphics.cpp 1,449 -> 956 (fork G: 92 + host cases in gfxops_direct.rs, the GE shims in rts ge_direct.rs, the mouse Rust-made, the effects' and render lists' layouts one case each, 51 dead op variants); User Interface.cpp 1,005 -> 987 (the counted objects' Reference/Dereference host shims, hk_process, the list's selected colour).
- Measure: against origin/rust 2f4838e3d, 44,424 / 32 -> 43,263 / 32 C++ lines / files (**-1,161**), classes 486 -> 484; code -1,096, shim -1,066, logic -30; extern_c +8, rust_hdrs -1, unsafe +244, layout +22.
- Left: -1,500 not reached. EEUserInterface.cpp's and EEGraphics.cpp's remaining shims construct, delete or call members of C++ game classes (GEBitmap, GEText, controls, EEUnit/EEPlayer, the render lists' pools, the screen capture): those classes' Rust first. UIFormManager's other three kinds (their UWideString, EECampaign, TMPoll members), combo_set_rust (the combo's test log), the GE hosts' Dereference ops (ee_render's goldens record them), the families GEVertexArray, GEPolygonArray, TSLockable, FSRestorable.
- The counted objects' Reference/Dereference everywhere else (fork D): EEUserInterface.cpp's 30 shims, the scenario editor's and editor actions' 17 cases, the gamecpp hosts' event, action, font, path, bitmap, surface, graphic-effect, texture and model releases (gameops_direct.rs `counted`), the preload's, campaign's, sim driver's and fixture's.
- The legacy harness (`gates.sh --legacy`, broken by round 11): the presentation bridge tells controls apart by `EETestUIControlIs` (ee_ui direct.rs) and trigger events by their kind word; the self test's stand-ins follow.
- `#[no_mangle]` dropped from 212 Rust-only `extern "C"` functions of ee_ui and ee_game screens (their header declarations went; ui/draw2d.h gone).

## Round 26 (LLE/UI round 13: branch `rust-lleui13`, forks `rust-lleui13-g` (the render lists' pools), `-u` (GEBitmap, GEText), `-s` (the form managers, EEScreens.cpp's new/delete group), `-f` (the small LLE families), `-u2` (EEUserInterface.cpp's toolkit shims), `-g2` (EEGraphics.cpp's ops), 2026-12-03)

- Base: rust-lleui12 37b6f7e8c; origin/rust 3810adf0a and b198438c3 (units round 21, scenario round 5) merged in. resurrect_check PASS on every merge. The tip does not contain origin/rust 8c0b876e3 (WON 54): the coordinator's integration pass merges it.
- Rust-made GE classes: **GEBitmap and GEText** (ee_render cppobj.rs `ee_ge_bitmap_make`, `ee_ge_text_make`, `ee_ge_text_free`; no C++ constructor or destructor, every site calls `GEBitmap::Make`), **GERhombus**, the screens' **FSPath** (kind `FsPathRust`), FSFileSpec and save header, and the **render lists' pools** (gamecpp ro_lists.rs `Pools`; EERenderLists.h gone).
- UIFormManager's other three kinds: the scenario intro's, the WON game room's and the campaign selection's managers are Rust-made and deleted by kind in Rust (screens form_managers.rs, wonfront.rs). EEUISCIFormManager.h, EEWonNetAvailableGameFormManager.h and lle/UIFormManager.h are deleted, with the C++ deleter.
- Families (census 7 hierarchies -> 3, all WON's: RefCount, WriteBuffer, WONAPICore):
  - **GEVertexArray, GEPolygonArray: devirtualized** (no vtable; `CppArray` loses its vtable word).
  - **FSRestorable, FSPersistent: deleted** (nothing derived from them).
  - **TSLockable: deleted.** EEGameState has no vtable; its lock is `EeGameStateFields.mLock`, made at the first Init and freed by `ee_gamecpp_state_destroy`. The four StRead*/PsStWrite* lock ops are gone.
- `combo_set_rust`: Rust writes `mRust` itself; `ee_uicpp_combo_set_rust` is deleted. The Rust test's expected log did not change.
- Lines: EEUserInterface.cpp 2,235 -> 1,765 (fork U: the GE shims; fork U2: about 170 toolkit shims and 22 host cases in screens tk_direct.rs); EEGraphics.cpp 956 -> 492 (fork G: 61 render-list cases; fork G2: the graphics op, capture, mouse, render cases, the picker's entries, the surfaces' file host); EEScreens.cpp 492 -> 398 (fork S); User Interface.cpp 987 -> 965 (fork F: eleven GE shims).
- Measure against origin/rust b198438c3: 40,187 / 32 -> 38,839 / 32 C++ lines / files (**-1,348**), classes 472 -> 459; code -962, shim -798, logic -164; extern_c -1, rust_hdrs 0, unsafe +207, layout +6. The -1,500 target was not reached: the round was closed early for a model switch.
- Checks on 31d62a6b8: all three exes 0/0, headers current, rust gate PASS, oracle 2-7 identical, captures oracle/late/app/units PASS, saveload matrix `saveload expect: PASS`, scenario_check 28/28, sim_editor and --civbuilder PASS, won_host_coverage PASS, harness self test ALL PASS, the editor and random-game (box select, orders) tours PASS, gates.sh GATES PASS, `gates.sh --legacy` STOP reached with the AI game at the time cap, lan_capture_compare against origin/rust b198438c3's exe: every lobby capture identical. wontest: only won_regkey_test and won_regauth_test fail (the `%YAML 1.2` header, the WON lane's). nettest: ne_client_test 5 differing (the known transfer-name flake; 4 in round 12), the rest exit 0.
- Edits outside the lane: Empire Earth.cpp (the op chain's defaults, the four lock cases, the EffectTextureDereference case, the game state's destructor), EESaveLoad.cpp (four lock cases), EEComplexUnit.cpp (`gGhostUnitsChanged` is globals.rs storage; units round 21 moved it too), EESEARust.cpp (`sSeaxIDs` and four cases), EEUnitClass.cpp, EEMap.h, EEWorld.h, EEUnitPicker.h (a line each), ee_base refcount.rs (`EeRefKind::Formation` removed after units round 21 deleted EEFormation).
- Left:
  - EEGraphics.cpp: RoStatsName, the selection cases, EERoUnitsOp's brush cases, the goals' cases, FxCxFnE123D, FxWeaponPoint, FxComputeSound, FxPlayAnimationSound, FxTerrainColor, FwGeffLoad/Unload, FwMemoryNew/Delete, FxFileSpecDelete.
  - EEUserInterface.cpp: UIBitmap SetBitmap/GetBitmap (its host op needs a Rust path), the campaign map's image attributes and load, EEButtonObject's mTexture and mCell, the mini map's mOrigin and flare, the C++ new and delete sites (TMPoll, EEA*, UIEvent).
  - User Interface.cpp: bg_bitmap_texture and set_texture (need the form manager's screen); its GESurfaceHost could use surface_file.rs `file_host`.

## Round 27 (UI round 15 / `rust-gem1`: three-fork UI + LLE header round, 2026-12-03)

- Base: `origin/rust` `d1e58522c`; merged `--no-ff` onto `rust` (`ed2607a58`), plus two post-merge fixes (`117328630`, `3b0373dfc`). `resurrect_check` PASS on every merge; zero merge conflicts across all three forks.
- **Fork A (`rust-gem1-a`, −1,026 `cpp_lines`, `logic −35`):** `EEScreens.cpp` (383 → 133 lines) and `EEUserInterface.cpp` (1,269 → 492 lines) — ported `rc_le_rule`, `dialog`/`hud_ctl`/`shell` host cases, and ~260+ `ee_screenscpp_*` shims (`mb`, `upgrade`, `portrait`, `select_units`, `cursor`, `mf`/`md`/`mff`/`mfb`, main group, status bar/box/button, manager, minimap, UI thread) into `ee_game/src/screens/ui15a_direct.rs` and trimmed dead includes.
- **Fork B (`rust-gem1-b`, −1,038 `cpp_lines`, `logic −99`, `classes −2`):** `EEGraphics.cpp` (386 → 131 lines: `RoStatsName` and `FxWeaponPoint` to Rust, dead includes/comments trimmed), `EEUIFScenarioEditor.cpp` (488 → 178 lines: remaining `seet`/`sepl`/`sepx`/`sefmx`/`seltx`/`seunx`/`setnx` ops in Rust), `User Interface.cpp` (736 → 263 lines: UI toolkit host shims, Graphics Engine host ops, open-format file host, and Rust-made GE/background objects in `ee_ui/src/lle_ge.rs` and `ee_render`).
- **Fork C (`rust-gem1-c`, −1,658 `cpp_lines`, `code −1,043`, `shim −846`, `logic −197`, `classes −3`):** Swept dead declarations, unused inline forwarders, operators, and globals across 112 `include/lle/**` and UI/Graphics/Sound/Editor `include/ee/**` headers; deleted 4 dead headers (`EESERBUnitTypes.h`, `UIButtonRust.h`, `UReferenceContainer.h`, `EEVectorIO.h`).
- **Post-merge fixes (`117328630`, `3b0373dfc`):** `um_load_database` initialized its empty `EeUStringObj` via `ee_ustring_init_text` and `lle_ge::db_find` guarded `str_text` for null (cross-fork interaction caught by `sim_editor`); `bgt_make_rust` added `EeUiBgCall::BitmapInit` before `TiledInit` for `UITiledBackground` (caught by `scenario_check`).
- **Measures (`port_metrics.py d1e58522c 3b0373dfc`):** `cpp_lines` **−3,722** (31,177 → 27,455), `cpp_files` +0 (28), `code` −2,003, `shim` −1,672, **`logic` −331**, `classes` −5 (422 → 417), `extern_c` +22, `rust_hdrs` +0 (391), `unsafe` +371, `layout` +23, `rust_lines` +5,952.
- **Checks (staging set on `rust` `3b0373dfc`):** all three exes (`--sim`, `--test-profile windowed-software`) `0 unresolved, 0 duplicates`; 391 headers current; `rust gate: PASS` (tests, clippy `-D warnings`, rustfmt, headers); `resurrect_check: PASS`; `opcheck` 0 missing; `hostcheck` 0 regressions; `stmtcheck` 113 deleted, 0 without a Rust arm; `sim_editor` PASS (14,448) and `--civbuilder` PASS (4,062); `won_host_coverage` PASS; `nettest`/`tcptest` PASS (Fork C). Note: full `main`-merge checks (oracle 2–7, captures, saveload matrix, `gates.sh`, UI/editor tours) deferred to `main` merge; `scenario_check` passed `EELearningCampaign/#0..#3` after `3b0373dfc` but `AOCRoman`/`AOCAsian`/`AOCPacific` exited at main menu (to investigate before `main` merge).
- **Left in UI:** `EEUserInterface.cpp` (492: C++ `new`/`delete` factories, `std::vector` scratch, `EEUIBuildWallUpdate`/`EEUIBuildGateUpdate`), `User Interface.cpp` (263: remaining `UIControl` constructors `tbl_make_*`, `UIManager` user-defined hooks), `EEUIFScenarioEditor.cpp` (178: `ee_screenscpp_shell_new`, tied `std::sort` lists, `EEUICSelectUnits`/`EESEUnit` new), `EEScreens.cpp` (133: `EEWonFrontHost.inl` and C++ event/object factories), `EEGraphics.cpp` (131: `EEGraphics::Main` Win32 `Sleep(1)` for harness timeshim, `EEGfxObjectLayoutRegister`, 1-line out-of-line forwarders).
