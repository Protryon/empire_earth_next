//! What the tabs show, read from the editor on the UI thread.

use super::*;

/// A shown player row of the pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRowSnapshot {
    /// The player, from 1.
    pub row: usize,
    pub title: String,
    pub color_rgb: [u8; 3],
}

/// A shown button of the options page's diplomacy grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiplomacyCell {
    pub pair: PlayerPair,
    pub allies: bool,
    /// A click or a scenario load makes the pair visible.
    pub drawn: bool,
}

/// A toolkit combo box's lines and selected line (its list's), read for the drop-down the iced combo opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComboSnapshot {
    pub lines: Vec<String>,
    pub selected: Option<usize>,
}

impl ComboSnapshot {
    /// The line the closed box shows: the first while none is selected.
    pub fn text(&self) -> &str {
        self.lines.get(self.selected.unwrap_or(0)).map_or("", String::as_str)
    }
}

/// Live data for the Players > Options & Diplomacy page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameOptionsPageSnapshot {
    pub diplomacy_title: String,
    pub options_title: String,
    pub player_count: usize,
    pub player_names: Vec<String>,
    pub unit_limit_label: String,
    pub unit_limit_text: String,
    pub per_player_label: String,
    pub per_player_text: String,
    pub wonders_label: String,
    pub wonders_text: String,
    pub check_labels: [String; Rule::ALL.len()],
    /// The diplomacy grid's shown buttons.
    pub diplomacy_cells: Vec<DiplomacyCell>,
}

/// The captions of the Instructions tab.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstructionLabels {
    pub map: String,
    pub movie: String,
    pub sound: String,
    /// Over the boxes of [`TEXT_BOXES`].
    pub texts: [String; TEXT_BOXES.len()],
    pub localization: String,
    pub import: String,
    pub export: String,
}

/// Immutable snapshot of Scenario Editor sub-dialog state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub page: Subscreen,
    pub players_tab_labels: [String; 5],
    pub max_players_label: String,
    pub all_players_label: String,
    pub set_all_players_label: String,
    pub resources_label: String,
    pub resource_col_labels: [String; 5],
    pub start_epoch_label: String,
    pub end_epoch_label: String,
    pub page2_player_label: String,
    pub page2_civ_label: String,
    pub page2_los_labels: [String; 4],
    pub ai_headers: [String; 9],
    pub player_rows: Vec<PlayerRowSnapshot>,
    /// The shown drop-down lists of the player pages or the Instructions tab.
    pub combos: BTreeMap<Combo, ComboSnapshot>,
    pub cells: BTreeMap<Cell, String>,
    /// The shown check boxes.
    pub checks: BTreeMap<Check, bool>,
    pub sliders: BTreeMap<SliderField, PlayerSlider>,
    pub game_options_page: GameOptionsPageSnapshot,
    pub instruction_labels: InstructionLabels,
    // Tech (`editor/editor_players.rs:691-733`: Player label 0x145, 4 type buttons, 2 lists, 4 arrows, 1 checkbox)
    pub tech_player_label: String,
    pub tech_unit_types_label: String,
    pub tech_enable_label: String,
    pub tech_disable_label: String,
    pub tech_type_labels: [String; 4],
    pub tech: TechPage,
    pub tech_marks: [Vec<usize>; 2],
    pub tech_display_epochs_label: String,
    /// The editor form's help label, while it shows.
    pub help_popup: Option<HelpPopup>,
}

fn tr(host: &mut impl EditorSubscreensHost, id: u32) -> String {
    let s = host.string(id);
    if s.is_empty() {
        #[cfg(test)]
        panic!("missing string table entry for IDS {id}");
        #[cfg(not(test))]
        format!("<missing:{id}>")
    } else {
        s
    }
}

