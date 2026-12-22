# Retired screen operations

This is a source inventory before the [migration](ownership-plan.md#implementation-results). Line numbers refer to the working tree during the physics migration after `413e1b53ad`, relative to `crates/ee_game/src`. A producer means a non-test call site. It does not guarantee runtime coverage.

The five entry adapters were menus, campaign editor, post-game, civilization choice and lobby. The table covers 98 names across 95 match arms. Ten had already moved to `MenuEffect`. The four arm prefixes identify `game_calls::call` (G), `game_calls_more::call` (M), `screens_calls::call` (S) and `screens_calls::root` (R). The last column records the immediate dependency before extraction.

```text
Owners and source lines
  Rows below give the producer or encoding site. For LobbyCall the line is in host_fields, not the control model. References in imports, tests and documentation are excluded. OP_ names expand to EE_SCREENS_OP_..., all others to EE_SCREENS_GAME_....
  lobby     lobby/lobby_form.rs  (19 names including shared)
  hud       hud/main_game.rs  (18 names including shared)
  post      menu/post_game.rs  (7 names including shared)
  options   menu/main_game_options.rs  (8 names including shared)
  scenario  menu/scenario_screens.rs  (12 names including shared)
  campaign  menu/campaign_editor.rs  (3 names including shared)
  chat      menu/chat_ffi.rs  (4 names including shared)
  splash    menu/splash.rs  (1 names including shared)
  dip       menu/diplomacy.rs  (1 names including shared)
  civ       civilization/civ_choice_ffi.rs  (3 names including shared)
  save      menu/save_load.rs  (5 names including shared)
  settings  menu/settings_form.rs  (17 names including shared)
  open      lobby/lobby_form_ffi.rs  (1 names including shared)

Arm   ID    Name                        Producer(s)                                Inputs                 Immediate host dependencies
G181  0x1e5 LE_APPLY_SAVED              lobby:471                                  sim_world              crate::lobby::lobby_calls::apply_saved
G185  0x153 VIEW                        settings:610                               none                   set_game_view
G190  0x159 TEST_SOUND                  settings:1032                              a                      sound_object sound_load_media sound_play
G198  0x15a WINDOW_MODE                 settings:995                               none                   game_window game_window_os settings_window_mode window_set_fixed_size window_set_fullscreen display_logical_size window_set_size
G219  0x00a CIV_BUILDER                 retired via MenuEffect                     none                   new_civilization
G223  0x00c LOBBY_BEGIN                 retired via MenuEffect                     sim_world              begin_random_map
G227  0x172 OP_POST_EVENT               save:372,375 options:250,255,274 scenario:509,523,570 campaign:697 chat:70 civ:116 open:80 a                      screen_event_new post_event event_dereference
G233  0x178 PAUSE_SERVER                save:340,353                               none                   server_dynamic server_paused server_pause post_pause_information
G242  0x189 SI_SET_FLAG                 scenario:485,498,499,558,581               a,b                    intro_set_flag
G254  0x191 SI_PLAY_SOUND               scenario:520                               a                      intro_get_sound sound_set_latency load_sound sound_register_one_shot spec_file in_folder
G266  0x195 SI_START_GAME               scenario:585                               a,sim_world,world_cell options_write_lock options_write_unlock options_set_defaults options_set_load_type options_campaign_difficulty options_campaign_name options_campaign_checksum options_campaign_scenario options_campaign_first_map load_scenario_name_from_intro options_map_type_from_intro options_set_multiplayer server_stop_ping server_set_load_state set_local_player_out send_scenario_start_loading new_local_server with_lobby_options
G297  0x19a CS_SET_DIFFICULTY           scenario:448                               a,sim_world            campaign_set_difficulty set_difficulty_level set_difficulty_level2 options_write_lock options_write_unlock options_set_difficulty with_lobby_options
G312  0x1c0 LE_LOCK                     lobby:448                                  a,sim_world            options_read_lock options_read_unlock options_write_lock options_write_unlock
G321  0x1c5 LE_DIFFICULTY_LEVELS        lobby:474                                  a                      set_difficulty_level set_difficulty_level2
G326  0x1d6 LE_REMOVE_HOST              lobby:486                                  sim_world              remove_player_new post_action action_dereference
G332  0x1d7 LE_LOBBY_REJOIN             lobby:483                                  none                   lobby_net lobby_clear_game_list lobby_rejoin_room
G341  0x1d9 LE_START_SERVER             lobby:478                                  a,b                    lobby_info_reset lobby_start_time_now server_allow_new_players server_set_game_state server_set_load_responses lobby_net lobby_info_load lobby_info_flags lobby_info_set_flags lobby_info_set_players lobby_info_set_humans lobby_info_store server_stop_ping server_reset_xfer server_set_load_state
G362  0x1dd LE_FULL_PLAYER              lobby:473                                  a,sim_world            send_full_player
G368  0x1e0 LE_FIND_GENERATOR           lobby:461                                  a,sim_world            find_generator crate::lobby::lobby_calls::options_of
G374  0x1e3 LE_XFER                     lobby:467                                  a,b                    lobby_has_file server_abort_xfer server_xfer_lobby_file
G384  0x202 GO_TO_EDITOR                options:246                                world_cell             physics_post post_enter_scenario_editor post_pause_information
G392  0x203 GO_USER_PAUSE               hud:337 options:260                        sim_world              user_pause_new post_action action_dereference
G399  0x206 GO_TO_SCENARIO_LOAD         options:211                                sim_world              form_music form_set_music manager_pop manager_swap server_dynamic server_pause post_pause_information intro_set_flag save_main_game_form
M64  0x212 MG_CLEAR_GHOSTS             hud:281,342                                form,sim_world         sc_mg_clear_ghosts
M68  0x218 MG_DUMP_MEDIA               hud:292                                    a,b,sim_world,world_cell spec_new spec_set_volume_startup spec_set_directory_startup spec_set_file spec_delete_file spec_create spec_fopen_append add_chat_log world_dump_media spec_close spec_delete
M88  0x21f MG_SHIFT                    hud:309                                    a,sim_world            send_enter_shift send_exit_shift
M96  0x223 MG_TO_EDITOR                hud:328                                    form,sim_world,world_cell protocol_clear sc_mg_clear_ghosts protocol_load world_move_player_to_editor physics_post post_enter_scenario_editor post_pause_information
M108  0x224 MG_QUICK_SAVE               hud:256                                    none                   time_of_day saved_game_extension settings_set_last_quick_save preferences_save send_save_to_all
M133  0x22e MG_FOLLOW_LEAD              hud:386                                    a,sim_world,world_cell current_lead_unit_id world_unit camera_follow camera_set_changed
M142  0x236 MG_SELECTED_COMMAND         hud:216,238                                a,sim_world            main_group_selected_unit unit_has_complex unit_has_class unit_class_command
M149  0x23a MG_SET_FORMATION            hud:240                                    a,sim_world            send_change_formation main_form_group_disable main_form_background_visible selected_group_take_formation
M159  0x2fc PGS_REJOIN                  post:427                                   none                   lobby_net lobby_rejoin_room
M165  0x2fd PGS_CAMPAIGN_SETUP          post:383                                   none                   pgs_campaign_first_from_civ pgs_campaign_description pgs_campaign_is_demo pgs_campaign_is_learning pgs_campaign_set_all_open
M172  0x2fe PGS_CAMPAIGN_CLEAR          post:406                                   none                      pgs_campaign_set_name pgs_campaign_set_first pgs_campaign_set_description
M179  0x300 SS_LOCK                     splash:56,59                               a,sim_world            lobby_options_read_lock lobby_options_read_unlock
M188  0x2c8 PDCS_REQUEST                civ:90                                     sim_world,world_cell   civ_request_new comms_multiplayer send_to_server civ_request_execute message_dereference
M199  0x1e6 LE_RANDOM_MAP_OPTIONS       lobby:489                                  sim_world              lobby_copy_exists lobby_copy_new lobby_copy_from_options lobby_copy_clear_load_type options_from_lobby_copy
S61  0x265 HK_SHIFT                    dip:352                                    none                   key_shift_value
S63  0x24a OP_CH_MOUSE_INSIDE          chat:64                                    form                   sc_ch_mouse_inside
S64  0x250 CL_UNPAUSE                  chat:69                                    none                   sc_cl_unpause
S69  0x213 MG_CLEAR_GATE_GHOSTS        hud:284                                    form,sim_world         sc_mg_clear_gate_ghosts
S73  0x214 MG_SET_UI_STATE             hud:183,312                                form,a,sim_world       sc_mg_set_ui_state
S77  0x215 MG_POINTER                  hud:184                                    a                      sc_mg_pointer
S81  0x219 MG_SHOW_DIALOG              hud:294,345                                none                   sc_mg_show_dialog
S82  0x21b MG_ENTITY_GROUP             hud:297                                    form,a,sim_world       sc_mg_entity_group
S86  0x22c MG_SET_HIDDEN_MODE          hud:378                                    a                      sc_mg_set_hidden_mode
S90  0x22d MG_MARK_HIDDEN_MOVED        hud:381                                    sim_world              sc_units_first sc_unit_complex sc_complex_can_be_hidden sc_complex_mark_moved sc_unit_next
S102  0x230 MG_SET_CAMERA_MODE          hud:394                                    a,sim_world,world_cell sc_mg_set_camera_mode
S106  0x231 MG_ZOOM_STYLE               hud:396                                    sim_world              sc_mg_zoom_style
S111  0x2d0 PGS_SET_PAGE                post:422,434                               a                      sc_pgs_set_page
S115  0x2f6 PGS_PROTOCOL                post:365                                   none                   sc_pgs_protocol
S119  0x2f9 PGS_SCI_DELETE              post:423                                   none                   crate::menu::sci_calls::get crate::menu::sci_calls::delete_objects
S124  0x2fb PGS_SAVE                    post:426                                   none                   sc_preferences_save
S129  0x2c0 PDCS_PAUSE                  civ:103                                     none                   world_pause
S134  0x004 SINGLE                      retired via MenuEffect                     none                   sc_game_state_multiplayer
S134  0x005 MULTI                       retired via MenuEffect                     none                   sc_game_state_multiplayer
S139  0x007 DELETE_WON                  retired via MenuEffect                     none
S140  0x1c2 LE_PLAYER_INFO              lobby:451                                  a,b,cc                 sc_send_player_information
S148  0x1c3 LE_SEND_OPTION              lobby:475                                  a,b                    sc_send_game_option
S152  0x1da LE_START_LOADING            lobby:481                                  a,b                    sc_send_start_loading
R165  0x135 OP_RESIZE_MENU              settings:996                               sim_world              rc_resize_menu
R169  0x136 OP_SRAND_TIME               lobby:479 settings:876                     none                   rc_srand_time
R173  0x137 OP_RAND                     lobby:480 settings:1031                    none                   rc_rand
R174  0x145 UI_MUSIC_VOLUME             settings:395,405,801,895,986               a                      rc_ui_music_volume
R178  0x14a MUSIC_START                 settings:402                               none                   rc_music_start
R182  0x14b MUSIC_STOP                  settings:396                               none                   rc_music_stop
R186  0x14c MOUSE_SENSITIVITY           settings:677,834,903                       a                      rc_mouse_sensitivity
R190  0x14d LEFT_HANDED                 settings:681,844,904                       a                      rc_left_handed
R194  0x14f PAUSE                       chat:67 settings:949 options:155           none                   world_pause
R198  0x154 MIP_FILTER                  settings:651                               a                      rc_mip_filter
R202  0x155 TEXTURE_RESOLUTION          settings:661                               a                      rc_texture_resolution
R206  0x156 AMBIENT                     settings:670                               a                      rc_ambient
R210  0x157 SAVE                        settings:686                               none                   sc_preferences_save
R212  0x15d SCREEN_COUNT                settings:706                               a                      rc_display_rasterizers rc_display_screens
R219  0x002 EXTERNAL_LOBBY              retired via MenuEffect                     none                   rc_external_lobby
R223  0x006 DELETE_EDITOR               retired via MenuEffect                     sim_world              tp_ui_manager rc_delete_editor
R223  0x008 CREATE_EDITOR               campaign:645                               sim_world              tp_ui_manager rc_create_editor
R223  0x009 START_EDITOR                campaign:646                               sim_world              tp_ui_manager rc_start_editor
R232  0x00b FORGET_MAIN_FORM            retired via MenuEffect                     none                   rc_forget_main_form
R236  0x00d LOBBY_END                   retired via MenuEffect                     sim_world              lobby_options_write_unlock
R240  0x00e SHOW_SINGLE_PLAYER          scenario:288                               sim_world              rc_show_single_player
R244  0x00f CAMPAIGN_ALL_OPEN           retired via MenuEffect                     a                      rc_campaign_all_open
R249  0x17a SAVE_SEND                   save:282                                   sim_world              rc_save_send
R253  0x17b SAVE_POST                   save:292                                   sim_world              rc_save_post
R257  0x17d OPEN_SAVED_MAIN_FORM        save:405                                   sim_world              mf_user_paused world_pause rc_open_saved_main_form
R268  0x18a SI_BLINK_OFF                scenario:497                               none                   crate::menu::sci_calls::get crate::menu::sci_calls::set_blinking
R273  0x18d SI_OPEN_MAP                 scenario:531,565                           none                   crate::menu::sci_calls::get crate::menu::sci_calls::open_map
R277  0x18f SI_OPEN_SOUND               scenario:518,533,566                       none                   crate::menu::sci_calls::get crate::menu::sci_calls::open_sound
R281  0x193 SI_GET_SCENARIO             scenario:576                               none                   rc_si_get_scenario
R282  0x194 SI_POST_LOAD                scenario:580                               none                   rc_si_post_load
R286  0x196 CAMPAIGN_UPDATE_CHECKSUM    scenario:306,320                           sim_world              rc_campaign_update_checksum
R291  0x1c4 LE_SET_OPTION               lobby:468                                  a,b,sim_world          lobby_set_option
R295  0x1d5 LE_DISCONNECT               lobby:485                                  none                   rc_le_disconnect
R299  0x1db LE_SAVE_LAST_OPTIONS        lobby:482                                  sim_world              rc_le_save_last_options
R303  0x1df LE_RULE                     lobby:449                                  a,b                    rc_le_rule
R305  0x204 GO_REQUEST_PAUSE            options:262                                none                   rc_go_request_pause
R309  0x207 GO_BRIEFING                 options:281                                sim_world              crate::ui_runtime::ui_helpers::display_scenario_intro
R313  0x209 GO_EXIT                     options:290                                sim_world              rc_go_exit
```
