//! What the shell shows, read from the editor on the UI thread.

use super::*;

/// Immutable snapshot of the Scenario Editor state sent from the UI thread to the graphics thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub active_tab: EditorTab,
    pub ui_hidden: bool,
    pub hide_ui_visible: bool,
    pub hide_ui_label: String,
    pub active_player: usize,
    pub players: Vec<String>,
    pub brush_size: usize,
    pub brush_size_header: String,
    pub brush_size_labels: [String; 5],
    pub map_mode: MapMode,
    pub map_mode_labels: [String; 3],
    pub map_width_label: String,
    pub map_height_label: String,
    pub map_default_terrain_label: String,
    pub map_elevation_file_label: String,
    pub map_create_label: String,
    /// The map tab's shown controls, read while the tab shows.
    pub map_controls: Vec<MapControl>,
    pub terrain_mode: TerrainPaintMode,
    pub terrain_mode_labels: [String; 2],
    pub terrain_type_header: String,
    pub terrain_color_header: String,
    pub terrain_palette: Vec<PaletteItem>,
    pub selected_terrain: Option<u32>,
    pub terrain_thumbnails: std::sync::Arc<[Option<iced_core::image::Handle>]>,
    pub terrain_preview: Option<iced_core::image::Handle>,
    pub terrain_color_ramps: Vec<Vec<[f32; 3]>>,
    pub selected_terrain_color: Option<usize>,
    pub elevation_tool: ElevationTool,
    pub elevation_tool_labels: [String; 3],
    pub elevation_title: String,
    pub strength_title: String,
    pub strength_value_text: String,
    pub elevation_slider_value: i32,
    /// Left, top, right, bottom.
    pub elevation_slider_thumb: [i32; 4],
    pub elevation_props: Vec<PropertyRow>,
    pub unit_world_label: String,
    pub unit_players_label: String,
    pub unit_filters: UnitFilters,
    pub unit_status: std::sync::Arc<crate::editor::editor_unit::status::UnitStatus>,
    pub armor_title: String,
    pub cargo: crate::editor::editor_unit::classes::Cargo,
    pub cargo_title: String,
    pub cargo_remove: String,
    pub unit_sort_label: String,
    pub unit_sort_labels: [String; 3],
    pub unit_type_mode: UnitPalette,
    /// The rotation button's step (0..7): the straight arrow for an even step, the diagonal for an odd one, turned
    /// by `step / 2` quarter turns.
    pub unit_rotation: u32,
    /// The shown lists' windows and scroll bars (the terrain tab's two, the units tab's).
    pub list_scroll: std::collections::BTreeMap<EditorList, ListScroll>,
    pub unit_palette: Vec<PaletteItem>,
    pub selected_unit: Option<u32>,
    pub unit_props: Vec<PropertyRow>,
    pub trigger_tree: Vec<TreeNode>,
    pub selected_tree_node: Option<u32>,
    pub trigger_props: Vec<PropertyRow>,
    pub map_props: Vec<PropertyRow>,
    pub player_props: Vec<PropertyRow>,
    pub instruction_props: Vec<PropertyRow>,
    pub status_text: String,
    /// The editor form's help label, while it shows.
    pub help_popup: Option<HelpPopup>,
    pub help_text: String,
    pub minimap: MinimapSnapshot,
    pub mods: std::sync::Arc<ModPanel>,
}

