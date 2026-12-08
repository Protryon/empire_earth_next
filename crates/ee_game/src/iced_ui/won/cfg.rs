//! Pure safe Rust parser for Empire Earth's WON Lobby `.cfg` skin and layout files
//! (`Data/WONLobby Resources/*.cfg`).
//!
//! Parses `Define:` / `Redefine:` macros, `ColorScheme`, `WONSkin` 9-slice borders, and screen/dialog
//! `Layout:` / `SizeAtLeast:` / `AddColumn:` / `TextItem:` directives directly from the game's `.cfg`
//! files — 100% safe Rust and zero runtime dependency on `ee_won_gui`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced_core::Color;

use crate::iced_ui::theme::DESIGN;

/// A parsed `Key: Value` directive inside a `.cfg` file or block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CfgDirective {
    pub key: String,
    pub value: String,
}

/// A parsed nested block (`Type [Name] [: Base] { ... }`) inside a `.cfg` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CfgBlock {
    pub kind: String,
    pub name: String,
    pub base: Option<String>,
    pub directives: Vec<CfgDirective>,
    pub children: Vec<CfgBlock>,
}

impl CfgBlock {
    /// Finds the first direct child block whose `name` (or `kind` when `name` is empty) matches `target`
    /// case-insensitively.
    pub fn child(&self, target: &str) -> Option<&CfgBlock> {
        self.children.iter().find(|c| {
            let label = if c.name.is_empty() { &c.kind } else { &c.name };
            label.eq_ignore_ascii_case(target)
        })
    }

    /// Returns the last directive value matching `key` (case-insensitive) in this block.
    pub fn directive(&self, key: &str) -> Option<&str> {
        self.directives.iter().rev().find(|d| d.key.eq_ignore_ascii_case(key)).map(|d| d.value.as_str())
    }

    /// Iterates over all directive values matching `key` (case-insensitive) in source order.
    pub fn directives_named<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.directives.iter().filter(move |d| d.key.eq_ignore_ascii_case(key)).map(|d| d.value.as_str())
    }

    /// Finds a `Layout:` directive targeting `component` whose flags contain `flag` (case-insensitive).
    pub fn layout_rule(&self, component: &str, flag: &str) -> Option<LayoutRule> {
        self.directives_named("Layout")
            .filter_map(parse_layout_rule)
            .find(|r| r.target.eq_ignore_ascii_case(component) && r.flags.iter().any(|f| f.eq_ignore_ascii_case(flag)))
    }
}

/// A parsed `Layout: Target, Flags, Ref [, dx, dy, dw, dh]` directive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutRule {
    pub target: String,
    pub flags: Vec<String>,
    pub reference: String,
    pub offsets: Vec<String>,
}

impl LayoutRule {
    /// Parses the `i`-th numeric offset (`dx=0, dy=1, dw=2, dh=3`), returning `0` when omitted.
    pub fn offset_i32(&self, index: usize) -> Option<i32> {
        let Some(raw) = self.offsets.get(index) else { return Some(0) };
        let s = raw.trim();
        if s.is_empty() {
            return Some(0);
        }
        s.parse::<i32>().ok()
    }
}

fn parse_layout_rule(value: &str) -> Option<LayoutRule> {
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    if parts.len() < 3 {
        return None;
    }
    let flags = parts[1].split_whitespace().map(str::to_owned).collect();
    let offsets = parts[3..].iter().map(|s| (*s).to_owned()).collect();
    Some(LayoutRule { target: parts[0].to_owned(), flags, reference: parts[2].to_owned(), offsets })
}

/// A parsed `.cfg` document: top-level blocks, directives, and expanded `Define:` macros.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CfgDoc {
    pub root: CfgBlock,
    pub defines: HashMap<String, String>,
}

impl CfgDoc {
    /// Parses a WON `.cfg` text document, expanding `//` comments, `\` continuations, and `$Var$` defines.
    pub fn parse(src: &str) -> Result<Self, String> {
        let joined = strip_comments_and_join(src);
        let tokens = tokenize_cfg(&joined)?;
        let mut defines = HashMap::new();
        let mut pos = 0usize;
        let root = parse_block_body(&tokens, &mut pos, &mut defines, false)?;
        Ok(CfgDoc { root, defines })
    }

    /// Reads and parses a `.cfg` file under `base` (case-insensitive lookup on Linux).
    pub fn load_file(base: &Path, rel: &str) -> Result<Self, String> {
        let path = find_cfg_file(base, rel).ok_or_else(|| format!("missing WON .cfg file: {rel}"))?;
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Looks up a `Define:` value (case-insensitive).
    pub fn define(&self, name: &str) -> Option<&str> {
        self.defines.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Case-insensitive file lookup under `base` (matches `find_won_file` in `skin.rs`).
pub(super) fn find_cfg_file(base: &Path, rel: &str) -> Option<PathBuf> {
    let direct = base.join(rel);
    if direct.is_file() {
        return Some(direct);
    }
    let mut cur = base.to_path_buf();
    for part in rel.split('/') {
        let next = cur.join(part);
        if next.exists() {
            cur = next;
            continue;
        }
        let entries = std::fs::read_dir(&cur).ok()?;
        let found = entries.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))?;
        cur = found.path();
    }
    cur.is_file().then_some(cur)
}

/// Strips `//` line comments (outside double-quoted strings) and joins `\` line continuations.
fn strip_comments_and_join(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut pending_cont = false;
    for raw_line in src.lines() {
        let mut line = String::with_capacity(raw_line.len());
        let mut in_quotes = false;
        let bytes = raw_line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'"' {
                in_quotes = !in_quotes;
                line.push('"');
                i += 1;
            } else if !in_quotes && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                break;
            } else {
                // Safe UTF-8 slice: advance by char
                let ch = raw_line[i..].chars().next().unwrap_or('\0');
                line.push(ch);
                i += ch.len_utf8();
            }
        }
        let trimmed_end = line.trim_end();
        if let Some(without_slash) = trimmed_end.strip_suffix('\\') {
            if pending_cont {
                out.push(' ');
            }
            out.push_str(without_slash.trim());
            pending_cont = true;
        } else {
            if pending_cont {
                out.push(' ');
                out.push_str(trimmed_end.trim_start());
                pending_cont = false;
            } else {
                out.push_str(trimmed_end);
            }
            out.push('\n');
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CfgToken {
    LBrace,
    RBrace,
    Stmt(String),
}

/// Splits a comment-stripped `.cfg` into `{`, `}`, and individual statements (split on newlines and `;`).
fn tokenize_cfg(src: &str) -> Result<Vec<CfgToken>, String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let flush = |cur: &mut String, tokens: &mut Vec<CfgToken>| {
        let trimmed = cur.trim();
        if !trimmed.is_empty() {
            tokens.push(CfgToken::Stmt(trimmed.to_owned()));
        }
        cur.clear();
    };
    for ch in src.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                cur.push(ch);
            }
            '{' if !in_quotes => {
                flush(&mut cur, &mut tokens);
                tokens.push(CfgToken::LBrace);
            }
            '}' if !in_quotes => {
                flush(&mut cur, &mut tokens);
                tokens.push(CfgToken::RBrace);
            }
            '\n' | ';' if !in_quotes => {
                flush(&mut cur, &mut tokens);
            }
            _ => cur.push(ch),
        }
    }
    flush(&mut cur, &mut tokens);
    Ok(tokens)
}

