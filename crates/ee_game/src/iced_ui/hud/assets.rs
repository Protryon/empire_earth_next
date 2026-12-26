//! The HUD's pictures: sprites cut from the texture sheets, the buttons' icons, the portraits and the status bars.

use super::*;

/// Normalizes a database texture path like `textures\ingamebackground_01a.sst` into a lowercase stem
/// (`ingamebackground_01a`) suitable for [`theme::texture`].
pub fn normalize_texture_stem(raw: &str) -> String {
    let s = raw.trim().replace('\\', "/");
    let file = s.rsplit('/').next().unwrap_or(&s);
    let stem = file
        .strip_suffix(".sst")
        .or_else(|| file.strip_suffix(".SST"))
        .or_else(|| file.strip_suffix(".png"))
        .unwrap_or(file);
    stem.to_ascii_lowercase()
}

/// Cuts a sprite out of `tex` using toolkit texel coordinates `[left, top, right, bottom]`, in logical (original)
/// pixels whatever the pack ([`Rgba::cut`]).
/// When `left > right`, mirrors horizontally (matching `dbuiback.csv` inclusive reversed bounds e.g. `(199,70,-1,140)`
/// which mirrors `0..200`, `(185,129,58,164)` which mirrors `59..186`).
/// When `top > bottom`, mirrors vertically (matching `dbuicontrols.csv` e.g. `(40,40,0,0)`).
pub fn cut_sprite(tex: &Rgba, uv: [i32; 4]) -> Rgba {
    let [l, t, r, b] = uv;
    let (flip_h, x0, x1) =
        if l > r { (true, r.max(0) as u32, l.max(0) as u32) } else { (false, l.max(0) as u32, r.max(0) as u32) };
    let (flip_v, y0, y1) =
        if t > b { (true, b.max(0) as u32, t.max(0) as u32) } else { (false, t.max(0) as u32, b.max(0) as u32) };
    let mut img = tex.cut(x0..x1, y0..y1);
    if flip_h {
        img = img.flip_h();
    }
    if flip_v {
        img = img.flip_v();
    }
    img
}

// =====================================================================================================================
// Assets & Pre-cut Sprite Atlas
// =====================================================================================================================

/// One row of `Data/db/dbbuttons.csv` (texture stem + 41-texel grid cell).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonIconSpec {
    pub texture: String,
    pub col: i32,
    pub row: i32,
    pub position: i32,
}

/// Lazy on-demand cache of decoded button textures and cut `image::Handle`s keyed by `dbbuttons` row ID.
#[derive(Debug, Default)]
pub(super) struct ButtonIconCache {
    textures: HashMap<String, Option<Rgba>>,
    pub(super) handles: HashMap<i32, Option<image::Handle>>,
    /// One current colour per static network icon, so changing a team frees its old texture.
    pub(super) network: HashMap<Control, ([u8; 3], image::Handle)>,
    /// Only the current display size of each normal and pressed alert face.
    pub(super) alerts: HashMap<image::Id, ([u32; 2], image::Handle)>,
}

/// The iced atlas has no mipmaps. Integrate the whole source footprint of each destination pixel
/// so thin details on a pack sprite survive minification. Weight colours by alpha to keep the
/// transparent surround from bleeding into the edges, then return straight RGBA to iced.
pub(super) fn filter_alert([w, h]: [u32; 2], pixels: &[u8], [dw, dh]: [u32; 2]) -> image::Handle {
    // In units of 1/dst of a source pixel, each destination pixel spans exactly src units.
    fn taps(i: u32, src: u32, dst: u32) -> impl Iterator<Item = (u32, u64)> {
        let (lo, hi) = (i * src, (i + 1) * src);
        (lo / dst..hi.div_ceil(dst)).map(move |j| {
            let overlap = hi.min((j + 1) * dst) - lo.max(j * dst);
            (j, u64::from(overlap))
        })
    }
    let area = u64::from(w) * u64::from(h);
    let mut out = Vec::with_capacity((dw * dh * 4) as usize);
    for y in 0..dh {
        for x in 0..dw {
            let mut rgb = [0u64; 3];
            let mut alpha = 0;
            for (sy, wy) in taps(y, h, dh) {
                for (sx, wx) in taps(x, w, dw) {
                    let i = ((sy * w + sx) * 4) as usize;
                    let weight = wx * wy * u64::from(pixels[i + 3]);
                    alpha += weight;
                    for c in 0..3 {
                        rgb[c] += weight * u64::from(pixels[i + c]);
                    }
                }
            }
            out.extend(rgb.map(|v| ((v + alpha / 2) / alpha.max(1)) as u8));
            out.push(((alpha + area / 2) / area) as u8);
        }
    }
    image::Handle::from_rgba(dw, dh, out)
}