pub(super) fn tr(host: &mut impl ScenarioEditorHost, id: u32) -> String {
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
    /// Reads the live Scenario Editor state from `host`. Empty live lists stay empty (no demo/placeholder data).
    pub fn read(host: &mut impl ScenarioEditorHost) -> Self {
        let active_tab = EditorTab::from_form_page(host.active_page());
        let (hide_ui_visible, hide_ui_checked) = host.hide_ui_box();
        let ui_hidden = ui_hidden(hide_ui_visible, hide_ui_checked);
        let hide_ui_label = tr(host, string_ids::IDS_HIDE_UI);
        let status_text = host.load_text();
        let help_popup = host.help_popup();
        let help_text = {
            let live = host.help_text();
            if live.is_empty() {
                host.string(active_tab.help_string_id())
            } else {
                live
            }
        };

        let ComboSnapshot { lines: players, selected } = host.players();
        let active_player = selected.filter(|&i| i < players.len()).unwrap_or(0);
        let brush_size = host.brush_size();
        let brush_size_header = tr(host, BrushRow::Header.string());
        let brush_size_labels = core::array::from_fn(|i| tr(host, BrushRow::Preset(i as u32).string()));

        let map_mode = host.map_mode();
        let map_mode_labels =
            [tr(host, string_ids::IDS_BLANK), tr(host, string_ids::IDS_RANDOM), tr(host, string_ids::IDS_SEED)];
        let map_width_label = tr(host, string_ids::IDS_MAP_WIDTH);
        let map_height_label = tr(host, string_ids::IDS_SE_MAP_MAP_HEIGHT);
        let map_default_terrain_label = tr(host, string_ids::IDS_DEFAULT_TERRAIN);
        let map_elevation_file_label = tr(host, string_ids::IDS_ELEVATION_FILE);
        let map_create_label = tr(host, string_ids::IDS_CREATE_MAP);
        let map_controls = if matches!(active_tab, EditorTab::Map) { host.map_controls() } else { Vec::new() };

        let terrain_mode = host.terrain_mode();
        let terrain_mode_labels = [tr(host, string_ids::IDS_SE_TERRAIN), tr(host, string_ids::IDS_BULLDOZER)];
        let terrain_type_header = tr(host, string_ids::IDS_TERRAIN_TYPE);
        let terrain_color_header = tr(host, string_ids::IDS_TERRAIN_COLOR);
        let terrain_palette: Vec<PaletteItem> = host
            .terrain_entries()
            .into_iter()
            .enumerate()
            .map(|(i, (name, category))| PaletteItem::new(i as u32, category, name))
            .collect();
        let selected_terrain = host
            .list_selection(EditorList::Terrain(TerrainList::Types))
            .filter(|&i| i < terrain_palette.len())
            .map(|i| i as u32)
            .or_else(|| terrain_palette.first().map(|p| p.id));
        let terrain_color_ramps = host.terrain_color_ramps();
        let selected_terrain_color =
            host.list_selection(EditorList::Terrain(TerrainList::Colours)).filter(|&i| i < terrain_color_ramps.len());

        let elevation = host.elevation();
        let elevation_tool = elevation.tool;
        let elevation_tool_labels = core::array::from_fn(|i| {
            let tool = ElevationTool::ALL[i];
            tr(host, tool.string_id())
        });
        let mut elevation_label = |row: ElevationRow, fallback: &str| {
            let text = row.text(elevation, |id| host.string(id));
            if text.is_empty() {
                fallback.to_owned()
            } else {
                text
            }
        };
        let elevation_title = elevation_label(ElevationRow::Terrain, "Terrain");
        let strength_title = elevation_label(ElevationRow::Elevation, "Elevation");
        let strength_value_text = elevation_label(ElevationRow::Value, "0");
        let elevation_slider_value = elevation.value();
        let elevation_slider_thumb = elevation.thumb();

        let mut unit_label = |id: u32, fallback: &str| {
            let label = host.string(id);
            if label.is_empty() {
                fallback.to_owned()
            } else {
                label
            }
        };
        let unit_world_label = unit_label(UnitFilter::World.string(), "World Player");
        let unit_players_label = unit_label(UnitFilter::Players.string(), "Players");
        let unit_sort_label = unit_label(string_ids::IDS_SORT, "Sort");
        let unit_sort_labels =
            std::array::from_fn(|i| unit_label(UnitFilter::SORTS[i].string(), ["Alpha", "Epoch", "Family"][i]));
        let unit_filters = host.unit_filters();
        let unit_type_mode = host.unit_palette();
        let unit_rotation = host.unit_rotation() & 7;
        let scrolled: &[EditorList] = match active_tab {
            EditorTab::Terrain => &[EditorList::Terrain(TerrainList::Types), EditorList::Terrain(TerrainList::Colours)],
            EditorTab::Units | EditorTab::Groups => &[EditorList::Units],
            _ => &[],
        };
        let list_scroll = scrolled.iter().filter_map(|&c| host.list_scroll(c).map(|l| (c, l))).collect();

        let unit_palette: Vec<PaletteItem> = host
            .list_lines(EditorList::Units)
            .into_iter()
            .enumerate()
            .map(|(i, name)| PaletteItem::new(i as u32, "", name))
            .collect();
        let selected_unit =
            host.list_selection(EditorList::Units).filter(|&i| i < unit_palette.len()).map(|i| i as u32);

        let (trigger_tree, selected_tree_node) = if matches!(active_tab, EditorTab::Triggers | EditorTab::Areas) {
            let entries = host.trigger_entries();
            let selected = entries.selected.filter(|&i| (i as usize) < entries.names.len()).map(|i| i + 1);
            let nodes = entries
                .names
                .iter()
                .enumerate()
                .map(|(i, label)| TreeNode::leaf(i as u32 + 1, label.clone()))
                .collect();
            (nodes, selected)
        } else {
            (Vec::new(), None)
        };

        let minimap = host.minimap(MINIMAP_SIZE, MINIMAP_SIZE);

        Self {
            active_tab,
            ui_hidden,
            hide_ui_visible,
            hide_ui_label,
            active_player,
            players,
            brush_size,
            brush_size_header,
            brush_size_labels,
            map_mode,
            map_mode_labels,
            map_width_label,
            map_height_label,
            map_default_terrain_label,
            map_elevation_file_label,
            map_create_label,
            map_controls,
            terrain_mode,
            terrain_mode_labels,
            terrain_type_header,
            terrain_color_header,
            terrain_palette,
            selected_terrain,
            terrain_thumbnails: host.terrain_thumbnails(),
            terrain_preview: host.terrain_preview(),
            terrain_color_ramps,
            selected_terrain_color,
            elevation_tool,
            elevation_tool_labels,
            elevation_title,
            strength_title,
            strength_value_text,
            elevation_slider_value,
            elevation_slider_thumb,
            elevation_props: Vec::new(),
            unit_world_label,
            unit_players_label,
            unit_filters,
            unit_status: host.unit_status(),
            armor_title: host.string(crate::editor::editor_unit::status::ARMOR),
            cargo: host.cargo(),
            cargo_title: host.string(string_ids::IDS_CARGO),
            cargo_remove: host.string(ee_base::string_ids::IDS_SE_REMOVE),
            unit_sort_label,
            unit_sort_labels,
            unit_type_mode,
            unit_rotation,
            list_scroll,
            unit_palette,
            selected_unit,
            unit_props: Vec::new(),
            trigger_tree,
            selected_tree_node,
            trigger_props: Vec::new(),
            map_props: Vec::new(),
            player_props: Vec::new(),
            instruction_props: Vec::new(),
            status_text,
            help_popup,
            help_text,
            minimap,
            mods: host.mods(),
        }
    }
}