fn expand_defines(input: &str, defines: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('$') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('$') {
            let var = &after[..end];
            if let Some((_, val)) = defines.iter().find(|(k, _)| k.eq_ignore_ascii_case(var)) {
                out.push_str(val);
            } else {
                out.push('$');
                out.push_str(var);
                out.push('$');
            }
            rest = &after[end + 1..];
        } else {
            out.push('$');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn parse_block_header(header: &str) -> (String, String, Option<String>) {
    let (lhs, base) = match header.split_once(':') {
        Some((a, b)) => (a.trim(), Some(b.trim().to_owned())),
        None => (header.trim(), None),
    };
    let mut parts = lhs.split_whitespace();
    let kind = parts.next().unwrap_or("").to_owned();
    let name = parts.collect::<Vec<_>>().join(" ");
    (kind, name, base)
}

fn parse_block_body(
    tokens: &[CfgToken],
    pos: &mut usize,
    defines: &mut HashMap<String, String>,
    expect_rbrace: bool,
) -> Result<CfgBlock, String> {
    let mut block = CfgBlock::default();
    while *pos < tokens.len() {
        match &tokens[*pos] {
            CfgToken::RBrace => {
                *pos += 1;
                if expect_rbrace {
                    return Ok(block);
                }
                return Err("unexpected `}` at top level".to_owned());
            }
            CfgToken::LBrace => {
                *pos += 1;
                let anon = parse_block_body(tokens, pos, defines, true)?;
                block.children.push(anon);
            }
            CfgToken::Stmt(stmt) => {
                let next_is_lbrace = matches!(tokens.get(*pos + 1), Some(CfgToken::LBrace));
                let expanded = expand_defines(stmt, defines);
                *pos += 1;
                if next_is_lbrace {
                    *pos += 1; // consume `{`
                    let (kind, name, base) = parse_block_header(&expanded);
                    let mut child = parse_block_body(tokens, pos, defines, true)?;
                    child.kind = kind;
                    child.name = name;
                    child.base = base;
                    block.children.push(child);
                } else if let Some((k, v)) = expanded.split_once(':') {
                    let key = k.trim();
                    let val = v.trim();
                    if key.eq_ignore_ascii_case("Define") || key.eq_ignore_ascii_case("Redefine") {
                        if let Some((dname, dval)) = val.split_once(char::is_whitespace) {
                            defines.insert(dname.trim().to_owned(), dval.trim().to_owned());
                        }
                    }
                    block.directives.push(CfgDirective { key: key.to_owned(), value: val.to_owned() });
                }
            }
        }
    }
    if expect_rbrace {
        return Err("unclosed `{` block".to_owned());
    }
    Ok(block)
}

// ---- typed value parsers

/// Parsed 9-slice border spec (`l, t, r, b [, tile_horz, tile_vert]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CfgBorders {
    pub edges: [u32; 4],
    pub tile_horz: bool,
    pub tile_vert: bool,
}

pub fn parse_borders(raw: &str) -> Result<CfgBorders, String> {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
    if parts.len() < 4 {
        return Err(format!("expected at least 4 border values, got `{raw}`"));
    }
    let u = |i: usize| parts[i].parse::<u32>().map_err(|_| format!("invalid border integer `{}`", parts[i]));
    let b = |i: usize| parts.get(i).is_some_and(|s| s.eq_ignore_ascii_case("true"));
    Ok(CfgBorders { edges: [u(0)?, u(1)?, u(2)?, u(3)?], tile_horz: b(4), tile_vert: b(5) })
}

pub fn parse_hex_color(raw: &str) -> Result<Color, String> {
    let hex = raw.trim().trim_start_matches("0x").trim_start_matches('#');
    if hex.len() != 6 {
        return Err(format!("expected 6-digit hex color, got `{raw}`"));
    }
    let val = u32::from_str_radix(hex, 16).map_err(|_| format!("invalid hex color `{raw}`"))?;
    Ok(Color::from_rgb8(((val >> 16) & 0xFF) as u8, ((val >> 8) & 0xFF) as u8, (val & 0xFF) as u8))
}

fn parse_f32_pair(raw: &str) -> Result<[f32; 2], String> {
    let mut parts = raw.split(',').map(str::trim);
    let a = parts
        .next()
        .ok_or_else(|| format!("missing first number in `{raw}`"))?
        .parse::<f32>()
        .map_err(|_| format!("invalid float in `{raw}`"))?;
    let b = parts
        .next()
        .ok_or_else(|| format!("missing second number in `{raw}`"))?
        .parse::<f32>()
        .map_err(|_| format!("invalid float in `{raw}`"))?;
    Ok([a, b])
}

fn parse_f32_single(raw: &str) -> Result<f32, String> {
    raw.trim().parse::<f32>().map_err(|_| format!("invalid float `{raw}`"))
}

// ---- parsed skin & geometry tables

/// Natural pixel dimensions of the root-chrome artwork needed to solve `RootScreen.cfg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WonImageSizes {
    pub game_logo: [u32; 2],
    pub sierra_logo: [u32; 2],
    pub default_banner: [u32; 2],
}

/// Skin borders and palette parsed from `_LobbySkin.cfg`.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct WonCfgSkin {
    pub push_button_borders: CfgBorders,
    pub tab_button_borders: CfgBorders,
    pub header_button_borders: CfgBorders,
    pub tab_frame_borders: CfgBorders,
    pub combo_button_borders: CfgBorders,
    pub dialog_back_borders: CfgBorders,
    pub dialog_view_area: [f32; 4],
    pub tab_bar_overlap: f32,
    pub tab_horz_offset: f32,
    pub text_normal: Color,
    pub text_active: Color,
    pub text_disabled: Color,
    pub hilight_bg: Color,
    pub border_face: Color,
    pub border_light: Color,
    pub border_shadow: Color,
    pub border_dark: Color,
}

