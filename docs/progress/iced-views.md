# Iced UI View Inventory

Source of truth: [`docs/progress/iced-views.json`](iced-views.json). Verified by `python3 -I tools/iced_view_coverage.py --check`.

- **Total reachable iced views**: 102
- **Covered by live parity milestone**: 91
- **Explicitly excluded (with reason)**: 11
- **Backed by snapshot golden**: 100/102
- **`dbuiforms.csv` forms audited**: 38/38

## Reachable Views

| id | screen | form | view | milestone | golden | simulator_test | exclusion / notes |
|---|---|---|---|---|---|---|---|
| `splash_single_player` | `splash` | 23 | Splash / Loading Screen (Single Player) | `iced:splash` | `splash_single_player` | `splash_tests::pixels_single_player_and_multiplayer` |  |
| `splash_multiplayer` | `splash` | 23 | Splash / Loading Screen (Multiplayer) | `won:host-splash-mp` (+ `won:joiner-splash-mp`) | `splash_multiplayer` | `splash_tests::pixels_single_player_and_multiplayer` |  |
| `main_menu_default` | `main_menu` | 12 | Main Menu | `iced:main-menu` (+ `tour:main-menu`, `tour:settings-closed`) | `main_menu_plain` | `main_menu_tests::pixels_plain_and_hovered` |  |
| `single_player_default` | `single_player` | 6 | Single Player Menu | `iced:single-player` (+ `tour:single-player`) | `single_player_plain` | `single_player_tests::pixels_plain_and_hovered` |  |
| `settings_video` | `settings` | 5 | Game Settings — Video Tab | `iced:settings-video` (+ `tour:settings-video`) | `settings_video` | `settings_tests::pixels_all_three_tabs` |  |
| `settings_audio` | `settings` | 5 | Game Settings — Audio Tab | `iced:settings-audio` (+ `tour:settings-audio`) | `settings_audio` | `settings_tests::pixels_all_three_tabs` |  |
| `settings_interface` | `settings` | 5 | Game Settings — Interface Tab | `iced:settings-interface` (+ `tour:settings-interface`) | `settings_interface` | `settings_tests::pixels_all_three_tabs` |  |
| `settings_mods` | `settings` | 5 | Game Settings — Mods Tab | — | `settings_mods` | `mods_page_tests::pixels_of_the_page` | The original has no such tab. It shows only with a mod in the Mods folder, and then the settings have four narrower tabs in a wider panel: a stage with a mod would no longer match the frozen reference pictures of the Video, Audio and Interface tabs. |
| `mod_form` | `mod_form` | — | A mod's own screen (ee.ui) | — | — | `mod_form_tests::a_click_tells_the_control_what_happened` | The original has no such screen, and it exists only while a mod that makes one is on: the runs that capture the views have no mod. |
| `settings_in_game` | `settings` | 5 | Game Settings — Opened In Game (Pause Menu) | `iced:settings-in-game` | `settings_video` | `settings_tests::pixels_all_three_tabs` |  |
| `random_map_default` | `random_map` | 26 | Random Map Setup | `iced:random-map-setup` (+ `tour:random-map-setup`) | `random_map_plain` | `random_map_tests::pixels_plain_and_combo_open` |  |
| `random_map_combo_open` | `random_map` | 26 | Random Map Setup — Dropdown Open | `iced:random-map-combo-open` | `random_map_combo_open` | `random_map_tests::pixels_plain_and_combo_open` |  |
| `campaign_picker` | `campaign` | 8 | Play Campaign Picker | `iced:campaign-picker` | `campaign_plain` | `campaign_tests::pixels_plain_and_hovered` |  |
| `campaign_scenario_default` | `campaign_scenario` | 33 | Campaign Scenario Select | `iced:campaign-scenario` | `campaign_scenario_default` | `campaign_scenario_tests::pixels_default_and_hard_difficulty` |  |
| `custom_campaign_default` | `custom_campaign` | 34 | Choose Custom Campaign Dialog | `iced:custom-campaign` | `custom_campaign_first` | `custom_campaign_tests::pixels_first_and_second_selected` |  |
| `scenario_intro_briefing` | `scenario_intro` | 19 | Scenario Intro — Briefing Page | `iced:scenario-intro` | `scenario_intro_briefing` | `scenario_intro_tests::pixels_briefing_and_hints_pages` |  |
| `scenario_intro_hints` | `scenario_intro` | 19 | Scenario Intro — Hints Page | `iced:scenario-intro-hints` | `scenario_intro_hints` | `scenario_intro_tests::pixels_briefing_and_hints_pages` |  |
| `scenario_intro_history` | `scenario_intro` | 19 | Scenario Intro — History Page | `iced:scenario-intro-history` | `scenario_intro_history` | `scenario_intro_tests::pixels_briefing_and_hints_pages` |  |
| `scenario_intro_map` | `scenario_intro` | 19 | Scenario Intro — Map Page | `iced:scenario-intro-map` | `scenario_intro_map` | `scenario_intro_tests::pixels_briefing_and_hints_pages` |  |
| `file_picker_load_game` | `file_picker` | 13 | Load Saved Game Screen | `iced:load-game` | `load_game_plain` | `file_picker_tests::pixels_load_game_and_scenario_picker` |  |
| `file_picker_scenario_picker` | `file_picker` | 20 | Play Scenario Picker Screen | `iced:scenario-picker` | `scenario_picker_plain` | `file_picker_tests::pixels_load_game_and_scenario_picker` |  |
| `save_game_dialog` | `save_game` | 3 | In-Game Save Game Dialog | `iced:save-game` | `save_game_populated` | `save_game_tests::pixels_populated_and_empty` |  |
| `game_tools_default` | `game_tools` | 9 | Game Tools Menu | `iced:game-tools` | `game_tools_plain` | `game_tools_tests::pixels_plain_and_hovered` |  |
| `campaign_editor_default` | `campaign_editor` | 24 | Campaign Editor | `iced:campaign-editor` | `campaign_editor_plain` | `campaign_editor_tests::golden_snapshots_for_campaign_editor` |  |
| `post_game_summary` | `post_game` | 25 | Post-Game Summary — Summary Tab | `iced:post-game` | `post_game_victory_summary` | `post_game_tests::pixels_victory_timeline_military_and_defeat` |  |
| `post_game_timeline` | `post_game` | 25 | Post-Game Summary — Timeline Tab | `iced:post-game-timeline` | `post_game_timeline` | `post_game_tests::pixels_victory_timeline_military_and_defeat` |  |
| `post_game_military` | `post_game` | 25 | Post-Game Summary — Military Tab | `iced:post-game-military` | `post_game_military` | `post_game_tests::pixels_victory_timeline_military_and_defeat` |  |
| `post_game_economy` | `post_game` | 25 | Post-Game Summary — Economy Tab | `iced:post-game-economy` | `post_game_defeat_economy` | `post_game_tests::pixels_victory_timeline_military_and_defeat` |  |
| `post_game_epoch` | `post_game` | 25 | Post-Game Summary — Epoch Tab | `iced:post-game-epoch` | `post_game_epoch` | `post_game_tests::pixels_victory_timeline_military_and_defeat` |  |
| `post_game_society` | `post_game` | 25 | Post-Game Summary — Society Tab | `iced:post-game-society` | `post_game_society` | `post_game_tests::pixels_victory_timeline_military_and_defeat` |  |
| `post_game_misc` | `post_game` | 25 | Post-Game Summary — Misc Tab | `iced:post-game-misc` | `post_game_misc` | `post_game_tests::pixels_victory_timeline_military_and_defeat` |  |
| `pause_menu_sp` | `pause_menu` | 28 | In-Game Pause / Options Menu (Single Player) | `iced:pause-menu` | `pause_menu_plain` | `pause_menu_tests::pixels_plain_hovered_and_multiplayer` |  |
| `pause_menu_mp` | `pause_menu` | 28 | In-Game Pause / Options Menu (Multiplayer) | `won:host-pause-menu-mp` | `pause_menu_multiplayer` | `pause_menu_tests::pixels_plain_hovered_and_multiplayer` |  |
| `chat_input_player` | `chat_input` | 18 | In-Game Chat Input Popup (Player) | `iced:chat-input` | `chat_input_player` | `chat_input_tests::pixels_player_and_observer_modes` |  |
| `chat_input_observer` | `chat_input` | 18 | In-Game Chat Input Popup (Observer) | `iced:chat-input-observer` | `chat_input_observer` | `chat_input_tests::pixels_player_and_observer_modes` |  |
| `chat_log_dialog` | `chat_log` | 29 | In-Game Chat Log Dialog | `iced:chat-log` | `chat_log_populated` | `chat_log_tests::pixels_populated_and_empty` |  |
| `debug_sound_panel` | `debug_sound` | 22 | Developer Sound Panel | — | `debug_sound_panel` | `debug_sound_tests::pixels_and_layout_of_adjusted_sounds` | The retail UI has no opener for this developer panel. |
| `diplomacy_dialog` | `diplomacy` | 27 | In-Game Diplomacy & Tribute Dialog | `iced:diplomacy` | `diplomacy_active` | `diplomacy_tests::pixels_active_and_cleared_tributes` |  |
| `civ_choice_dialog` | `civ_choice` | 35 | Predefined Civilization Choice Screen | `iced:civ-choice` | `civ_choice_default` | `civ_choice_tests::pixels_default_and_with_cancel_loading` |  |
| `civ_builder_main` | `civ_builder` | 7 | CivBuilder Main Form | `iced:civ-builder` | `civ_builder_main` | `civ_builder_tests::snapshot_main_plain` |  |
| `civ_builder_name_dialog` | `civ_builder` | 15 | CivBuilder New / Rename Civilization Dialog | `iced:civ-name` | `civ_builder_name` | `civ_builder_tests::snapshot_name_dialog` |  |
| `civ_builder_save_dialog` | `civ_builder` | 16 | CivBuilder Save Civilization Dialog | `iced:civ-save` | `civ_builder_save` | `civ_builder_tests::snapshot_save_dialog` |  |
| `civ_builder_load_dialog` | `civ_builder` | 17 | CivBuilder Load Civilization Dialog | `iced:civ-load` | `civ_builder_load` | `civ_builder_tests::snapshot_load_dialog` |  |
| `hud_no_selection` | `hud` | 11 | In-Game HUD — No Selection (Idle) | `iced:hud` (+ `tour:gameplay`) | `hud_idle` | `hud_tests::pixels_idle_selected_and_topbar_states` |  |
| `hud_one_unit` | `hud` | 11 | In-Game HUD — One Unit Selected | `iced:hud-one-unit` | `hud_one_unit` | `hud_tests::pixels_one_unit_several_units_building_and_training_queue` |  |
| `hud_several_units` | `hud` | 11 | In-Game HUD — Several Units Selected | `iced:hud-selected` | `hud_several_units` | `hud_tests::pixels_one_unit_several_units_building_and_training_queue` |  |
| `hud_building` | `hud` | 11 | In-Game HUD — Building Selected (Capitol / Town Center) | `iced:hud-building` | `hud_building` | `hud_tests::pixels_one_unit_several_units_building_and_training_queue` |  |
| `hud_training_queue` | `hud` | 11 | In-Game HUD — Building With Active Training Queue | `iced:hud-training-queue` | `hud_training_queue` | `hud_tests::pixels_one_unit_several_units_building_and_training_queue` |  |
| `editor_default` | `scenario_editor` | — | Scenario Editor — Default Entry Shell | `iced:editor` | `scenario_editor_map_blank` | `scenario_editor_tests::simulator_clicks_tabs_toolbar_brushes_and_probes_widgets` |  |
| `editor_map_tab` | `scenario_editor` | — | Scenario Editor — Map Tab | `iced:editor-map-tab` | `scenario_editor_map_blank` | `scenario_editor_tests::golden_snapshots_for_the_live_map_tab` |  |
| `editor_units_tab` | `scenario_editor` | — | Scenario Editor — Units Tab | `iced:editor-units-tab` | `scenario_editor_units` | `scenario_editor_tests::golden_snapshots_for_editor_tabs_and_hidden_ui` |  |
| `editor_terrain_tab` | `scenario_editor` | — | Scenario Editor — Terrain Tab | `iced:editor-terrain-tab` | `scenario_editor_terrain` | `scenario_editor_tests::golden_snapshots_for_editor_tabs_and_hidden_ui` |  |
| `editor_elevation_tab` | `scenario_editor` | — | Scenario Editor — Elevation Tab | `iced:editor-elevation-tab` | `scenario_editor_elevation` | `scenario_editor_tests::golden_snapshots_for_editor_tabs_and_hidden_ui` |  |
| `editor_triggers_tab` | `editor_triggers` | — | Scenario Editor — Triggers Tab (Triggers Sub-Tab) | `iced:editor-triggers-tab` | `editor_triggers_triggers` | `editor_triggers_tests::golden_snapshots_for_trigger_condition_effect_object_and_area_sub_dialogs` |  |
| `editor_triggers_conditions` | `editor_triggers` | — | Scenario Editor — Triggers > Conditions Sub-Tab | `iced:editor-triggers-conditions` | `editor_triggers_conditions` | `editor_triggers_tests::golden_snapshots_for_trigger_condition_effect_object_and_area_sub_dialogs` |  |
| `editor_triggers_effects` | `editor_triggers` | — | Scenario Editor — Triggers > Effects Sub-Tab | `iced:editor-triggers-effects` | `editor_triggers_effects` | `editor_triggers_tests::golden_snapshots_for_trigger_condition_effect_object_and_area_sub_dialogs` |  |
| `editor_triggers_objects` | `editor_triggers` | — | Scenario Editor — Triggers > Objects Sub-Tab | `iced:editor-triggers-objects` | `editor_triggers_objects` | `editor_triggers_tests::golden_snapshots_for_trigger_condition_effect_object_and_area_sub_dialogs` |  |
| `editor_triggers_areas` | `editor_triggers` | — | Scenario Editor — Triggers > Areas Sub-Tab | `iced:editor-triggers-areas` | `editor_triggers_areas` | `editor_triggers_tests::golden_snapshots_for_trigger_condition_effect_object_and_area_sub_dialogs` |  |
| `editor_players_tab` | `editor_subscreens` | — | Scenario Editor — Players Tab (Page 1: Resources & Epochs) | `iced:editor-players-tab` | `editor_subscreens_players` | `editor_subscreens_tests::golden_snapshots_for_editor_subscreens` |  |
| `editor_players_epoch_list` | `editor_subscreens` | — | Scenario Editor — Players Tab, an End Epoch List Open | `iced:editor-players-epoch-list` | `editor_subscreens_players_epoch_list` | `editor_subscreens_tests::golden_snapshots_for_open_combo_boxes` |  |
| `editor_players_page2` | `editor_subscreens` | — | Scenario Editor — Players > Page 2 (Names, Civilizations, CPU/LOS, AI Engine) | `iced:editor-players-page2` | `editor_subscreens_players_page2` | `editor_subscreens_tests::golden_snapshots_for_editor_subscreens` |  |
| `editor_players_ai` | `editor_subscreens` | — | Scenario Editor — Players > AI Settings Sub-Page | `iced:editor-players-ai` | `editor_subscreens_players_ai` | `editor_subscreens_tests::golden_snapshots_for_editor_subscreens` |  |
| `editor_players_ai_edited` | `editor_subscreens` | — | Scenario Editor — Players > AI Settings, the All Players Active Box Checked and Its Citizen Slider Paged | `iced:editor-players-ai-edited` | `editor_subscreens_players_ai_checked` | `editor_subscreens_tests::golden_snapshots_for_checked_boxes_moved_sliders_and_the_grid` |  |
| `editor_players_options` | `editor_subscreens` | — | Scenario Editor — Players > Game Options & Mutual Diplomacy Sub-Page | `iced:editor-players-options` | `editor_subscreens_players_options` | `editor_subscreens_tests::golden_snapshots_for_editor_subscreens` |  |
| `editor_players_options_edited` | `editor_subscreens` | — | Scenario Editor — Players > Game Options, Teams Locked and Use Carbon Resource Checked | `iced:editor-players-options-edited` | `editor_subscreens_players_options_grid` | `editor_subscreens_tests::golden_snapshots_for_checked_boxes_moved_sliders_and_the_grid` |  |
| `editor_players_options_pair` | `editor_subscreens` | — | Scenario Editor — Players > Game Options, the 1-2 Diplomacy Pair Clicked and Its Help Label | `iced:editor-players-options-pair` | `editor_subscreens_players_options_pair_help` | `editor_subscreens_tests::a_diplomacy_button_draws_its_sprite_once_clicked` |  |
| `editor_instructions_tab` | `editor_subscreens` | — | Scenario Editor — Instructions Tab | `iced:editor-instructions-tab` | `editor_subscreens_instructions` | `editor_subscreens_tests::golden_snapshots_for_editor_subscreens` |  |
| `editor_tech_tab` | `editor_subscreens` | — | Scenario Editor — Players > Tech Tree Sub-Page | `iced:editor-tech-tab` | `editor_subscreens_tech` | `editor_subscreens_tests::golden_snapshots_for_editor_subscreens` |  |
| `editor_hidden_ui` | `editor_triggers` | — | Scenario Editor — Hide UI State | `iced:editor-hidden-ui` | `scenario_editor_hidden_ui` | `scenario_editor_tests::golden_snapshots_for_editor_tabs_and_hidden_ui` |  |
| `lobby_internet_root` | `lobby_internet` | 31 | Lobby Root / Multiplayer Entry Screen (Init Failed: no WON server reachable) | `won:host-lobby-open` (+ `won:joiner-lobby-open`) | `lobby_internet_root_1024x768` | `lobby_internet_tests::pixels_login_and_internet_lobby_800x600_and_1024x768` |  |
| `lobby_internet_login` | `lobby_internet` | 31 | Internet — Login Screen | `won:host-internet-login` | `lobby_internet_login_1024x768` | `lobby_internet_tests::pixels_login_and_internet_lobby_800x600_and_1024x768` |  |
| `lobby_internet_create_account` | `lobby_internet` | 36 | Internet — Create Account Screen | `won:host-internet-create-account` | `lobby_internet_create_account_1024x768` | `lobby_internet_tests::pixels_login_and_internet_lobby_800x600_and_1024x768` |  |
| `lobby_internet_tou` | `lobby_internet` | 31 | Internet — Terms of Use Screen | — | `lobby_internet_tou_1024x768` | `lobby_internet_tests::pixels_login_and_internet_lobby_800x600_and_1024x768` | The Terms of Use come from a lobby server's info (sign-up). Needs a signed-in account on a lobby server: internet_game.py drives the Internet screens with one; the LAN capture run (lan_game.py --lobby-only) has no server. |
| `lobby_internet_lobby` | `lobby_internet` | 32 | Internet — Lobby & Rooms Screen | — | `lobby_internet_lobby_1024x768` | `lobby_internet_tests::pixels_login_and_internet_lobby_800x600_and_1024x768` | Needs a signed-in account on a lobby server: internet_game.py drives the Internet screens with one; the LAN capture run (lan_game.py --lobby-only) has no server. |
| `lan_lobby_browser_host` | `lan_lobby` | 30 | LAN Lobby Browser (Empty / Host View) | `won:host-lan-screen` (+ `won:joiner-lan-screen`) | `lan_lobby_browser` | `lan_lobby_tests::pixels_of_the_browser_and_forms` |  |
| `lan_lobby_browser_listed` | `lan_lobby` | 30 | LAN Lobby Browser (Joiner View With Hosted Game) | `won:joiner-lan-list` | `lan_lobby_browser` | `lan_lobby_tests::the_browser_widgets_send_their_messages` |  |
| `lan_lobby_create_modal` | `lan_lobby` | 30 | LAN Lobby — Create Game Modal | `won:host-create-dialog` | `lan_lobby_create_modal` | `lan_lobby_tests::pixels_of_the_browser_and_forms` |  |
| `lan_lobby_password_prompt` | `lan_lobby` | 30 | LAN Lobby — Password Prompt Modal | `won:joiner-lan-password` | `lan_lobby_password` | `lan_lobby_tests::pixels_of_the_browser_and_forms` |  |
| `lobby_direct_connect_tab` | `lan_lobby` | 30 | LAN Screen — Direct Connect Tab | `won:host-direct-connect` | `lan_lobby_direct_connect` | `lan_lobby_tests::the_browser_widgets_send_their_messages` |  |
| `lobby_dialog_create_game` | `lobby_dialogs` | — | Internet Host Game dialog | — | `lobby_dialog_create_game` | `lobby_dialogs_tests::pixels_message_boxes_and_prompts_golden_hashes` | The frozen WON run has no Internet Host Game capture. Its host-create-dialog shows the LAN browser's name and password form, which submits a preset and bypasses the staging dialog in stagingobj::host_certified. The original renderer for the Internet access and skill controls has been removed, so forcing the current dialog cannot produce the matching original frame for a parity comparison. |
| `lobby_dialog_direct_connect` | `lobby_dialogs` | — | Lobby Dialog — Direct Connect (Name / Address) | `won:host-dialog-direct-connect` | `lobby_dialog_direct_connect` | `lobby_dialogs_tests::simulator_direct_connect_and_probes` |  |
| `lan_lobby_options_tab` | `lan_lobby` | 30 | LAN Screen — Options Tab (Common & Network Options) | `won:host-lobby-options` | `lan_lobby_options` | `lan_lobby_tests::pixels_of_options_tab` |  |
| `lobby_dialog_lobby_help` | `lobby_dialogs` | — | Lobby Dialog — Lobby Help | `won:host-lobby-help` | — | `lobby_dialogs_tests::simulator_status_confirm_and_error_and_probes` | Help tab opens lobby help / status surface; verified via lobby_dialogs status/confirm probes |
| `lobby_dialog_connect_wait` | `lobby_dialogs` | — | Lobby Dialog — Connect Wait Modal | — | `lobby_dialog_connect_wait` | `lobby_dialogs_tests::simulator_connect_wait_host_and_client_and_probes` | No longer opened: the lobby protocol's launch waits for the connections without a dialog (lobby_launch.rs); the WON LAN room that opened it is deleted. |
| `lobby_dialog_lobby_file` | `lobby_dialogs` | — | Lobby Dialog — Lobby File Picker | — | `lobby_dialog_lobby_file` | `lobby_dialogs_tests::simulator_lobby_file_and_probes` | Opened from the LAN staging room's Game Type -> Saved Game; the WON fixture command that chose it (wongametype) is deleted with the WON LAN room and the iced combo has no fixture key for its rows. |
| `lobby_dialog_lan_name` | `lobby_dialogs` | — | Lobby Dialog — LAN Name Prompt | `won:host-dialog-lan-name` | `lobby_dialog_lan_name` | `lobby_dialogs_tests::pixels_message_boxes_and_prompts_golden_hashes` |  |
| `lobby_dialog_lan_port` | `lobby_dialogs` | — | Lobby Dialog — LAN Port Prompt | `won:host-dialog-lan-port` | `lobby_dialog_lan_port` | `lobby_dialogs_tests::pixels_message_boxes_and_prompts_golden_hashes` |  |
| `lobby_dialog_password_friend` | `lobby_dialogs` | — | Lobby Dialog — Password / Add Friend Prompts | — | `lobby_dialog_add_friend` | `lobby_dialogs_tests::simulator_password_and_add_friend_and_probes` | Needs a signed-in account on a lobby server: internet_game.py drives the Internet screens with one; the LAN capture run (lan_game.py --lobby-only) has no server. |
| `lobby_dialog_startup_error` | `lobby_dialogs` | — | Lobby Dialog — Lobby Initialization Error | — | `lobby_dialog_startup_error_800x600` | `lobby_dialogs_tests::initialization_error_is_dismissible_even_without_lobby_assets` | The fallback renders before the lobby initializes. The original lobby fixture requires successful initialization and captures only in-lobby errors. |
| `lobby_dialog_error` | `lobby_dialogs` | — | Lobby Dialog — Error / Message Box (OK) | `won:joiner-dialog-error` | `lobby_dialog_error` | `lobby_dialogs_tests::pixels_message_boxes_and_prompts_golden_hashes` |  |
| `lobby_dialog_confirm` | `lobby_dialogs` | — | Lobby Dialog — Confirm (Yes / No) | — | `lobby_dialog_confirm` | `lobby_dialogs_tests::pixels_message_boxes_and_prompts_golden_hashes` | No longer opened: leaving a lobby protocol staging room asks no question (the WON LAN room's dissolve question is deleted). |
| `lobby_staging_host_options` | `lobby_staging` | — | Lobby Staging — Host Game Options | `won:host-staging-host` | `lobby_staging_host_1024x768` | `lobby_staging_tests::pixels_host_and_client_at_800x600_and_1024x768` |  |
| `lobby_staging_host_ready` | `lobby_staging` | — | Lobby Staging — Host Ready (Launch Enabled) | `won:host-staging-ready` | `lobby_staging_host_1024x768` | `lobby_staging_tests::host_launch_and_kick_interactive_simulator` |  |
| `lobby_staging_host_team_chat` | `lobby_staging` | — | Lobby Staging — Host Team Chat Tab | `won:host-staging-team-chat` | `lobby_staging_team_chat` | `lobby_staging_tests::team_chat_simulator_and_golden` |  |
| `lobby_staging_joiner_options` | `lobby_staging` | — | Lobby Staging — Joiner Game Options | `won:joiner-staging-joiner` | `lobby_staging_client_1024x768` | `lobby_staging_tests::pixels_host_and_client_at_800x600_and_1024x768` |  |
| `lobby_staging_joiner_team_chat` | `lobby_staging` | — | Lobby Staging — Joiner Team Chat Tab | `won:joiner-staging-team-chat` | `lobby_staging_team_chat` | `lobby_staging_tests::team_chat_simulator_and_golden` |  |
| `file_picker_in_game_load` | `file_picker` | 4 | In-Game Load Game Screen | `iced:in-game-load` | `in_game_load_plain` | `file_picker_tests::pixels_load_game_and_scenario_picker` |  |
| `modal_dialog_question` | `modal_dialog` | — | Generic Modal Dialog (Question Yes/No) | `iced:confirm-dialog` | `modal_dialog_question` | `modal_dialog_tests::pixels_modal_dialog_modes` |  |
| `modal_dialog_message` | `modal_dialog` | — | Generic Modal Dialog (Message OK) | `iced:modal-message` | `modal_dialog_message` | `modal_dialog_tests::pixels_modal_dialog_modes` |  |
| `modal_dialog_yes_no_cancel` | `modal_dialog` | — | Generic Modal Dialog (Yes/No/Cancel) | `iced:modal-yes-no-cancel` | `modal_dialog_yes_no_cancel` | `modal_dialog_tests::pixels_modal_dialog_modes` |  |
| `modal_dialog_password` | `modal_dialog` | — | Generic Modal Dialog (Password / Text Prompt) | `iced:modal-password` | `modal_dialog_password` | `modal_dialog_tests::pixels_modal_dialog_modes` |  |
| `modal_dialog_cancel` | `modal_dialog` | — | Generic Modal Dialog (Cancel Only) | `iced:modal-cancel` | `modal_dialog_cancel` | `modal_dialog_tests::pixels_modal_dialog_modes` |  |

## Non-Iced `dbuiforms.csv` Forms

| form_id | dbuiforms id | reason |
|---|---|---|
| 2 | `test_form` | Legacy developer test form; unreachable in normal game flow |
| 10 | `choose_campaign_screen` | Superseded by play_campaign_form (Form 8) in retail flow |
| 14 | `campaign_screen` | Superseded by play_campaign_form (Form 8) / campaign_scenario_select_form (Form 33) |
| 21 | `lobby_net_stat_screen` | Retired WON statistics form. The StatsOpen and StatsCancel handlers remain only in the legacy replay tests. |
| 37 | `update_sierra_account_form` | Retired WON account form. The Internet lobby now edits accounts through its own session. |
| 38 | `select_server_form` | Retired WON server picker. No game code posts the old 0x441 request and the UI thread ignores it. |
| 39 | `demo_outro_form` | Retail demo-only outro screen; unreachable in full game |

## Not In The Original (removed)

| id | view | evidence | removed |
|---|---|---|---|
| `lobby_dialog_lobby_options` | Lobby Dialog — Lobby Options modal (General / Chat / Friends tabs) | the lobby has no options dialog: its Options are a page of the LAN and Internet screens (LobbyOptionsCtrl, CommonOptions.cfg's common and network frames; LanOptions.cfg adds the LAN names and broadcast port, InternetOptions.cfg the account frame and four checks) and neither its layouts (Data/WONLobby Resources CommonOptions.cfg, LanOptions.cfg, InternetOptions.cfg: frames of check boxes and combos, no tab control; their one 'Tab' is TabSelectCombo, the Default Tab preference) nor the lobby's code (ee_lobby_lobby lanview LobbyDialogKind: no options dialog kind) has a Chat or Friends options tab; the friends and ignore lists are the Internet screen's UserListTabCtrl tabs. The iced LobbyDialogs modal was never shown by the game (nothing pushed LobbyDialog::LobbyOptions; the live Options page is lan_lobby's, milestone won:host-lobby-options) | iced10: LobbyDialog::LobbyOptions, LobbyOptionsDialog, OptionsTab, its messages, its Save action and its three goldens |
| `lobby_dialog_lobby_options_chat` | Lobby Dialog — Lobby Options (Chat / Advanced Tab) | a tab of the invented Lobby Dialog — Lobby Options modal above: the toolkit has no such tab in any context: the lobby's Options page is CommonOptions.cfg's common and network frames (LanOptions.cfg adds the LAN names and broadcast port, InternetOptions.cfg the account frame and four checks); there is no Chat or Friends options tab to force, the friends list being the Internet screen's UserListTabCtrl tab | iced10 (with the modal) |
| `lobby_dialog_lobby_options_friends` | Lobby Dialog — Lobby Options (Friends / Ignore Tab) | a tab of the invented Lobby Dialog — Lobby Options modal above: the toolkit has no such tab in any context: the lobby's Options page is CommonOptions.cfg's common and network frames (LanOptions.cfg adds the LAN names and broadcast port, InternetOptions.cfg the account frame and four checks); there is no Chat or Friends options tab to force, the friends list being the Internet screen's UserListTabCtrl tab | iced10 (with the modal) |
