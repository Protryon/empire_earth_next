//! Form 11 as the database describes it: its backgrounds and controls, read from the ui tables.

use super::*;

/// A sprite cut specification (texture stem + texel `[left, top, right, bottom]`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SpriteCut {
    pub texture: String,
    pub uv: [i32; 4],
}

/// How a form 11 background draws.
#[derive(Clone, Debug, PartialEq)]
pub enum BgFillSpec {
    /// Single stretched bitmap cut (`mBackgroundType == 0`).
    Bitmap(SpriteCut),
    /// Stretched tiled bitmap cut (`mBackgroundType == 5`).
    Tiled { cut: SpriteCut, across: f32, down: f32 },
    /// Solid / translucent color fill (`mBackgroundType == 101`, `EEUIBGenericBackground`).
    Solid([u8; 4]),
}

/// Static definition of one form 11 background (`dbuiback.csv`).
#[derive(Clone, Debug, PartialEq)]
pub struct BgDef {
    pub id: Background,
    pub priority: u32,
    pub rect_frac: [f32; 4],
    pub fill: BgFillSpec,
    pub default_visible: bool,
}

/// Horizontal text alignment (`dbuicontrols.csv` `mTextAlignment`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl TextAlign {
    fn from_db(v: i32) -> Self {
        match v {
            1 => Self::Center,
            2 => Self::Right,
            _ => Self::Left,
        }
    }

    pub(super) fn to_iced(self) -> iced_text::Alignment {
        match self {
            Self::Left => iced_text::Alignment::Left,
            Self::Center => iced_text::Alignment::Center,
            Self::Right => iced_text::Alignment::Right,
        }
    }
}

/// High-level visual category of a form 11 control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlRole {
    /// Clickable button (top bar, quick buttons, command card, control groups, upgrades, cancel mode).
    Button,
    /// Text readout (resources, epoch title, game clock, unit name, civ name, stats, chat, win/lose, help).
    Label,
    /// Status bar (`30, 31, 50, 51`).
    StatusBar,
    /// Unit portrait (`42`).
    Portrait,
    /// Minimap (`26`).
    MiniMap,
    /// Selected-units icon strip (`222`, `EEUICUnitIconBar`).
    UnitIconBar,
    /// Static/dynamic bitmap (portrait and both rows of lag icons).
    Bitmap,
}

/// Static definition of one form 11 control (`dbuicontrols.csv`).
#[derive(Clone, Debug, PartialEq)]
pub struct ControlDef {
    pub control: Control,
    pub role: ControlRole,
    pub rect_frac: [f32; 4],
    pub normal: Option<SpriteCut>,
    pub pressed: Option<SpriteCut>,
    pub backdrop: Option<[u8; 4]>,
    pub border_width: f32,
    /// The control's font (its `dbuicontrols` record's `dbuifonts` row, sized as `SetupFont` sizes it), resolved
    /// from the UI database when the HUD's assets load ([`Form11Db::resolve_fonts`]); `None` without one.
    pub font: Option<ControlFont>,
    pub text_color: [u8; 4],
    pub align: TextAlign,
    pub group: u32,
    pub default_visible: bool,
    /// Initial hover-help string from the form's database row.
    pub help_id: u32,
    pub fit_text: bool,
    pub blocks_world_clicks: bool,
}