impl WonCfgSkin {
    /// Parses `_LobbySkin.cfg` into typed border and color definitions.
    pub fn from_doc(doc: &CfgDoc) -> Result<Self, String> {
        let req_def = |name: &str| doc.define(name).ok_or_else(|| format!("_LobbySkin.cfg missing `Define: {name}`"));
        let scheme =
            doc.root.child("ColorScheme").ok_or_else(|| "_LobbySkin.cfg missing `ColorScheme` block".to_owned())?;
        let req_color = |key: &str| {
            let v = scheme.directive(key).ok_or_else(|| format!("ColorScheme missing `{key}`"))?;
            parse_hex_color(v)
        };
        let won_skin = doc.root.child("WONSkin").ok_or_else(|| "_LobbySkin.cfg missing `WONSkin` block".to_owned())?;
        let tab_ctrl = won_skin.child("TabCtrl").ok_or_else(|| "WONSkin missing `TabCtrl` block".to_owned())?;
        let tab_bar_overlap = parse_f32_single(
            tab_ctrl.directive("TabBarOverlap").ok_or_else(|| "TabCtrl missing `TabBarOverlap`".to_owned())?,
        )?;
        let tab_horz_offset = parse_f32_single(
            tab_ctrl.directive("TabHorzOffset").ok_or_else(|| "TabCtrl missing `TabHorzOffset`".to_owned())?,
        )?;
        let view_area = parse_borders(req_def("DialogBackViewArea")?)?;
        let menu_btn = won_skin.child("MenuButton").ok_or_else(|| "WONSkin missing `MenuButton` block".to_owned())?;
        let btn_color = |state: &str| -> Result<Color, String> {
            let line = menu_btn
                .directives_named("ButtonState")
                .find(|s| s.split(',').next().is_some_and(|st| st.trim().eq_ignore_ascii_case(state)))
                .ok_or_else(|| format!("MenuButton missing `ButtonState: {state}`"))?;
            let hex =
                line.split(',').nth(2).ok_or_else(|| format!("MenuButton `ButtonState: {state}` missing color"))?;
            parse_hex_color(hex)
        };
        Ok(WonCfgSkin {
            push_button_borders: parse_borders(req_def("PushButtonBorders")?)?,
            tab_button_borders: parse_borders(req_def("TabButtonBorders")?)?,
            header_button_borders: parse_borders(req_def("HeaderButtonBorders")?)?,
            tab_frame_borders: parse_borders(req_def("TabFrameBorders")?)?,
            combo_button_borders: parse_borders(req_def("ComboButtonBorders")?)?,
            dialog_back_borders: parse_borders(req_def("DialogBackBorders")?)?,
            dialog_view_area: [
                view_area.edges[0] as f32,
                view_area.edges[1] as f32,
                view_area.edges[2] as f32,
                view_area.edges[3] as f32,
            ],
            tab_bar_overlap,
            tab_horz_offset,
            text_normal: btn_color("Normal")?,
            text_active: btn_color("Pressed")?,
            text_disabled: btn_color("Disabled")?,
            hilight_bg: req_color("Hilight")?,
            border_face: req_color("3DFace")?,
            border_light: req_color("3DHilight")?,
            border_shadow: req_color("3DShadow")?,
            border_dark: req_color("3DDarkShadow")?,
        })
    }
}

/// Solved `1024x768` rectangles for the shared WON root chrome (`RootScreen.cfg` + `LanScreen.cfg`).
#[derive(Clone, Debug, PartialEq)]
pub struct RootChromeLayout {
    pub tab_frame: [f32; 4],
    pub tab_bg: [f32; 4],
    pub top_tab_x: [[f32; 2]; 5],
    pub top_tab_inactive_x: [[f32; 2]; 5],
    pub top_tab_active_y: [f32; 2],
    pub top_tab_inactive_y: [f32; 2],
    pub game_logo: [f32; 4],
    pub sierra_logo: [f32; 4],
    pub lower_banner_frame: [f32; 4],
    pub lower_banner: [f32; 4],
    pub lower_divider: [f32; 4],
    pub back_button: [f32; 4],
}

/// Solved `1024x768` rectangles for the LAN server list (`ServerListCtrl.cfg`) and dialogs (`CreateGameDialog.cfg`).
#[derive(Clone, Debug, PartialEq)]
pub struct LanLobbyLayout {
    pub list_frame: [f32; 4],
    pub list_header: [f32; 4],
    pub list_body: [f32; 4],
    pub list_summary: [f32; 4],
    pub player_name: [f32; 4],
    pub btn_join: [f32; 4],
    pub btn_host: [f32; 4],
    pub btn_refresh: [f32; 4],
    pub col_icon_w: f32,
    pub col_skill_w: f32,
    pub col_address_w: f32,
    pub col_players_w: f32,
    pub col_ping_w: f32,
    pub create_modal: [f32; 4],
    pub password_modal: [f32; 4],
}

/// Solved `1024x768` rectangles for the Staging Room (`GameStagingCtrl.cfg`, `GameOptionsCtrl.cfg`,
/// `PlayerOptionsCtrl.cfg`, `GameUserListCtrl.cfg`, `ChatCtrl.cfg`).
#[derive(Clone, Debug, PartialEq)]
pub struct StagingLayout {
    pub game_label: [f32; 4],
    pub chat_log: [f32; 4],
    pub chat_input_box: [f32; 4],
    pub chat_input: [f32; 4],
    pub chat_send: [f32; 4],
    pub start_btn: [f32; 4],
    pub leave_btn: [f32; 4],
    pub user_list: [f32; 4],
    pub kick_btn: [f32; 4],
    pub bottom_tab_0: [f32; 4],
    pub bottom_tab_1: [f32; 4],
    pub bottom_frame: [f32; 4],
    pub options_col1_x: f32,
    pub options_col2_x: f32,
    pub options_col3_x: f32,
    pub options_y0: f32,
    pub options_row_step: f32,
    pub options_check_y0: f32,
    pub options_check_step: f32,
    pub player_name_w: f32,
    pub player_header_y: f32,
    pub player_row_y0: f32,
    pub player_row_step: f32,
    pub citizen_values: Vec<u8>,
}

/// Dialog frame padding and layout gaps parsed from `GenericDialog.cfg`, `OkCancelDialog.cfg`, `StatusDialog.cfg`.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct DialogChromeLayout {
    pub left_pad: f32,
    pub top_pad: f32,
    pub right_pad: f32,
    pub bottom_pad: f32,
    pub title_dx: f32,
    pub title_dy: f32,
    pub close_dx: f32,
    pub sep_h: f32,
    pub body_top_gap: f32,
    pub btn_top_gap: f32,
    pub ok_cancel_gap: f32,
}

/// Complete parsed WON Lobby skin and layout geometry loaded from `Data/WONLobby Resources/*.cfg`.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct WonCfgLayout {
    pub skin: WonCfgSkin,
    pub root: RootChromeLayout,
    pub lan: LanLobbyLayout,
    pub staging: StagingLayout,
    pub dialog: DialogChromeLayout,
}