#[cfg(not(target_os = "unknown"))]
fn load_button_specs(root: &Path) -> Result<HashMap<i32, ButtonIconSpec>, String> {
    let path = root.join("Data/db/dbbuttons.csv");
    let bytes = std::fs::read(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    parse_buttons(&bytes)
}

fn parse_buttons(bytes: &[u8]) -> Result<HashMap<i32, ButtonIconSpec>, String> {
    let (hdr, rows) = parse_eedata_csv(bytes, "dbbuttons.csv")?;
    let mut out = HashMap::with_capacity(rows.len());
    for row in &rows {
        let Ok(id) = csv_col(&hdr, row, "row").parse::<i32>() else {
            continue;
        };
        let texture = normalize_texture_stem(csv_col(&hdr, row, "mFileName"));
        if texture.is_empty() {
            continue;
        }
        let col = csv_col(&hdr, row, "mColumn").parse::<i32>().unwrap_or(0);
        let r = csv_col(&hdr, row, "mRow").parse::<i32>().unwrap_or(0);
        let position = csv_col(&hdr, row, "mPosition").parse().unwrap_or(-1);
        out.insert(id, ButtonIconSpec { texture, col, row: r, position });
    }
    Ok(out)
}

/// Cuts one `EEButtonObject` face out of `tex`:
/// 40x40 texels at `(col*41 + 1, row*41 + 1)` on atlases `>= 256` wide, or `[1..w, 1..h]` for standalone icons.
pub(in crate::iced_ui) fn cut_button_cell(tex: &Rgba, col: i32, row: i32) -> Rgba {
    // logical pixels (`Rgba::cut`): a pack atlas is cut where the original is
    let (w, h) = (tex.logical_width(), tex.logical_height());
    if w >= 256 {
        let x0 = (col.saturating_mul(41) + 1).max(0) as u32;
        let y0 = (row.saturating_mul(41) + 1).max(0) as u32;
        let x1 = (x0 + 40).min(w);
        let y1 = (y0 + 40).min(h);
        if x1 > x0 && y1 > y0 {
            return tex.cut(x0..x1, y0..y1);
        }
    } else if w > 1 && h > 1 {
        return tex.cut(1..w, 1..h);
    }
    tex.clone()
}

/// The editor only needs portraits and improvement cells from the HUD atlases.
#[derive(Clone, Debug, Default)]
#[cfg(not(target_os = "unknown"))]
pub(crate) struct UnitArt {
    pub icons: HashMap<usize, image::Handle>,
    specs: HashMap<i32, ButtonIconSpec>,
    cache: Arc<Mutex<ButtonIconCache>>,
}

#[cfg(not(target_os = "unknown"))]
impl UnitArt {
    pub(crate) fn load() -> Self {
        Self {
            icons: status_icons(&mut HashMap::new()),
            specs: load_button_specs(Path::new(".")).unwrap_or_default(),
            ..Default::default()
        }
    }

    pub(crate) fn portrait(&self, id: i32) -> Option<image::Handle> {
        button_icon(&self.cache, &self.specs, id)
    }
}

pub(super) fn button_icon(
    cache: &Mutex<ButtonIconCache>,
    specs: &HashMap<i32, ButtonIconSpec>,
    id: i32,
) -> Option<image::Handle> {
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cached) = cache.handles.get(&id) {
        return cached.clone();
    }
    let spec = specs.get(&id)?;
    if !cache.textures.contains_key(&spec.texture) {
        let loaded = theme::texture(&spec.texture).ok();
        cache.textures.insert(spec.texture.clone(), loaded);
    }
    let handle = cache.textures.get(&spec.texture).and_then(|opt| opt.as_ref()).and_then(|tex| {
        let cut = cut_button_cell(tex, spec.col, spec.row);
        (cut.width > 0 && cut.height > 0).then(|| cut.handle())
    });
    cache.handles.insert(id, handle.clone());
    handle
}

