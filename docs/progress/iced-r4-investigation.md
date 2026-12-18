# Iced capture investigation

## Batch 25

The same 12 of 102 views exceeded the frozen limits as in batch 21.
Tour passed 8/8, game and editor passed 68/70 and multiplayer passed 14/24.
Both glyph modes ran to completion, and the region checks passed.
Drift is the percentage of compared pixels above tolerance.

| View | Batch 21 | Batch 25 |
|---|---:|---:|
| diplomacy | 0.4988% | 0.4988% |
| editor-terrain-tab | 0.6897% | 0.6897% |
| host-dialog-lan-name | 0.4940% | 0.4940% |
| host-dialog-lan-port | 0.5202% | 0.5222% |
| host-internet-create-account | 1.9648% | 2.2519% |
| host-internet-login | 1.4779% | 1.7639% |
| host-lobby-open | 1.4282% | 1.7142% |
| host-lobby-options | 0.4940% | 0.4940% |
| host-staging-host | 0.4637% | 0.4601% |
| host-staging-ready | 0.5656% | 0.5619% |
| joiner-lobby-open | 1.4282% | 1.7142% |
| joiner-staging-joiner | 0.4435% | 0.4398% |

The service screen pointed to a missing Help action. It now names the actual
Other Multiplayer button. Username and password hints use the service limits
of three and eight characters, including in translations that spelled out the
old numbers. The live English create-account capture shows both hints and
the matching button. These corrections increased drift on the two lobby
opening views, login and account creation by about 0.29 percentage points.
The original WON resources, frozen captures, masks and thresholds are unchanged.

Local evidence lives in `build/batch25final-live/iced_compare/{iced,won}/review`.
The offline `build/batch25final-review.html` compares the live and frozen PNGs
and includes the batch 21 live PNG where the file changed. Use the slider to
inspect the label changes separately from the earlier control differences.

## Batch 16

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
500 stone and a 200 population cap, while the toolkit image shows 210 and 250. Batch 20 traces this difference to the staged match.

## Batch 20 match and review evidence

The frozen `host-staging-host` frame shows a Small map, Tournament Low resources, a 500-unit limit,
Space Age, Standard variant and three wonders. The lobby service started a Medium map, Tournament
Defensive, 400 units, Nano Age, Tournament variant and no wonders. Both runs already used seed 2 and
stopped at tick 60. The different map size put the host at (92.5, 106.5) on a size 150 map.

For `--launch-holds`, the host now cycles the six real staging controls. The fixture checks the lobby's
acknowledged launch settings and waits for the redraw after each click. Both players must report the
recorded settings before capture. Normal LAN play keeps its existing defaults.

The normal-glyph trial `20261218-033248-s1` (archived in `build/r4-validation/parity20/lan_game`) used the baseline binary and
cycled the controls by count. The three staging frames each lost 823 differing pixels. The match
reached (70.5, 81.5) on a size 116 map with 210 stone, matching the December 10 controls. In the
existing checked regions of `host-pause-menu-mp`, 5,140 differing pixels fell to 446, all on the HUD
crown at x 98-125, y 1-20. This trial predates the acknowledgment checks. Use the rebuilt normal and
blank-glyph gate for the verdict.

### Reviewing the remaining differences

Every failed comparison with both captures now links frozen B, live B and the toolkit comparison from
`report.md`. The two full-size iced frames are in `review/<milestone>.frozen.png` and
`review/<milestone>.live.png`. Replaying the integrated LAN drives above generated all eleven pairs
and left `report.json` identical. The links document the differences without changing the decision.

| Milestones | What to check in the paired frames |
| --- | --- |
| `editor-terrain-tab` | All 5,424 differing pixels fall in x 252-647, y 638-717. Compare the restored texture previews in `e177705ef9` with toolkit A. |
| `diplomacy` | The Computer (Medium) selector in `520b8dc671` accounts for 2,526 pixels at x 110-313, y 148-172. Check the selected building's labels and unit animation separately in the exposed area below. |
| `host-lobby-open`, `joiner-lobby-open` | The two rows of retired recovery and help buttons account for 11,232 pixels at x 185-471, y 496-563. |
| `host-internet-login`, `host-internet-create-account` | Also check removal of the saved-name arrow, birthdate and marketing fields, plus the eight-character password hint. The lobby service replaced the old account flow. |
| `host-lobby-options`, `host-dialog-lan-name`, `host-dialog-lan-port` | The Default Tab selector (`3323f994cb`) and adapter button (`6cd4c82c1b`) were removed. Check the LAN name, address and slot-dependent port separately. |
| `host-staging-host`, `host-staging-ready`, `joiner-staging-joiner` | The old shared difficulty combo at x 39-207, y 591-624 is gone. Check Lock Difficulty and per-seat difficulty (`520b8dc671`), Observe, the player list and the host's Kick button state. |

Keep both parity against toolkit A and drift from frozen B visible in review. Updating B alone cannot
clear a toolkit parity failure. No reference changes or approvals are part of this investigation.


### Integrated batch 20 result

Both LAN captures passed the launch checks. The multiplayer pause view passed the frozen comparison.
Total drift from frozen B fell from 0.7095% to 0.0627%. All three staging views improved by about 0.105
percentage points each. Those three and seven other lobby views remain above their limits. No new
failures appeared. The 12 remaining failures across Iced and lobby have 24 review images under
`build/batch21-live/iced_compare`. Open each exercise's `report.md` to inspect them.