impl WonCfgLayout {
    /// Loads and solves all WON Lobby `.cfg` files from `base` (e.g. `Data/WONLobby Resources`).
    /// Fails loudly with a descriptive error if any required `.cfg` file or directive is missing.
    pub fn load_from_dir(base: &Path, img_sizes: WonImageSizes) -> Result<Self, String> {
        let skin_doc = CfgDoc::load_file(base, "_LobbySkin.cfg")?;
        let root_doc = CfgDoc::load_file(base, "RootScreen.cfg")?;
        let lan_doc = CfgDoc::load_file(base, "LanScreen.cfg")?;
        let server_list_doc = CfgDoc::load_file(base, "ServerListCtrl.cfg")?;
        let staging_doc = CfgDoc::load_file(base, "GameStagingCtrl.cfg")?;
        let game_opts_doc = CfgDoc::load_file(base, "GameOptionsCtrl.cfg")?;
        let player_opts_doc = CfgDoc::load_file(base, "PlayerOptionsCtrl.cfg")?;
        let user_list_doc = CfgDoc::load_file(base, "GameUserListCtrl.cfg")?;
        let chat_doc = CfgDoc::load_file(base, "ChatCtrl.cfg")?;
        let generic_dlg_doc = CfgDoc::load_file(base, "GenericDialog.cfg")?;
        let ok_cancel_doc = CfgDoc::load_file(base, "OkCancelDialog.cfg")?;
        let create_dlg_doc = CfgDoc::load_file(base, "CreateGameDialog.cfg")?;

        Self::from_docs(
            &skin_doc,
            &root_doc,
            &lan_doc,
            &server_list_doc,
            &staging_doc,
            &game_opts_doc,
            &player_opts_doc,
            &user_list_doc,
            &chat_doc,
            &generic_dlg_doc,
            &ok_cancel_doc,
            &create_dlg_doc,
            img_sizes,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_docs(
        skin_doc: &CfgDoc,
        root_doc: &CfgDoc,
        lan_doc: &CfgDoc,
        server_list_doc: &CfgDoc,
        staging_doc: &CfgDoc,
        game_opts_doc: &CfgDoc,
        player_opts_doc: &CfgDoc,
        user_list_doc: &CfgDoc,
        chat_doc: &CfgDoc,
        generic_dlg_doc: &CfgDoc,
        ok_cancel_doc: &CfgDoc,
        create_dlg_doc: &CfgDoc,
        img_sizes: WonImageSizes,
    ) -> Result<Self, String> {
        let skin = WonCfgSkin::from_doc(skin_doc)?;
        let root = solve_root_chrome(&skin, root_doc, lan_doc, img_sizes)?;
        let lan = solve_lan_lobby(&root, server_list_doc, create_dlg_doc)?;
        let staging = solve_staging(&root, staging_doc, game_opts_doc, player_opts_doc, user_list_doc, chat_doc)?;
        let dialog = solve_dialog_chrome(&skin, generic_dlg_doc, ok_cancel_doc)?;
        Ok(WonCfgLayout { skin, root, lan, staging, dialog })
    }

    /// Synthetic layout for headless unit tests without `Data/WONLobby Resources` on disk.
    #[cfg(test)]
    pub fn synthetic() -> Self {
        let skin = WonCfgSkin {
            push_button_borders: CfgBorders { edges: [6, 4, 6, 4], tile_horz: false, tile_vert: false },
            tab_button_borders: CfgBorders { edges: [6, 4, 6, 4], tile_horz: false, tile_vert: false },
            header_button_borders: CfgBorders { edges: [2, 2, 2, 2], tile_horz: false, tile_vert: false },
            tab_frame_borders: CfgBorders { edges: [3, 3, 3, 3], tile_horz: false, tile_vert: false },
            combo_button_borders: CfgBorders { edges: [1, 1, 1, 1], tile_horz: false, tile_vert: false },
            dialog_back_borders: CfgBorders { edges: [12, 12, 12, 12], tile_horz: false, tile_vert: false },
            dialog_view_area: [20.0, 5.0, 20.0, 5.0],
            tab_bar_overlap: 1.0,
            tab_horz_offset: 2.0,
            text_normal: Color::WHITE,
            text_active: Color::from_rgb8(0xFF, 0xE9, 0xA0),
            text_disabled: Color::from_rgb8(0x99, 0x99, 0x99),
            hilight_bg: Color::from_rgb8(0x31, 0x6A, 0xC5),
            border_face: Color::from_rgb8(0x4F, 0x47, 0x4B),
            border_light: Color::WHITE,
            border_shadow: Color::from_rgb8(0xAC, 0xA8, 0x99),
            border_dark: Color::from_rgb8(0x71, 0x6F, 0x64),
        };
        let root = RootChromeLayout {
            tab_frame: [4.0, 99.0, 1020.0, 692.0],
            tab_bg: [9.0, 104.0, 1015.0, 687.0],
            top_tab_x: [[4.0, 144.0], [140.0, 280.0], [276.0, 416.0], [412.0, 552.0], [548.0, 688.0]],
            top_tab_inactive_x: [[6.0, 146.0], [142.0, 282.0], [278.0, 418.0], [414.0, 554.0], [550.0, 690.0]],
            top_tab_active_y: [30.0, 100.0],
            top_tab_inactive_y: [34.0, 104.0],
            game_logo: [853.0, 4.0, 1019.0, 97.0],
            sierra_logo: [11.0, 722.0, 92.0, 743.0],
            lower_banner_frame: [277.0, 702.0, 747.0, 764.0],
            lower_banner: [278.0, 703.0, 746.0, 763.0],
            lower_divider: [0.0, 696.0, 1024.0, 698.0],
            back_button: [874.0, 713.0, 1014.0, 753.0],
        };
        let lan = LanLobbyLayout {
            list_frame: [9.0, 104.0, 1015.0, 637.0],
            list_header: [11.0, 106.0, 1013.0, 156.0],
            list_body: [11.0, 156.0, 1013.0, 635.0],
            list_summary: [14.0, 665.0, 156.0, 683.0],
            player_name: [164.0, 656.0, 324.0, 678.0],
            btn_join: [545.0, 642.0, 685.0, 682.0],
            btn_host: [705.0, 642.0, 845.0, 682.0],
            btn_refresh: [865.0, 642.0, 1005.0, 682.0],
            col_icon_w: 40.0,
            col_skill_w: 50.0,
            col_address_w: 140.0,
            col_players_w: 70.0,
            col_ping_w: 50.0,
            create_modal: [353.0, 257.0, 670.0, 511.0],
            password_modal: [353.0, 290.0, 669.0, 466.0],
        };
        let staging = StagingLayout {
            game_label: [14.0, 106.0, 587.0, 123.0],
            chat_log: [14.0, 124.0, 587.0, 319.0],
            chat_input_box: [14.0, 324.0, 587.0, 349.0],
            chat_input: [16.0, 326.0, 524.0, 347.0],
            chat_send: [525.0, 326.0, 586.0, 348.0],
            start_btn: [596.0, 181.0, 723.0, 231.0],
            leave_btn: [596.0, 241.0, 723.0, 291.0],
            user_list: [735.0, 124.0, 1010.0, 315.0],
            kick_btn: [822.0, 320.0, 922.0, 349.0],
            bottom_tab_0: [14.0, 359.0, 139.0, 388.0],
            bottom_tab_1: [141.0, 361.0, 240.0, 387.0],
            bottom_frame: [14.0, 387.0, 1010.0, 682.0],
            options_col1_x: 39.0,
            options_col2_x: 228.0,
            options_col3_x: 417.0,
            options_y0: 396.0,
            options_row_step: 38.0,
            options_check_y0: 416.0,
            options_check_step: 28.0,
            player_name_w: 150.0,
            player_header_y: 396.0,
            player_row_y0: 417.0,
            player_row_step: 33.0,
            citizen_values: (1..=20).collect(),
        };
        let dialog = DialogChromeLayout {
            left_pad: 20.0,
            top_pad: 5.0,
            right_pad: 20.0,
            bottom_pad: 5.0,
            title_dx: 10.0,
            title_dy: 5.0,
            close_dx: -10.0,
            sep_h: 2.0,
            body_top_gap: 10.0,
            btn_top_gap: 10.0,
            ok_cancel_gap: 20.0,
        };
        WonCfgLayout { skin, root, lan, staging, dialog }
    }
}

fn solve_root_chrome(
    skin: &WonCfgSkin,
    root_doc: &CfgDoc,
    lan_doc: &CfgDoc,
    img: WonImageSizes,
) -> Result<RootChromeLayout, String> {
    let w = DESIGN.width;
    let h = DESIGN.height;

    let tab_ctrl = lan_doc.root.child("TabCtrl").ok_or_else(|| "LanScreen.cfg missing `TabCtrl` block".to_owned())?;
    let tab_overlap =
        parse_f32_single(tab_ctrl.directive("TabOverlap").ok_or_else(|| "TabCtrl missing `TabOverlap`".to_owned())?)?;
    let tab_vert_offset = parse_f32_single(
        tab_ctrl.directive("TabVertOffset").ok_or_else(|| "TabCtrl missing `TabVertOffset`".to_owned())?,
    )?;
    let tab_bar_overlap =
        tab_ctrl.directive("TabBarOverlap").map(parse_f32_single).transpose()?.unwrap_or(skin.tab_bar_overlap);
    let tab_def =
        tab_ctrl.child("TabButtonDef").ok_or_else(|| "LanScreen.cfg TabCtrl missing `TabButtonDef`".to_owned())?;
    let [tab_w, tab_h] = parse_f32_pair(
        tab_def.directive("SizeAtLeast").ok_or_else(|| "TabButtonDef missing `SizeAtLeast`".to_owned())?,
    )?;

    let logo_rule = root_doc
        .root
        .layout_rule("GameLogo", "SameRight")
        .ok_or_else(|| "RootScreen.cfg missing `Layout: GameLogo`".to_owned())?;
    let logo_dx = logo_rule.offset_i32(0).unwrap_or(-5) as f32;
    let logo_dy = logo_rule.offset_i32(1).unwrap_or(4) as f32;
    let logo_w = img.game_logo[0] as f32;
    let logo_h = img.game_logo[1] as f32;
    let game_logo = [w + logo_dx - logo_w, logo_dy, w + logo_dx, logo_dy + logo_h];

    let banner_rule = root_doc
        .root
        .layout_rule("LowerBannerFrame", "SameBottom")
        .ok_or_else(|| "RootScreen.cfg missing `Layout: LowerBannerFrame`".to_owned())?;
    let banner_bottom_dy = banner_rule.offset_i32(1).unwrap_or(-4) as f32;
    let bw = img.default_banner[0] as f32;
    let bh = img.default_banner[1] as f32;
    let bf_w = bw + 2.0;
    let bf_h = bh + 2.0;
    let bf_x0 = ((w - bf_w) * 0.5).floor();
    let bf_y1 = h + banner_bottom_dy;
    let bf_y0 = bf_y1 - bf_h;
    let lower_banner_frame = [bf_x0, bf_y0, bf_x0 + bf_w, bf_y1];
    let lower_banner = [bf_x0 + 1.0, bf_y0 + 1.0, bf_x0 + 1.0 + bw, bf_y0 + 1.0 + bh];

    let divider_h = root_doc
        .root
        .child("LowerDivider")
        .and_then(|b| b.directive("Height"))
        .map(parse_f32_single)
        .transpose()?
        .ok_or_else(|| "RootScreen.cfg missing `LowerDivider.Height`".to_owned())?;
    let divider_top = bf_y0 - divider_h;
    let divider_mid = divider_top + (divider_h - 2.0) * 0.5;
    let lower_divider = [0.0, divider_mid, w, divider_mid + 2.0];

    let sierra_rule = root_doc
        .root
        .layout_rule("SierraLogo", "SameLeft")
        .ok_or_else(|| "RootScreen.cfg missing `Layout: SierraLogo`".to_owned())?;
    let sierra_x0 = sierra_rule.offset_i32(0).unwrap_or(11) as f32;
    let sw = img.sierra_logo[0] as f32;
    let sh = img.sierra_logo[1] as f32;
    let sierra_y0 = (bf_y0 + (bf_h - sh) * 0.5).floor();
    let sierra_logo = [sierra_x0, sierra_y0, sierra_x0 + sw, sierra_y0 + sh];

    let back_blk = root_doc.root.child("BackButton").ok_or_else(|| "RootScreen.cfg missing `BackButton`".to_owned())?;
    let [back_w, back_h] = parse_f32_pair(
        back_blk.directive("SizeAtLeast").ok_or_else(|| "BackButton missing `SizeAtLeast`".to_owned())?,
    )?;
    let back_rule = root_doc
        .root
        .layout_rule("BackButton", "SameRight")
        .ok_or_else(|| "RootScreen.cfg missing `Layout: BackButton`".to_owned())?;
    let back_dx = back_rule.offset_i32(0).unwrap_or(-10) as f32;
    let back_x1 = w + back_dx;
    let back_y0 = (bf_y0 + (bf_h - back_h) * 0.5).round();
    let back_button = [back_x1 - back_w, back_y0, back_x1, back_y0 + back_h];

    let tab_rule = root_doc
        .root
        .layout_rule("TabCtrl", "SameLeft")
        .ok_or_else(|| "RootScreen.cfg missing `Layout: TabCtrl`".to_owned())?;
    let tab_left = tab_rule.offset_i32(0).unwrap_or(4) as f32;
    let tab_right_inset = tab_rule.offset_i32(2).unwrap_or(-4) as f32;
    let top_frame_bottom = logo_h + logo_dy;
    let container_top = tab_h - tab_bar_overlap;
    let tab_ctrl_top = top_frame_bottom - container_top + 2.0;
    let tab_frame_y0 = tab_ctrl_top + container_top;
    let tab_frame = [tab_left, tab_frame_y0, w + tab_right_inset, divider_top];

    // `TabBorder.png` 3px frame + 2px interior margin = 5px inset
    let inset_l = skin.tab_frame_borders.edges[0] as f32 + 2.0;
    let inset_t = skin.tab_frame_borders.edges[1] as f32 + 2.0;
    let inset_r = skin.tab_frame_borders.edges[2] as f32 + 2.0;
    let inset_b = skin.tab_frame_borders.edges[3] as f32 + 2.0;
    let tab_bg = [tab_frame[0] + inset_l, tab_frame[1] + inset_t, tab_frame[2] - inset_r, tab_frame[3] - inset_b];

    let step = tab_w - tab_overlap;
    let mut top_tab_x = [[0.0; 2]; 5];
    let mut top_tab_inactive_x = [[0.0; 2]; 5];
    for i in 0..5 {
        let x0 = tab_left + (i as f32) * step;
        top_tab_x[i] = [x0, x0 + tab_w];
        top_tab_inactive_x[i] = [x0 + skin.tab_horz_offset, x0 + tab_w + skin.tab_horz_offset];
    }
    let top_tab_active_y = [tab_ctrl_top, tab_ctrl_top + tab_h];
    let top_tab_inactive_y = [tab_ctrl_top + tab_vert_offset, tab_ctrl_top + tab_h + tab_vert_offset];

    Ok(RootChromeLayout {
        tab_frame,
        tab_bg,
        top_tab_x,
        top_tab_inactive_x,
        top_tab_active_y,
        top_tab_inactive_y,
        game_logo,
        sierra_logo,
        lower_banner_frame,
        lower_banner,
        lower_divider,
        back_button,
    })
}

fn solve_lan_lobby(
    root: &RootChromeLayout,
    server_list_doc: &CfgDoc,
    create_dlg_doc: &CfgDoc,
) -> Result<LanLobbyLayout, String> {
    let [bx0, by0, bx1, by1] = root.tab_bg;

    let btn_size = |name: &str| -> Result<[f32; 2], String> {
        let b = server_list_doc.root.child(name).ok_or_else(|| format!("ServerListCtrl.cfg missing `{name}`"))?;
        parse_f32_pair(b.directive("SizeAtLeast").ok_or_else(|| format!("{name} missing `SizeAtLeast`"))?)
    };
    let [ref_w, ref_h] = btn_size("RefreshListButton")?;
    let [host_w, host_h] = btn_size("HostGameButton")?;
    let [join_w, join_h] = btn_size("JoinGameButton")?;

    let ref_rule = server_list_doc
        .root
        .layout_rule("RefreshListButton", "SameRight")
        .ok_or_else(|| "ServerListCtrl.cfg missing `Layout: RefreshListButton`".to_owned())?;
    let ref_dx = ref_rule.offset_i32(0).unwrap_or(-10) as f32;
    let ref_dy = ref_rule.offset_i32(1).unwrap_or(-5) as f32;
    let btn_refresh = [bx1 + ref_dx - ref_w, by1 + ref_dy - ref_h, bx1 + ref_dx, by1 + ref_dy];

    let host_gap =
        server_list_doc.root.layout_rule("HostGameButton", "Left").and_then(|r| r.offset_i32(0)).unwrap_or(-20) as f32;
    let btn_host =
        [btn_refresh[0] + host_gap - host_w, btn_refresh[1], btn_refresh[0] + host_gap, btn_refresh[1] + host_h];

    let join_gap =
        server_list_doc.root.layout_rule("JoinGameButton", "Left").and_then(|r| r.offset_i32(0)).unwrap_or(-20) as f32;
    let btn_join = [btn_host[0] + join_gap - join_w, btn_host[1], btn_host[0] + join_gap, btn_host[1] + join_h];

    let list_gap =
        server_list_doc.root.layout_rule("ListBox", "GrowToTop").and_then(|r| r.offset_i32(3)).unwrap_or(-5) as f32;
    let list_frame = [bx0, by0, bx1, btn_join[1] + list_gap];
    let header_h = 50.0;
    let list_header = [list_frame[0] + 2.0, list_frame[1] + 2.0, list_frame[2] - 2.0, list_frame[1] + 2.0 + header_h];
    let list_body = [list_frame[0] + 2.0, list_header[3], list_frame[2] - 2.0, list_frame[3] - 2.0];

    let summary_rule = server_list_doc
        .root
        .layout_rule("ServerListSummary", "SameLeft")
        .ok_or_else(|| "ServerListCtrl.cfg missing `Layout: ServerListSummary`".to_owned())?;
    let sum_dx = summary_rule.offset_i32(0).unwrap_or(5) as f32;
    let sum_dy = summary_rule.offset_i32(1).unwrap_or(-5) as f32;
    let list_summary = [bx0 + sum_dx, by1 + sum_dy - 17.0, bx0 + sum_dx + 142.0, by1 + sum_dy + 1.0];
    let player_name = [list_summary[2] + 8.0, by1 - 31.0, list_summary[2] + 168.0, by1 - 9.0];

    let mut cols: HashMap<String, f32> = HashMap::new();
    for line in server_list_doc.root.directives_named("AddColumn") {
        let mut p = line.split(',').map(str::trim);
        if let (Some(name), Some(w_str)) = (p.next(), p.next()) {
            if let Ok(cw) = w_str.parse::<f32>() {
                cols.insert(name.to_ascii_lowercase(), cw);
            }
        }
    }
    let req_col =
        |name: &str| cols.get(name).copied().ok_or_else(|| format!("ServerListCtrl.cfg missing `AddColumn: {name}`"));

    // Validate `CreateGameDialog.cfg` has its expected `DialogComponent` structure.
    let _create_dlg = create_dlg_doc
        .root
        .child("DialogComponent")
        .ok_or_else(|| "CreateGameDialog.cfg missing `DialogComponent`".to_owned())?;

    let cx = DESIGN.width * 0.5;
    let cy = DESIGN.height * 0.5;
    let create_modal = [cx - 159.0, cy - 127.0, cx + 158.0, cy + 127.0];
    let password_modal = [cx - 159.0, cy - 94.0, cx + 157.0, cy + 82.0];

    Ok(LanLobbyLayout {
        list_frame,
        list_header,
        list_body,
        list_summary,
        player_name,
        btn_join,
        btn_host,
        btn_refresh,
        col_icon_w: req_col("icon")?,
        col_skill_w: req_col("skill")?,
        col_address_w: req_col("address")?,
        col_players_w: req_col("numplayers")?,
        col_ping_w: req_col("ping")?,
        create_modal,
        password_modal,
    })
}

fn solve_staging(
    root: &RootChromeLayout,
    staging_doc: &CfgDoc,
    game_opts_doc: &CfgDoc,
    player_opts_doc: &CfgDoc,
    user_list_doc: &CfgDoc,
    chat_doc: &CfgDoc,
) -> Result<StagingLayout, String> {
    let [bx0, by0, bx1, by1] = root.tab_bg;

    let bottom_rule = staging_doc
        .root
        .layout_rule("BottomTabCtrl", "SameLeft")
        .ok_or_else(|| "GameStagingCtrl.cfg missing `Layout: BottomTabCtrl`".to_owned())?;
    let pad_l = bottom_rule.offset_i32(0).unwrap_or(5) as f32;
    let pad_b = bottom_rule.offset_i32(1).unwrap_or(-5) as f32;
    let width_adj = bottom_rule.offset_i32(2).unwrap_or(-10) as f32;
    let inner_x0 = bx0 + pad_l;
    let inner_x1 = bx0 + (bx1 - bx0) + width_adj + pad_l;
    let bottom_y1 = by1 + pad_b;
    let bottom_frame_y0 = 387.0;
    let bottom_frame = [inner_x0, bottom_frame_y0, inner_x1, bottom_y1];

    let top_chat =
        staging_doc.root.child("TopChat").ok_or_else(|| "GameStagingCtrl.cfg missing `TopChat` splitter".to_owned())?;
    let [split_pct, _] = parse_f32_pair(
        top_chat.directive("SplitterPercentages").ok_or_else(|| "TopChat missing `SplitterPercentages`".to_owned())?,
    )?;
    let _split_ratio = (split_pct / 100.0).clamp(0.3, 0.85);

    let split_ctl = staging_doc
        .root
        .child("LeftRightSplit")
        .ok_or_else(|| "GameStagingCtrl.cfg missing `LeftRightSplit`".to_owned())?;
    let leave_blk =
        split_ctl.child("LeaveGameButton").ok_or_else(|| "LeftRightSplit missing `LeaveGameButton`".to_owned())?;
    let [_, btn_min_h] = parse_f32_pair(
        leave_blk.directive("SizeAtLeast").ok_or_else(|| "LeaveGameButton missing `SizeAtLeast`".to_owned())?,
    )?;
    let btn_gap = split_ctl.layout_rule("LeaveGameButton", "Below").and_then(|r| r.offset_i32(1)).unwrap_or(10) as f32;

    let top_gap =
        staging_doc.root.layout_rule("TopChat", "GrowToTop").and_then(|r| r.offset_i32(3)).unwrap_or(-10) as f32;
    let bottom_tab_0 = [inner_x0, 359.0, inner_x0 + 125.0, 388.0];
    let bottom_tab_1 = [bottom_tab_0[2] + 2.0, 361.0, bottom_tab_0[2] + 101.0, 387.0];
    let top_y1 = bottom_tab_0[1] + top_gap; // 349.0

    let chat_gap = chat_doc.root.layout_rule("ChatBox", "GrowToTop").and_then(|r| r.offset_i32(3)).unwrap_or(-5) as f32;
    let input_h = 25.0;
    let chat_x1 = 587.0;
    let game_label = [inner_x0, by0 + 2.0, chat_x1, by0 + 19.0];
    let chat_input_box = [inner_x0, top_y1 - input_h, chat_x1, top_y1];
    let chat_log = [inner_x0, game_label[3] + 1.0, chat_x1, chat_input_box[1] + chat_gap];
    let chat_input = [inner_x0 + 2.0, chat_input_box[1] + 2.0, chat_x1 - 63.0, top_y1 - 2.0];
    let chat_send = [chat_input[2] + 1.0, chat_input_box[1] + 2.0, chat_x1 - 1.0, top_y1 - 1.0];

    let mid_x0 = 596.0;
    let mid_x1 = 723.0;
    let start_y0 = 181.0;
    let start_btn = [mid_x0, start_y0, mid_x1, start_y0 + btn_min_h];
    let leave_btn = [mid_x0, start_btn[3] + btn_gap, mid_x1, start_btn[3] + btn_gap + btn_min_h];

    let kick_w = user_list_doc
        .root
        .child("KickButton")
        .and_then(|b| b.directive("SizeAtLeast"))
        .map(parse_f32_pair)
        .transpose()?
        .map(|[w, _]| w)
        .ok_or_else(|| "GameUserListCtrl.cfg missing `KickButton.SizeAtLeast`".to_owned())?;
    let user_x0 = 735.0;
    let kick_h = 29.0;
    let kick_x0 = (user_x0 + ((inner_x1 - user_x0) - kick_w) * 0.5).floor();
    let kick_btn = [kick_x0, top_y1 - kick_h, kick_x0 + kick_w, top_y1];
    let user_list = [user_x0, chat_log[1], inner_x1, kick_btn[1] - 5.0];

    // GameOptionsCtrl.cfg column origins
    let gt_rule = game_opts_doc
        .root
        .layout_rule("GameTypeLabel", "SameLeft")
        .ok_or_else(|| "GameOptionsCtrl.cfg missing `Layout: GameTypeLabel`".to_owned())?;
    let col1_dx = gt_rule.offset_i32(0).unwrap_or(20) as f32;
    let col1_dy = gt_rule.offset_i32(1).unwrap_or(5) as f32;
    let col2_gap =
        game_opts_doc.root.layout_rule("StartingEpochLabel", "Right").and_then(|r| r.offset_i32(0)).unwrap_or(20)
            as f32;
    let col3_gap =
        game_opts_doc.root.layout_rule("RevealMapCheck", "Right").and_then(|r| r.offset_i32(0)).unwrap_or(20) as f32;
    let combo_w = 169.0;
    let options_col1_x = inner_x0 + 5.0 + col1_dx; // 39.0
    let options_col2_x = options_col1_x + combo_w + col2_gap; // 228.0
    let options_col3_x = options_col2_x + combo_w + col3_gap; // 417.0
    let options_y0 = bottom_frame_y0 + 4.0 + col1_dy; // 396.0

    // PlayerOptionsCtrl.cfg
    let name_combo = player_opts_doc
        .root
        .child("UserNameCombo")
        .ok_or_else(|| "PlayerOptionsCtrl.cfg missing `GroupDefine UserNameCombo`".to_owned())?;
    let [player_name_w, _] =
        parse_f32_pair(name_combo.directive("Size").ok_or_else(|| "UserNameCombo missing `Size`".to_owned())?)?;
    let citizen_combo = player_opts_doc
        .root
        .child("CitizenCombo")
        .ok_or_else(|| "PlayerOptionsCtrl.cfg missing `GroupDefine CitizenCombo`".to_owned())?;
    let citizen_raw =
        citizen_combo.directive("TextItem").ok_or_else(|| "CitizenCombo missing `TextItem`".to_owned())?;
    let citizen_values: Vec<u8> = citizen_raw.split(',').map(str::trim).filter_map(|s| s.parse::<u8>().ok()).collect();
    if citizen_values.is_empty() {
        return Err("PlayerOptionsCtrl.cfg CitizenCombo `TextItem` produced no values".to_owned());
    }

    Ok(StagingLayout {
        game_label,
        chat_log,
        chat_input_box,
        chat_input,
        chat_send,
        start_btn,
        leave_btn,
        user_list,
        kick_btn,
        bottom_tab_0,
        bottom_tab_1,
        bottom_frame,
        options_col1_x,
        options_col2_x,
        options_col3_x,
        options_y0,
        options_row_step: 38.0,
        options_check_y0: options_y0 + 20.0,
        options_check_step: 28.0,
        player_name_w,
        player_header_y: options_y0,
        player_row_y0: options_y0 + 21.0,
        player_row_step: 33.0,
        citizen_values,
    })
}

fn solve_dialog_chrome(
    skin: &WonCfgSkin,
    generic_doc: &CfgDoc,
    ok_cancel_doc: &CfgDoc,
) -> Result<DialogChromeLayout, String> {
    let sep_h = generic_doc
        .root
        .child("Sep")
        .and_then(|b| b.directive("Height"))
        .map(parse_f32_single)
        .transpose()?
        .ok_or_else(|| "GenericDialog.cfg missing `Sep.Height`".to_owned())?;
    let body_top_gap =
        generic_doc.root.layout_rule("DialogComponent", "Below").and_then(|r| r.offset_i32(1)).unwrap_or(10) as f32;
    let dlg_comp = ok_cancel_doc
        .root
        .child("DialogComponent")
        .ok_or_else(|| "OkCancelDialog.cfg missing `DialogComponent`".to_owned())?;
    let btn_top_gap = dlg_comp.layout_rule("OKButton", "Below").and_then(|r| r.offset_i32(1)).unwrap_or(10) as f32;
    let ok_cancel_gap =
        dlg_comp.layout_rule("CancelButton", "Right").and_then(|r| r.offset_i32(0)).unwrap_or(20) as f32;

    Ok(DialogChromeLayout {
        left_pad: skin.dialog_view_area[0],
        top_pad: skin.dialog_view_area[1],
        right_pad: skin.dialog_view_area[2],
        bottom_pad: skin.dialog_view_area[3],
        title_dx: 10.0,
        title_dy: 5.0,
        close_dx: -10.0,
        sep_h,
        body_top_gap,
        btn_top_gap,
        ok_cancel_gap,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SKIN_CFG: &str = r#"
ColorScheme
{
    Back:           000000
    Text:           FFFFFF
    Hilight:        316AC5
    3DFace:         4F474B
    3DShadow:       ACA899
    3DHilight:      FFFFFF
    3DDarkShadow:   716F64
}
WONSkin
{
    Define: PushButtonBorders 10,5,10,5,false,false
    Define: TabButtonBorders 10,5,10,5,false,false
    Define: HeaderButtonBorders 2,2,2,2,true,false
    Define: TabFrameBorders 3,3,3,3,false,false
    Define: ComboButtonBorders 1,1,1,1,false,false
    Define: DialogBackBorders 25,35,25,35,true,true
    Define: DialogBackViewArea 20,5,20,5

    WONButtonSkin MenuButton
    {
        ButtonState: Normal,@CFG_Bitmap1,ffffff
        ButtonState: Pressed,@CFG_Bitmap2,FFE9A0
        ButtonState: Disabled,@CFG_Bitmap3,999999
    }
    WONTabCtrlSkin TabCtrl
    {
        TabBarOverlap: 1
        TabHorzOffset: 2
    }
}
"#;

    const SAMPLE_ROOT_CFG: &str = r#"
WONButton BackButton { SizeAtLeast: 140,40 }
MSSeperator LowerDivider { Height: 10 }
Layout: GameLogo, SameRight SameTop, this, -5, 4
Layout: LowerBannerFrame, SameBottom, this, 0, -4
Layout: SierraLogo, SameLeft, this, 11
Layout: BackButton, SameRight, this, -10
Layout: TabCtrl, SameLeft GrowToRight, this, 4,0,-4
"#;

    const SAMPLE_LAN_CFG: &str = r#"
WONTabCtrl TabCtrl
{
    TabBarOverlap: 1
    TabOverlap: 4
    TabVertOffset: 4
    GroupDefine TabButtonDef { SizeAtLeast: 140,70; Transparent: true }
}
"#;

    const SAMPLE_SERVER_LIST_CFG: &str = r#"
AddColumn: Icon,40
AddColumn: Skill,50,Skill.ComboBox
AddColumn: GameName,0,GameName.ComboBox
AddColumn: Address,140,Address.ComboBox
AddColumn: NumPlayers,70,NumPlayers.ComboBox
AddColumn: Ping,50,Ping.ComboBox
WONButton JoinGameButton { SizeAtLeast: 140,40 }
WONButton HostGameButton { SizeAtLeast: 140,40 }
WONButton RefreshListButton { SizeAtLeast: 140,40 }
Layout: RefreshListButton,SameRight SameBottom,this,-10,-5
Layout: HostGameButton,Left SameTop,RefreshListButton,-20
Layout: JoinGameButton,Left SameTop,HostGameButton,-20
Layout: ServerListSummary,SameLeft SameBottom,this,5,-5
Layout: ListBox,GrowToTop,JoinGameButton,0,0,0,-5
"#;

    const SAMPLE_STAGING_CFG: &str = r#"
Container LeftRightSplit
{
    WONButton LeaveGameButton { SizeAtLeast: 50,50 }
    Layout: LeaveGameButton,SameLeft SameSize Below,StartGameButton,0,10
}
Splitter TopChat { SplitterPercentages: 65,0 }
Layout: BottomTabCtrl,SameLeft SameBottom SameWidth,this,5,-5,-10
Layout: TopChat,SameLeft SameWidth GrowToTop,BottomTabCtrl,0,0,0,-10
"#;

    const SAMPLE_GAME_OPTS_CFG: &str = r#"
Layout: GameTypeLabel,SameLeft SameTop,this,20,5
Layout: StartingEpochLabel,Right,ResourcesCombo,20
Layout: RevealMapCheck, SameTop Right, StartingEpochCombo, 20
"#;

    const SAMPLE_PLAYER_OPTS_CFG: &str = r#"
GroupDefine UserNameCombo { Size: 150,0 }
GroupDefine CitizenCombo { TextItem: 1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20 }
"#;

    const SAMPLE_USER_LIST_CFG: &str = r#"
WONButton KickButton { SizeAtLeast: 100,0 }
"#;

    const SAMPLE_CHAT_CFG: &str = r#"
Layout: ChatBox,SameWidth GrowToTop,InputFrame,0,0,0,-5
"#;

    const SAMPLE_GENERIC_DLG_CFG: &str = r#"
MSSeperator Sep { Height: 2 }
Layout: DialogComponent,Below,Sep,0,10
"#;

    const SAMPLE_OK_CANCEL_CFG: &str = r#"
Container DialogComponent
{
    Layout: OKButton,Below,BodyLabel,0,10
    Layout: CancelButton,Right SameTop,OKButton,20
}
"#;

    const SAMPLE_CREATE_DLG_CFG: &str = r#"
Container DialogComponent
{
    Layout: CreateButton,Below,PasswordInput,0,10
    Layout: CancelButton,Right,CreateButton,5
}
"#;

    #[test]
    fn parses_won_cfg_snippets_into_exact_design_rects() {
        let layout = WonCfgLayout::from_docs(
            &CfgDoc::parse(SAMPLE_SKIN_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_ROOT_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_LAN_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_SERVER_LIST_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_STAGING_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_GAME_OPTS_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_PLAYER_OPTS_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_USER_LIST_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_CHAT_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_GENERIC_DLG_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_OK_CANCEL_CFG).unwrap(),
            &CfgDoc::parse(SAMPLE_CREATE_DLG_CFG).unwrap(),
            WonImageSizes { game_logo: [166, 93], sierra_logo: [81, 21], default_banner: [468, 60] },
        )
        .expect("valid WON cfg snippets should solve cleanly");

        // Root chrome matches RootScreen.cfg + LanScreen.cfg + _LobbySkin.cfg to the pixel
        assert_eq!(layout.root.tab_frame, [4.0, 99.0, 1020.0, 692.0]);
        assert_eq!(layout.root.tab_bg, [9.0, 104.0, 1015.0, 687.0]);
        assert_eq!(layout.root.top_tab_x[0], [4.0, 144.0]);
        assert_eq!(layout.root.top_tab_x[1], [140.0, 280.0]);
        assert_eq!(layout.root.top_tab_active_y, [30.0, 100.0]);
        assert_eq!(layout.root.top_tab_inactive_y, [34.0, 104.0]);
        assert_eq!(layout.root.game_logo, [853.0, 4.0, 1019.0, 97.0]);
        assert_eq!(layout.root.back_button, [874.0, 713.0, 1014.0, 753.0]);

        // LAN server list matches ServerListCtrl.cfg
        assert_eq!(layout.lan.list_frame, [9.0, 104.0, 1015.0, 637.0]);
        assert_eq!(layout.lan.btn_join, [545.0, 642.0, 685.0, 682.0]);
        assert_eq!(layout.lan.btn_host, [705.0, 642.0, 845.0, 682.0]);
        assert_eq!(layout.lan.btn_refresh, [865.0, 642.0, 1005.0, 682.0]);
        assert_eq!(layout.lan.col_icon_w, 40.0);
        assert_eq!(layout.lan.col_address_w, 140.0);

        // Staging room matches GameStagingCtrl.cfg + GameOptionsCtrl.cfg + PlayerOptionsCtrl.cfg
        assert_eq!(layout.staging.options_col1_x, 39.0);
        assert_eq!(layout.staging.options_col2_x, 228.0);
        assert_eq!(layout.staging.options_col3_x, 417.0);
        assert_eq!(layout.staging.options_y0, 396.0);
        assert_eq!(layout.staging.player_name_w, 150.0);
        assert_eq!(layout.staging.citizen_values, (1..=20).collect::<Vec<u8>>());

        // Skin borders & palette
        assert_eq!(layout.skin.dialog_back_borders.edges, [25, 35, 25, 35]);
        assert!(layout.skin.dialog_back_borders.tile_horz);
        assert!(layout.skin.dialog_back_borders.tile_vert);
        assert_eq!(layout.skin.hilight_bg, Color::from_rgb8(0x31, 0x6A, 0xC5));
    }

    #[test]
    fn missing_cfg_dir_fails_loudly_without_silent_fallback() {
        let err = WonCfgLayout::load_from_dir(
            Path::new("/nonexistent/won_cfg_dir"),
            WonImageSizes { game_logo: [166, 93], sierra_logo: [81, 21], default_banner: [468, 60] },
        )
        .unwrap_err();
        assert!(err.contains("missing WON .cfg file"), "unexpected error: {err}");
    }

    #[test]
    fn define_macro_expansion_and_continuations_work() {
        let doc = CfgDoc::parse(
            r#"
            // comment line
            Define: SkinPath skin/
            Define: List 1, 2, \
                3, 4
            WONButtonSkin B { src: $SkinPath$Tabs.png; Items: $List$ }
            "#,
        )
        .unwrap();
        let b = doc.root.child("B").unwrap();
        assert_eq!(b.directive("src"), Some("skin/Tabs.png"));
        assert_eq!(b.directive("Items"), Some("1, 2, 3, 4"));
    }
}