pub(super) fn status_icons(raw_textures: &mut HashMap<String, Rgba>) -> HashMap<usize, image::Handle> {
    let mut status_icons = HashMap::new();
    for i in 0..50 {
        if let Some((stem, uv)) = crate::hud::icons::icon_cell_spec(i) {
            if !raw_textures.contains_key(stem) {
                if let Ok(img) = theme::texture(stem) {
                    raw_textures.insert(stem.to_owned(), img);
                }
            }
            if let Some(tex) = raw_textures.get(stem) {
                let cut_img = cut_sprite(tex, uv);
                if cut_img.width > 0 && cut_img.height > 0 {
                    status_icons.insert(i, cut_img.handle());
                }
            }
        }
    }

    status_icons
}

// EEUIBUpgrade::UpdateCost draws the border at three times the face opacity.
pub(super) fn upgrade_border(face: Color) -> Color {
    Color { a: (face.a * 3.0).min(1.0), ..face }
}

impl StatusBarDetail {
    pub(crate) fn widget(
        &self,
        icons: &HashMap<usize, image::Handle>,
        font: Font,
        scale_y: f32,
        track_color: Color,
        text_color: Color,
    ) -> HudStatusBar {
        let frac = if self.max > 0 { (self.cur as f32 / self.max as f32).clamp(0.0, 1.0) } else { 0.0 };
        let fill_color = match self.color_code {
            1 => Color::from_rgb8(56, 132, 224),
            2 => Color::from_rgb8(224, 196, 48),
            _ => Color::from_rgb8(0, 255, 0),
        };
        let icon = self.icon_index.and_then(|i| icons.get(&i).cloned());
        let bar_text_size = (11.5 * scale_y).round().max(9.0);
        HudStatusBar::new(frac, fill_color, track_color, upgrade_border(track_color))
            .icon(icon)
            .show_backdrop(false)
            .values(self.value_top.clone(), self.value_bottom.clone(), font, bar_text_size, text_color)
    }
}

/// Preloaded form 11 database definitions, fonts, and pre-cut HUD sprite handles.
#[derive(Clone, Debug)]
pub struct Assets {
    pub db: Form11Db,
    /// Form 11's designed height (`dbuiforms` `mDesignedHeight`: its window-scaled fonts scale by it).
    pub designed_height: f32,
    pub font_regular: Font,
    pub font_bold: Font,
    /// Pre-cut sprite handles keyed by [`SpriteCut`] (avoids per-frame PNG cutting).
    pub sprites: HashMap<SpriteCut, image::Handle>,
    /// Pre-cut unit-improvement / status-box icons (`0..50`, from `status_box::icon_cell_spec`).
    pub status_icons: HashMap<usize, image::Handle>,
    /// Disabled command button dither overlay (`textures\dither.png`).
    pub dither: Option<image::Handle>,
    /// `Data/db/dbbuttons.csv` row ID -> `(texture, col, row)`.
    pub button_specs: HashMap<i32, ButtonIconSpec>,
    pub(super) button_cache: Arc<Mutex<ButtonIconCache>>,
}