/// Complete form 11 layout definition (30 backgrounds + tracked controls).
#[derive(Clone, Debug)]
pub struct Form11Db {
    pub backgrounds: Vec<BgDef>,
    pub controls: Vec<ControlDef>,
    pub(super) initial_labels: HashMap<Control, InitialLabel>,
    pub(in crate::iced_ui) blink_rates: HashMap<Control, u64>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum InitialLabel {
    Number(i32),
    StringId(u32),
}

pub(super) fn control_role_for_type(control: Control, control_type: u32) -> Option<ControlRole> {
    // Skip transparent 3D world click-catchers and debug overlays.
    if matches!(
        control,
        Control::SelectUnits | Control::CommandUnits | Control::ErrorLog | Control::Unused(224 | 254 | 98 | 99 | 1)
    ) {
        return None;
    }
    match control_type {
        0 => Some(ControlRole::Bitmap),
        1 | 27 | 31 | 1000 | 1005 | 1015 => Some(ControlRole::Button),
        15 | 20 | 24 | 26 | 1010 => Some(ControlRole::Label),
        1001 => Some(ControlRole::MiniMap),
        1006 => Some(ControlRole::StatusBar),
        1009 => Some(ControlRole::Portrait),
        1014 => Some(ControlRole::UnitIconBar),
        _ => None,
    }
}

pub(super) fn blocks_world_clicks(control: Control, role: ControlRole) -> bool {
    match role {
        ControlRole::Label => {
            // Floating overlays over the 3D world (win/lose, countdowns, chat lines) must NOT block clicks.
            !matches!(
                control,
                Control::Result
                    | Control::WonderCountdown(_)
                    | Control::ChatLine(_)
                    | Control::DialogMessage
                    | Control::Conversions
                    | Control::WondersToWin
                    | Control::WondersAvailable
            )
        }
        _ => true,
    }
}

type CsvTable = (HashMap<String, usize>, Vec<Vec<String>>);

pub(super) fn parse_eedata_csv(bytes: &[u8], label: &str) -> Result<CsvTable, String> {
    let csv = ee_data::text::parse_csv(bytes).map_err(|e| format!("{label}: {}", String::from_utf8_lossy(&e.text)))?;
    let mut header = HashMap::with_capacity(csv.header.len());
    for (i, col) in csv.header.iter().enumerate() {
        header.insert(String::from_utf8_lossy(col).trim().to_owned(), i);
    }
    let rows = csv
        .rows
        .iter()
        .map(|row| row.iter().map(|cell| String::from_utf8_lossy(cell).trim().to_owned()).collect())
        .collect();
    Ok((header, rows))
}

pub(super) fn csv_col<'a>(hdr: &HashMap<String, usize>, row: &'a [String], name: &str) -> &'a str {
    hdr.get(name).and_then(|&i| row.get(i)).map(String::as_str).unwrap_or("")
}

impl Form11Db {
    pub fn initial_label(&self, control: Control, string: impl FnOnce(u32) -> String) -> String {
        match self.initial_labels.get(&control) {
            Some(InitialLabel::Number(value)) => value.to_string(),
            Some(InitialLabel::StringId(id)) => string(*id),
            None => String::new(),
        }
    }

    /// Gives each control its font from its `dbuicontrols` record (form 11, by `mFormIndex`); a control without a
    /// font keeps none.
    pub fn resolve_fonts(&mut self, db: &UiDb) {
        for c in &mut self.controls {
            c.font = db.control_at(ScreenId::Hud, c.control.number()).ok().and_then(|r| db.record_font(r));
        }
    }

    /// Loads form 11's backgrounds and controls from `Data/db/{dbuiback.csv, dbuicontrols.csv}` under `root`
    /// using the game's `ee_data::text::parse_csv` loader. Fails loudly on missing or corrupt tables.
    #[cfg(not(target_os = "unknown"))]
    pub fn load_from_root(root: &Path) -> Result<Self, String> {
        let back_path = root.join("Data/db/dbuiback.csv");
        let ctl_path = root.join("Data/db/dbuicontrols.csv");
        let back_bytes =
            std::fs::read(&back_path).map_err(|e| format!("failed to read {}: {e}", back_path.display()))?;
        let ctl_bytes = std::fs::read(&ctl_path).map_err(|e| format!("failed to read {}: {e}", ctl_path.display()))?;
        let mut db = Self::parse_bytes(&back_bytes, &ctl_bytes)?;
        db.add_buttons(&crate::mods::active().screens.line_buttons);
        Ok(db)
    }