impl Snapshot {
    /// Reads the live Scenario Editor sub-dialogs state from `host`. Empty live lists stay empty (no demo/placeholder data).
    pub fn read(host: &mut impl EditorSubscreensHost, sim_world: &ee_sim::World) -> Self {
        let page = match host.active_page() {
            EditorPage::Instructions => Subscreen::Instructions,
            _ => Subscreen::Players(host.players_page()),
        };
        let players_tab_labels = PlayerPage::ALL.map(|page| tr(host, page.string()));
        let mut heading = |id: u32, fallback: &str| {
            let text = host.string(id);
            if text.is_empty() {
                fallback.to_string()
            } else {
                text
            }
        };
        let page2_player_label = heading(string_ids::IDS_SE_PLAYER, "Player");
        let page2_civ_label = heading(string_ids::IDS_SE_CIVILIZATION, "Civilization");
        let page2_los_labels =
            core::array::from_fn(|k| heading(string_ids::IDS_CPU + k as u32, ["CPU", "Only", "Shared", "LOS"][k]));
        const AI_FALLBACKS: [&str; 9] = [
            "Active",
            "Cheat",
            "Attack",
            "Defend",
            "Build/Repair",
            "Explore",
            "Ignore",
            "Gather",
            "Citizen Percentage",
        ];
        let ai_headers = core::array::from_fn(|k| heading(string_ids::IDS_SE_ACTIVE + k as u32, AI_FALLBACKS[k]));

        let player_rows: Vec<_> = (1..=16)
            .filter_map(|row| {
                let color_rgb = host.player_color(row)?;
                Some(PlayerRowSnapshot { row, title: PlayerIdentity::title(row, |id| tr(host, id)), color_rgb })
            })
            .collect();

        let mut combos = Vec::new();
        let mut cells = Vec::new();
        let mut checks = BTreeMap::new();
        let mut sliders = BTreeMap::new();
        let options = host.game_options();
        match page {
            Subscreen::Players(_) => {
                combos.extend([Combo::MaxPlayers, Combo::Player]);
                for row in std::iter::once(0).chain(player_rows.iter().map(|r| r.row)) {
                    combos.extend([true, false].map(|start| Combo::Epoch(EpochField { row, start })));
                    combos.push(Combo::Civilization { row });
                    cells.extend((0..CAPPED_RESOURCES).map(|column| Cell::Resource(PlayerResource { row, column })));
                    if row != 0 {
                        combos.push(Combo::Engine { row });
                        cells.push(Cell::Name { row });
                    }
                    let flags = [PlayerFlag::CpuOnly, PlayerFlag::SharedLos]
                        .into_iter()
                        .chain((0..EE_SCREENS_SEPL_AI_COUNT).map(PlayerFlag::Ai));
                    checks.extend(flags.filter_map(|flag| {
                        let check = PlayerCheck { row, flag };
                        Some((Check::Player(check), host.player_check(check)?))
                    }));
                    sliders.insert(SliderField::Citizens { row }, host.citizens(row));
                }
                checks.extend(Rule::ALL.into_iter().map(|rule| (Check::Rule(rule), options.checks[rule as usize])));
                sliders.insert(SliderField::UnitLimit, options.population);
                sliders.insert(SliderField::Wonders, options.wonders);
            }
            Subscreen::Instructions => {
                combos.extend(MediaFile::ALL.map(Combo::Media));
                cells.extend(TEXT_BOXES.map(Cell::Text));
                cells.push(Cell::Text(TextField::Localization));
            }
        }
        let combos = combos.into_iter().filter_map(|combo| Some((combo, host.combo(combo)?))).collect();
        let cells = cells.into_iter().map(|cell| (cell, host.cell(cell))).collect();

        let grid = host.diplomacy_grid();
        let player_count = grid.as_ref().map_or(player_rows.len().max(2), |&(_, count)| count);
        let player_names = (0..player_count.saturating_sub(1).min(15))
            .map(|i| {
                let name = grid.as_ref().map(|(g, _)| g.names[i].clone()).unwrap_or_default();
                if name.is_empty() && i == 0 {
                    tr(host, string_ids::IDS_SE_HUMAN)
                } else {
                    name
                }
            })
            .collect();
        let diplomacy_cells = grid
            .iter()
            .flat_map(|(grid, count)| {
                PlayerPair::all().filter(|pair| pair.col() as usize <= *count).map(|pair| {
                    let PairStance { allies, drawn } = grid.stance(pair);
                    DiplomacyCell { pair, allies, drawn }
                })
            })
            .collect();
        const RULE_LABELS: [(u32, &str); Rule::ALL.len()] = [
            (string_ids::IDS_GAME_VICTORY_ALLOWED, "Victory Allowed"),
            (string_ids::IDS_TEAMS_LOCKED, "Teams Locked"),
            (string_ids::IDS_GAME_CHEAT_CODES, "Cheat Codes"),
            (string_ids::IDS_UNIT_IMPROVEMENTS, "Unit Improvements"),
            (string_ids::IDS_USE_CARBON_RESOURCE, "Use Carbon Resource"),
        ];
        let mut heading = |id: u32, fallback: &str| {
            let text = host.string(id);
            if text.is_empty() {
                fallback.to_string()
            } else {
                text
            }
        };
        let game_options_page = GameOptionsPageSnapshot {
            diplomacy_title: heading(string_ids::IDS_MUTUAL_DIPLOMACY_SETTINGS, "Mutual Diplomacy Settings"),
            options_title: heading(string_ids::IDS_GAME_OPTIONS, "Game Options"),
            player_count,
            player_names,
            unit_limit_label: heading(string_ids::IDS_GAME_GAME_UNIT_LIMIT, "Game Unit Limit"),
            unit_limit_text: options.population.value.to_string(),
            per_player_label: heading(string_ids::IDS_PER_PLAYER, "Per Player"),
            per_player_text: options.per_player(player_count.max(1) as u32).to_string(),
            wonders_label: heading(string_ids::IDS_WONDERS_FOR_VICTORY, "Wonders For Victory"),
            wonders_text: options.wonders.value.to_string(),
            check_labels: RULE_LABELS.map(|(id, fallback)| heading(id, fallback)),
            diplomacy_cells,
        };
        let history_label = heading(string_ids::IDS_SE_HISTORY, "History");

        Self {
            page,
            players_tab_labels,
            max_players_label: tr(host, string_ids::IDS_MAX_PLAYERS),
            all_players_label: tr(host, string_ids::IDS_ALL_PLAYERS),
            set_all_players_label: tr(host, string_ids::IDS_SET_ALL_PLAYERS),
            resources_label: tr(host, string_ids::IDS_LOBBY_RESOURCES),
            resource_col_labels: core::array::from_fn(|i| tr(host, string_ids::IDS_RESOURCE_NAME_FIRST + i as u32)),
            start_epoch_label: tr(host, string_ids::IDS_START_EPOCH),
            end_epoch_label: tr(host, string_ids::IDS_END_EPOCH),
            page2_player_label,
            page2_civ_label,
            page2_los_labels,
            ai_headers,
            player_rows,
            combos,
            cells,
            checks,
            sliders,
            game_options_page,
            instruction_labels: InstructionLabels {
                map: tr(host, string_ids::IDS_SCEN_INST),
                movie: tr(host, string_ids::IDS_MOVIE),
                sound: tr(host, string_ids::IDS_INST_SOUND_OVER),
                texts: [
                    tr(host, string_ids::IDS_SCENARIO_INSTRUCTIONS),
                    tr(host, string_ids::IDS_SE_HINTS),
                    history_label,
                ],
                localization: tr(host, string_ids::IDS_LOCALIZATION_TEXT_FILE_NAME),
                import: tr(host, string_ids::IDS_IMPORT),
                export: tr(host, string_ids::IDS_EXPORT),
            },
            tech_player_label: tr(host, string_ids::IDS_SE_PLAYER),
            tech_unit_types_label: tr(host, string_ids::IDS_UNIT_TYPES),
            tech_enable_label: tr(host, string_ids::IDS_ENABLE_TECHNOLOGIES),
            tech_disable_label: tr(host, string_ids::IDS_DISABLE_TECHNOLOGIES),
            tech_type_labels: TechFilter::ALL.map(|filter| tr(host, filter.string())),
            tech: host.tech_page(),
            tech_marks: if page == Subscreen::Players(PlayerPage::Tech) {
                Side::ALL.map(|side| host.tech_marks(side, sim_world))
            } else {
                Default::default()
            },
            tech_display_epochs_label: tr(host, string_ids::IDS_DISPLAY_EPOCHS),
            help_popup: host.help_popup(),
        }
    }
}
