# Iced capture investigation, render batch 16

The initial failures also occur on the batch 10 control. The reference manifest, masks, frozen captures and thresholds are unchanged. The controls are the sharp-canyon worktree's `build/iced_r4base_{tour,iced,won}` reports. The batch 13 captures are in the main checkout's `build/r17-prior`.

## Editor

The Windows fixture started at the window center without issuing a pointer command. Parking at (0, 0) for Game Tools changed the recorded pointer before the fixture had saved a position. The subsequent restore therefore left the cursor at the corner through the editor's startup delay. Edge scrolling moved the camera to (4.834, 53.166) on a size 116 map in `build/fixture_game/20261217-221611-s0/editor.txt`.

The fixture now saves the window center when it has no earlier pointer command. With the same game binary the camera stayed at (58.5, 58.5) in `20261217-234733-s0`. At the existing channel tolerance of 8, editor, elevation, hidden UI, triggers and units had zero changed pixels against frozen B in that normal-glyph run. The terrain tab differed by 5,424 pixels, all in the thumbnails and selected preview. The live renderer draws the textures added in `e177705ef9`, which are also present in the toolkit capture. Frozen B shows empty squares. On Players, 891 pixels differed where the frozen capture has a hover label.

## HUD

The graphics thread calls `main_form::copy_data` to refresh status every 200 ms. Moving the timer into UI-thread-local storage in `5447f21cb4` left that callback reading a missing timer and reporting zero elapsed periods. In the original capture, player 1 had population 5 and stock 200/175/210/0/0 in `hud.txt`. The HUD drew all zeros, with Briefing and Previous Messages both visible. Sharing the timer on the registered HUD lets the normal refresh update all three. The regression test exercises two threads and a deterministic clock, including teardown.

## Lobby

The LAN exercise used a disconnected server while requiring a successful Login view and a separate Create Account view. Both the offline and login milestones captured Init Failed, and no account screen was requested. The visual exercise now runs a loopback fixture for the anonymous server-info endpoint. The lobby starts offline, the host uses Retry and opens Create Account, then the fixture switches offline again before the joiner opens its lobby. No account is created. The real server and authenticated flow remain covered separately by `tools/harness/internet_game.py`.

The baseline executable with the loopback fixture passed both LAN drives in the visual16 worktree (archived under `build/r4-validation/visual16`), normal at `20261217-235643-s1` and blank at `20261217-235946-s1`. The comparison in `build/visual16/report.md` still failed with 13 of 24 passing. All 24 captures were present, and Login differed from the initial offline screen.

- Both initial offline views, Login and Create Account show the effects of retiring the old WON screens (`705a114ae7`, `1bfee3a32f`). The frozen images still include recovery and help controls. Create Account also has obsolete birthdate and marketing fields.
- Options and the two LAN dialogs show the adapter chooser removal (`6cd4c82c1b`). The normal LAN name capture also recorded an empty widget list before capture, while the telemetry after capture had all three keys. A subsequent harness change waits for the model dialog, its widgets and frame synchronization on both Name and Port. Verify this on the next comparison.
- Three staging captures show PR 20's move from the shared difficulty field to per-seat control. Keep this and PR 19's diplomacy changes.
- The multiplayer pause capture predates the HUD timer fix. Repeat it with the rebuilt executable.

Review intentional UI changes through the reference approval process. Keep the existing gates active while the reviews are pending.

## Integrated results

The editor control on batch 13 cleared ten failures with just the fixture changes. The integrated run cleared
ten more in the Iced exercise and the tour gameplay failure. Diplomacy still differs with the computer
selector, and the terrain tab shows the restored texture previews. These are the only two Iced failures.

The integrated LAN drives at `20261218-005958-s1` and `20261218-010243-s1` completed with 24 captures each.
All eleven previous lobby failures remain. Ten correspond to the retired controls and per-seat difficulty
above. For multiplayer pause, the overlapping menu panel within the checked region (x 230 to 663, y 65 to 397)
matches frozen B at tolerance 8. The surrounding world is visible in the margins. The HUD now reports
500 stone and a 200 population cap, while the toolkit image shows 210 and 250. Compare the match settings
and map state before deciding whether the multiplayer reference needs revision.