    pub fn parse_bytes(back_csv: &[u8], ctl_csv: &[u8]) -> Result<Self, String> {
        let (bh, brows) = parse_eedata_csv(back_csv, "dbuiback.csv")?;
        let mut backgrounds = Vec::new();
        for row in &brows {
            if csv_col(&bh, row, "mFormID") != "scott_main_game_form" {
                continue;
            }
            let id_raw = csv_col(&bh, row, "mBackgroundID");
            let id = id_raw
                .parse()
                .map(Background::from_number)
                .map_err(|e| format!("dbuiback.csv: bad mBackgroundID {id_raw:?}: {e}"))?;
            let priority: u32 = csv_col(&bh, row, "mDrawPriority").parse().unwrap_or(0);
            let btype: u32 = csv_col(&bh, row, "mBackgroundType").parse().unwrap_or(0);
            let rect_frac = [
                csv_col(&bh, row, "mLeftOffset").parse().unwrap_or(0.0),
                csv_col(&bh, row, "mTopOffset").parse().unwrap_or(0.0),
                csv_col(&bh, row, "mRightOffset").parse().unwrap_or(0.0),
                csv_col(&bh, row, "mBottomOffset").parse().unwrap_or(0.0),
            ];
            let default_visible = csv_col(&bh, row, "mVisible").parse::<i32>().unwrap_or(0) != 0;
            let fill = if btype == 101 {
                let r = csv_col(&bh, row, "mRed").parse::<u8>().unwrap_or(0);
                let g = csv_col(&bh, row, "mGreen").parse::<u8>().unwrap_or(0);
                let b = csv_col(&bh, row, "mBlue").parse::<u8>().unwrap_or(0);
                let op = csv_col(&bh, row, "mOpacity").parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0);
                BgFillSpec::Solid([r, g, b, (op * 255.0).round() as u8])
            } else {
                let cut = SpriteCut {
                    texture: normalize_texture_stem(csv_col(&bh, row, "mTextureFile")),
                    uv: [
                        csv_col(&bh, row, "mTextureLeft").parse().unwrap_or(0),
                        csv_col(&bh, row, "mTextureTop").parse().unwrap_or(0),
                        csv_col(&bh, row, "mTextureRight").parse().unwrap_or(0),
                        csv_col(&bh, row, "mTextureBottom").parse().unwrap_or(0),
                    ],
                };
                if btype == 5 {
                    let across = csv_col(&bh, row, "mTileWidthPercent").parse::<f32>().unwrap_or(1.0);
                    let down = csv_col(&bh, row, "mTileHeightPercent").parse::<f32>().unwrap_or(1.0);
                    BgFillSpec::Tiled { cut, across, down }
                } else {
                    BgFillSpec::Bitmap(cut)
                }
            };
            backgrounds.push(BgDef { id, priority, rect_frac, fill, default_visible });
        }
        backgrounds.sort_by_key(|b| (b.priority, b.id.number()));