impl Assets {
    pub(super) fn button_sprite(
        &self,
        control: Control,
        cut: &SpriteCut,
        rect: Rectangle,
        scale: f32,
    ) -> Option<image::Handle> {
        let source = self.sprites.get(cut)?;
        let is_alert = matches!(control, Control::CivBuilderAlert | Control::BriefingAlert);
        if !is_alert && !matches!(control, Control::Mod(_)) {
            return Some(source.clone());
        }
        let image::Handle::Rgba { width, height, pixels, .. } = source else { return Some(source.clone()) };
        let (w, h) = (*width, *height);
        let [l, t, r, b] = cut.uv;
        if is_alert && (w <= l.abs_diff(r) || h <= t.abs_diff(b)) {
            return Some(source.clone());
        }
        // Match SpriteButton's snapped physical bounds, including high-DPI backing buffers.
        let extent = |start: f32, len: f32| (((start + len) * scale).round() - (start * scale).round()).max(1.) as u32;
        let size = [extent(rect.x, rect.width).min(w), extent(rect.y, rect.height).min(h)];
        if size == [w, h] {
            return Some(source.clone());
        }
        let mut cache = self.button_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, handle)) = cache.alerts.get(&source.id()).filter(|(s, _)| *s == size) {
            return Some(handle.clone());
        }
        let handle = filter_alert([w, h], pixels, size);
        cache.alerts.insert(source.id(), (size, handle.clone()));
        Some(handle)
    }

    /// Multiply the database sprite's RGB by the player's colour and retain its alpha.
    pub(super) fn network_icon(&self, icon: Control, source: image::Handle, rgb: [f32; 3]) -> image::Handle {
        let image::Handle::Rgba { width, height, pixels, .. } = &source else { return source };
        let tint = rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let mut cache = self.button_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, handle)) = cache.network.get(&icon).filter(|(color, _)| *color == tint) {
            return handle.clone();
        }
        let mut rgba = pixels.to_vec();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            for (channel, multiplier) in pixel.iter_mut().zip(tint) {
                *channel = ((u16::from(*channel) * u16::from(multiplier) + 127) / 255) as u8;
            }
        }
        let handle = image::Handle::from_rgba(*width, *height, rgba);
        cache.network.insert(icon, (tint, handle.clone()));
        handle
    }

    /// Complete an asynchronous atlas load. A missing face may already have
    /// been drawn while its texture was in flight.
    #[cfg(target_os = "unknown")]
    pub fn supply_button_texture(&self, name: String, pixels: Rgba) {
        let mut cache = self.button_cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.handles.retain(|id, _| !self.button_specs.get(id).is_some_and(|s| s.texture == name));
        cache.textures.insert(name, Some(pixels));
    }

    /// Resolves a `dbbuttons.csv` row ID to a cached `image::Handle` (lazy-cutting on first access).
    pub fn button_icon(&self, id: i32) -> Option<image::Handle> {
        button_icon(&self.button_cache, &self.button_specs, id)
    }

    /// Loads form 11's db definitions and preloads + cuts every referenced HUD texture from `Data/Textures/`.
    #[cfg(not(target_os = "unknown"))]
    pub fn load(ui_db: &UiDb) -> Result<Self, String> {
        Self::from_tables(ui_db, Form11Db::load_from_root(Path::new("."))?, load_button_specs(Path::new("."))?)
    }

    /// Build the same sprites and button table from data that the host supplied in memory.
    pub fn from_bytes(ui_db: &UiDb, backgrounds: &[u8], controls: &[u8], buttons: &[u8]) -> Result<Self, String> {
        Self::from_tables(ui_db, Form11Db::parse_bytes(backgrounds, controls)?, parse_buttons(buttons)?)
    }

    fn from_tables(ui_db: &UiDb, mut db: Form11Db, button_specs: HashMap<i32, ButtonIconSpec>) -> Result<Self, String> {
        db.resolve_fonts(ui_db);
        let designed_height = ui_db.form(ScreenId::Hud).ok_or("dbuiforms: no form 11")?.designed_height;
        let mut raw_textures: HashMap<String, Rgba> = HashMap::new();
        let mut cuts: Vec<SpriteCut> = Vec::new();

        for bg in &db.backgrounds {
            match &bg.fill {
                BgFillSpec::Bitmap(c) | BgFillSpec::Tiled { cut: c, .. } => cuts.push(c.clone()),
                BgFillSpec::Solid(_) => {}
            }
        }
        for ctl in &db.controls {
            if let Some(c) = &ctl.normal {
                cuts.push(c.clone());
            }
            if let Some(c) = &ctl.pressed {
                cuts.push(c.clone());
            }
        }

        let mut sprites = HashMap::new();
        for c in cuts {
            if sprites.contains_key(&c) || c.texture.is_empty() {
                continue;
            }
            if !raw_textures.contains_key(&c.texture) {
                if let Ok(img) = theme::texture(&c.texture) {
                    raw_textures.insert(c.texture.clone(), img);
                }
            }
            if let Some(tex) = raw_textures.get(&c.texture) {
                let cut_img = cut_sprite(tex, c.uv);
                if cut_img.width > 0 && cut_img.height > 0 {
                    sprites.insert(c, cut_img.handle());
                }
            }
        }

        let status_icons = status_icons(&mut raw_textures);
        let dither = theme::texture("dither").ok().map(|img| img.handle());

        Ok(Assets {
            db,
            designed_height,
            font_regular: theme::sans(iced_core::font::Weight::Normal),
            font_bold: theme::sans(iced_core::font::Weight::Bold),
            sprites,
            status_icons,
            dither,
            button_specs,
            button_cache: Arc::new(Mutex::new(ButtonIconCache::default())),
        })
    }

    /// Synthetic HUD assets for unit & `iced_tiny_skia` golden tests (no `Data/` files required).
    #[cfg(test)]
    pub fn synthetic() -> Self {
        let mut db = Form11Db::builtin();
        let ui_db = UiDb::repo();
        db.resolve_fonts(&ui_db);
        let mut sprites = HashMap::new();

        let make_solid = |w: u32, h: u32, rgba: [u8; 4]| -> image::Handle {
            let mut pixels = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let edge = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
                    let c = if edge {
                        [rgba[0].saturating_sub(36), rgba[1].saturating_sub(36), rgba[2].saturating_sub(36), rgba[3]]
                    } else {
                        rgba
                    };
                    pixels.extend_from_slice(&c);
                }
            }
            Rgba { width: w, height: h, pixels, scale: 1 }.handle()
        };

        let stone = make_solid(16, 16, [132, 128, 118, 255]);
        let stone_dark = make_solid(16, 16, [92, 90, 84, 255]);
        let icon_gold = make_solid(16, 16, [196, 168, 92, 255]);
        let bevel = make_solid(16, 16, [118, 120, 116, 255]);
        let bevel_down = make_solid(16, 16, [84, 86, 82, 255]);
        let cancel_red = make_solid(16, 16, [148, 44, 40, 255]);

        for bg in &db.backgrounds {
            match &bg.fill {
                BgFillSpec::Bitmap(c) | BgFillSpec::Tiled { cut: c, .. } => {
                    let handle = if c.texture.contains("01b") { stone_dark.clone() } else { stone.clone() };
                    sprites.entry(c.clone()).or_insert(handle);
                }
                BgFillSpec::Solid(_) => {}
            }
        }
        for ctl in &db.controls {
            if let Some(c) = &ctl.normal {
                let h = if c.texture.contains("cancel") {
                    cancel_red.clone()
                } else if c.texture.contains("topbuttons") {
                    icon_gold.clone()
                } else {
                    bevel.clone()
                };
                sprites.entry(c.clone()).or_insert(h);
            }
            if let Some(c) = &ctl.pressed {
                sprites.entry(c.clone()).or_insert_with(|| bevel_down.clone());
            }
        }

        Assets {
            db,
            designed_height: ui_db.form(ScreenId::Hud).map_or(1200.0, |f| f.designed_height),
            font_regular: theme::sans(iced_core::font::Weight::Normal),
            font_bold: theme::sans(iced_core::font::Weight::Bold),
            sprites,
            status_icons: HashMap::new(),
            dither: None,
            button_specs: HashMap::new(),
            button_cache: Arc::new(Mutex::new(ButtonIconCache::default())),
        }
    }
}
