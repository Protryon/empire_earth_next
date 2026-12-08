# iced compare (won)

- A (toolkit): `/home/ubuntu/empire_earth_next/.dev/worktree/.wt-iced-i5/build/lan_game/20261208-084548-s0`
- B (iced, ui_iced.main_menu, ui_iced.single_player, ui_iced.settings, ui_iced.random_map, ui_iced.campaign, ui_iced.load_save, ui_iced.scenario_picker, ui_iced.pause_menu, ui_iced.chat_log, ui_iced.post_game, ui_iced.civ_builder, ui_iced.hud, ui_iced.save_game, ui_iced.game_tools, ui_iced.scenario_intro, ui_iced.diplomacy, ui_iced.scenario_editor, ui_iced.custom_campaign, ui_iced.campaign_scenario, ui_iced.civ_choice, ui_iced.chat_input, ui_iced.splash, ui_iced.editor_subscreens, ui_iced.campaign_editor, ui_iced.editor_triggers, ui_iced.lan_lobby, ui_iced.won_internet, ui_iced.won_dialogs, ui_iced.won_staging): `/home/ubuntu/empire_earth_next/.dev/worktree/.wt-iced-i5/build/lan_game/20261208-084629-s0`
- tolerance 8; max diff 2.00%; images: A | B | difference

| milestone | differing | limit | status | reason / notes | box (x0, y0, x1, y1) | image |
|---|---|---|---|---|---|---|
| host-create-dialog | 1.85% | 2.00% | PASS | - | 11, 50, 1012, 742 | [host-create-dialog.png](host-create-dialog.png) |
| host-lan-screen | 1.12% | 2.00% | PASS | - | 11, 50, 1012, 742 | [host-lan-screen.png](host-lan-screen.png) |
| host-lobby-open | 96.12% | 2.00% | FAIL | - | 0, 0, 1023, 767 | [host-lobby-open.png](host-lobby-open.png) |
| host-staging-host | 2.71% | 2.00% | FAIL | - | 11, 50, 968, 742 | [host-staging-host.png](host-staging-host.png) |
| host-staging-ready | 3.00% | 2.00% | FAIL | - | 11, 50, 997, 742 | [host-staging-ready.png](host-staging-ready.png) |
| joiner-lan-list | 1.29% | 2.00% | PASS | - | 11, 50, 1012, 742 | [joiner-lan-list.png](joiner-lan-list.png) |
| joiner-lan-screen | 1.15% | 2.00% | PASS | - | 11, 50, 1012, 742 | [joiner-lan-screen.png](joiner-lan-screen.png) |
| joiner-lobby-open | 96.12% | 2.00% | FAIL | - | 0, 0, 1023, 767 | [joiner-lobby-open.png](joiner-lobby-open.png) |
| joiner-staging-joiner | 2.81% | 2.00% | FAIL | - | 11, 50, 968, 742 | [joiner-staging-joiner.png](joiner-staging-joiner.png) |

## Failures

- host-lobby-open: diff 96.12% > limit 2.00%
- host-staging-host: diff 2.71% > limit 2.00%
- host-staging-ready: diff 3.00% > limit 2.00%
- joiner-lobby-open: diff 96.12% > limit 2.00%
- joiner-staging-joiner: diff 2.81% > limit 2.00%

**Summary: 4/9 passed, 5 failed, 0 state mismatches (tolerance=8, max_diff=2.00%)**

**Gate: FAIL**