        let (ch, crows) = parse_eedata_csv(ctl_csv, "dbuicontrols.csv")?;
        let mut controls = Vec::new();
        let mut initial_labels = HashMap::new();
        let mut blink_rates = HashMap::new();
        for row in &crows {
            if csv_col(&ch, row, "mFormID") != "scott_main_game_form" {
                continue;
            }
            let Ok(number) = csv_col(&ch, row, "mFormIndex").parse() else { continue };
            let control = Control::from_number(number);
            let control_type: u32 = csv_col(&ch, row, "mControlType").parse().unwrap_or(0);
            let Some(role) = control_role_for_type(control, control_type) else {
                continue;
            };
            let rect_frac = [
                csv_col(&ch, row, "mLeftOffset").parse().unwrap_or(0.0),
                csv_col(&ch, row, "mTopOffset").parse().unwrap_or(0.0),
                csv_col(&ch, row, "mRightOffset").parse().unwrap_or(0.0),
                csv_col(&ch, row, "mBottomOffset").parse().unwrap_or(0.0),
            ];
            if control_type == 27 {
                let rate = csv_col(&ch, row, "mBlinkRate").parse::<u32>().unwrap_or_default();
                blink_rates.insert(control, if rate == 0 { 250 } else { rate.clamp(50, 5000) as u64 });
            }
            if control_type == 20 {
                let value = csv_col(&ch, row, "mCurrentRange").parse().unwrap_or(0);
                initial_labels.insert(control, InitialLabel::Number(value));
            } else if control_type == 15 {
                let id = csv_col(&ch, row, "mStringTableBegin").parse().unwrap_or(0);
                if id != 0 {
                    initial_labels.insert(control, InitialLabel::StringId(id));
                }
            }
            let norm_raw = csv_col(&ch, row, "mNormalFileName");
            let normal = if norm_raw.is_empty() {
                None
            } else {
                Some(SpriteCut {
                    texture: normalize_texture_stem(norm_raw),
                    uv: [
                        csv_col(&ch, row, "mNormalLeft").parse().unwrap_or(0),
                        csv_col(&ch, row, "mNormalTop").parse().unwrap_or(0),
                        csv_col(&ch, row, "mNormalRight").parse().unwrap_or(0),
                        csv_col(&ch, row, "mNormalBottom").parse().unwrap_or(0),
                    ],
                })
            };
            let press_raw = csv_col(&ch, row, "mPressedFileName");
            let pressed = if press_raw.is_empty() {
                None
            } else {
                Some(SpriteCut {
                    texture: normalize_texture_stem(press_raw),
                    uv: [
                        csv_col(&ch, row, "mPressedLeft").parse().unwrap_or(0),
                        csv_col(&ch, row, "mPressedTop").parse().unwrap_or(0),
                        csv_col(&ch, row, "mPressedRight").parse().unwrap_or(0),
                        csv_col(&ch, row, "mPressedBottom").parse().unwrap_or(0),
                    ],
                })
            };
            let bg_op = csv_col(&ch, row, "mBackgroundOpacity").parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
            // Help info (`12`) only shows a dark strip when it actually has text, handled in `view`.
            let backdrop = if bg_op > 0.001 && control != Control::Help {
                Some([
                    csv_col(&ch, row, "mBackgroundRed").parse().unwrap_or(0),
                    csv_col(&ch, row, "mBackgroundGreen").parse().unwrap_or(0),
                    csv_col(&ch, row, "mBackgroundBlue").parse().unwrap_or(0),
                    (bg_op * 255.0).round() as u8,
                ])
            } else {
                None
            };
            let border_width = csv_col(&ch, row, "mBorderThickness").parse::<f32>().unwrap_or(0.0);
            let text_color = [
                csv_col(&ch, row, "mTextForegroundRed").parse().unwrap_or(255),
                csv_col(&ch, row, "mTextForegroundGreen").parse().unwrap_or(255),
                csv_col(&ch, row, "mTextForegroundBlue").parse().unwrap_or(255),
                255,
            ];
            let align = TextAlign::from_db(csv_col(&ch, row, "mTextAlignment").parse().unwrap_or(0));
            controls.push(ControlDef {
                control,
                role,
                rect_frac,
                normal,
                pressed,
                backdrop,
                border_width,
                font: None,
                text_color,
                align,
                group: csv_col(&ch, row, "mGroup").parse().unwrap_or(0),
                // The form installs its help label hidden, even when the row is visible.
                default_visible: control != Control::Help && csv_col(&ch, row, "mIsVisible") == "1",
                help_id: csv_col(&ch, row, "mStringTableID").parse().unwrap_or(0),
                fit_text: csv_col(&ch, row, "mFitRectToText") == "1",
                blocks_world_clicks: blocks_world_clicks(control, role),
            });
        }
        // The database supplies one row of eight. Repeat the same artwork
        // immediately below it for players 9..16, respecting the current skin.
        for i in 0..8 {
            let Some(mut icon) = controls.iter().find(|c| c.control == Control::LagIcon(i)).cloned() else {
                continue;
            };
            icon.control = Control::LagIcon(i + 8);
            if !controls.iter().any(|c| c.control == icon.control) {
                let pitch = (icon.rect_frac[3] - icon.rect_frac[1]) * 1.1;
                icon.rect_frac[1] += pitch;
                icon.rect_frac[3] += pitch;
                icon.default_visible = false;
                controls.push(icon);
            }
        }
        controls.sort_by_key(|c| c.control);
        if backgrounds.is_empty() || controls.is_empty() {
            return Err("form 11 tables contain no scott_main_game_form backgrounds or controls".to_owned());
        }
        Ok(Form11Db { backgrounds, controls, initial_labels, blink_rates })
    }
}
