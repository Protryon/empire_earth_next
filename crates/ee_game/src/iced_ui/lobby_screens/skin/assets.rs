//! The skin's pictures, read from the lobby's folder.

use super::*;

/// All artwork, 9-slice skins, and pure-Rust layout geometry for the lobby screens.
#[derive(Clone, Debug)]
pub struct LobbySkinAssets {
    pub layout: LobbyLayout,
    pub main_bg: image::Handle,
    pub main_bg_tile: image::Handle,
    pub fleet_bg: image::Handle,
    pub game_logo: image::Handle,
    pub sierra_logo: image::Handle,
    pub default_banner: image::Handle,
    pub tab_border: LobbyNineSlice,
    pub dialog_back: LobbyNineSlice,
    pub tabs: LobbyButtonFrames,
    pub menu_button: LobbyButtonFrames,
    pub option_button: LobbyButtonFrames,
    pub header_button: LobbyButtonFrames,
    pub checkbox: LobbyCheckFrames,
    pub radio: LobbyCheckFrames,
    pub combo_button: LobbySimpleFrames,
    pub close_button: LobbySimpleFrames,
    pub password_icon: image::Handle,
    /// `ServerListCtrl.GameNotExpanded` / `GameExpanded` (Icons/GameClosed.png, Icons/GameOpen.png, 16 x 16): the
    /// game list's details arrow
    pub game_closed_icon: image::Handle,
    pub game_open_icon: image::Handle,
    /// `ServerListCtrl.SkillNovice` .. `SkillExpert` (Icons/Skill*.png, 16 x 16): the Skill column's skills 1 to 4
    /// (`SkillOpen`, skill 0, is blank)
    pub skill_icons: [image::Handle; 4],
    /// `GameUserListCtrl.Ready` (Icons/BlueCheck.png), `LobbyGlobal.Searching` (Icons/Flashlight.png) and
    /// `ServerListCtrl.PingFailed` (Icons/Tombstone.png): the connect dialog's lines
    pub ready_icon: image::Handle,
    pub searching_icon: image::Handle,
    pub failed_icon: image::Handle,
}

impl LobbySkinAssets {
    /// Large lobby background and logo pictures that must upload synchronously before frame 1
    /// (prevents `iced_wgpu` background-upload race where `bkg_fleet.jpg` misses the first frame).
    pub fn preload_handles(&self) -> Vec<image::Handle> {
        vec![
            self.main_bg.clone(),
            self.main_bg_tile.clone(),
            self.fleet_bg.clone(),
            self.game_logo.clone(),
            self.sierra_logo.clone(),
            self.default_banner.clone(),
        ]
    }
}

fn find_lobby_file(rel: &str) -> Option<PathBuf> {
    let base = Path::new("Data/WONLobby Resources");
    let direct = base.join(rel);
    if direct.is_file() {
        return Some(direct);
    }
    // Case-insensitive fallback for Linux filesystems.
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

fn load_lobby_png(rel: &str) -> Result<Rgba, String> {
    let path = find_lobby_file(rel).ok_or_else(|| format!("missing lobby skin asset: {rel}"))?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_png(&path, &bytes)
}

fn decode_png(path: &Path, bytes: &[u8]) -> Result<Rgba, String> {
    let png = ee_base::png::png_to_texture(&[bytes])
        .map_err(|e| format!("{}: {}", path.display(), String::from_utf8_lossy(&e.0)))?;
    let frame = png.frames.first().ok_or_else(|| format!("{}: no frame", path.display()))?;
    Ok(match frame.channels {
        4 => Rgba { width: frame.width, height: frame.height, pixels: frame.pixels.clone(), scale: 1 },
        _ => Rgba::from_rgb(frame.width, frame.height, &frame.pixels),
    })
}

fn load_lobby_jpg(rel: &str) -> Result<Rgba, String> {
    let path = find_lobby_file(rel).ok_or_else(|| format!("missing lobby image asset: {rel}"))?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_jpg(&path, &bytes)
}

fn decode_jpg(path: &Path, bytes: &[u8]) -> Result<Rgba, String> {
    let mut input = ee_base::jpeg::SliceInput { data: bytes, pos: 0 };
    let (w, h, px) = ee_base::jpeg::decode_argb(&mut input)
        .map_err(|e| format!("{}: jpeg decode failed ({e:?})", path.display()))?;
    let mut pixels = Vec::with_capacity(px.len() * 4);
    for argb in px {
        let r = ((argb >> 16) & 0xFF) as u8;
        let g = ((argb >> 8) & 0xFF) as u8;
        let b = (argb & 0xFF) as u8;
        pixels.extend_from_slice(&[r, g, b, 255]);
    }
    Ok(Rgba { width: w, height: h, pixels, scale: 1 })
}

fn load_lobby_handle(rel: &str) -> Result<image::Handle, String> {
    if rel.ends_with(".jpg") || rel.ends_with(".JPG") {
        Ok(load_lobby_jpg(rel)?.handle())
    } else {
        Ok(load_lobby_png(rel)?.handle())
    }
}

fn solid_rgba(w: u32, h: u32, rgba: [u8; 4]) -> Rgba {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        pixels.extend_from_slice(&rgba);
    }
    Rgba { width: w, height: h, pixels, scale: 1 }
}

#[cfg(test)]
fn framed_rgba(w: u32, h: u32, fill: [u8; 4], border: [u8; 4]) -> Rgba {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let edge = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
            pixels.extend_from_slice(if edge { &border } else { &fill });
        }
    }
    Rgba { width: w, height: h, pixels, scale: 1 }
}

impl LobbySkinAssets {
    /// The lobby's big pictures (the backdrops, the logos, the banner), uploaded before a lobby screen's first frame
    /// (`Overlay::preload`): iced_wgpu draws nothing for a picture until its upload is done.
    pub fn preload_images(&self) -> Vec<image::Handle> {
        vec![
            self.main_bg.clone(),
            self.main_bg_tile.clone(),
            self.fleet_bg.clone(),
            self.game_logo.clone(),
            self.sierra_logo.clone(),
            self.default_banner.clone(),
        ]
    }

    /// Deterministic synthetic assets for headless unit tests.
    #[cfg(test)]
    pub fn synthetic() -> Self {
        let strip5 = |fill: [u8; 4], active: [u8; 4], border: [u8; 4]| {
            let mut pixels = vec![0u8; 160 * 24 * 4];
            for f in 0..5u32 {
                let c = match f {
                    1 | 3 => active,
                    2 => [64, 64, 64, 255],
                    _ => fill,
                };
                for y in 0..24u32 {
                    for x in 0..32u32 {
                        let gx = f * 32 + x;
                        let idx = ((y * 160 + gx) * 4) as usize;
                        let edge = x == 0 || y == 0 || x == 31 || y == 23;
                        pixels[idx..idx + 4].copy_from_slice(if edge { &border } else { &c });
                    }
                }
            }
            Rgba { width: 160, height: 24, pixels, scale: 1 }
        };
        let strip8 = || {
            let mut pixels = vec![0u8; 160 * 20 * 4];
            for f in 0..8u32 {
                let checked = f >= 4;
                for y in 0..20u32 {
                    for x in 0..20u32 {
                        let gx = f * 20 + x;
                        let idx = ((y * 160 + gx) * 4) as usize;
                        let edge = x == 2 || y == 2 || x == 17 || y == 17;
                        let inner = checked && (6..14).contains(&x) && (6..14).contains(&y);
                        let px = if inner {
                            [95, 220, 110, 255]
                        } else if edge {
                            [190, 190, 190, 255]
                        } else if (3..17).contains(&x) && (3..17).contains(&y) {
                            [18, 22, 30, 255]
                        } else {
                            [0, 0, 0, 0]
                        };
                        pixels[idx..idx + 4].copy_from_slice(&px);
                    }
                }
            }
            Rgba { width: 160, height: 20, pixels, scale: 1 }
        };
        let strip4 = |fill: [u8; 4]| {
            let mut pixels = vec![0u8; 80 * 20 * 4];
            for f in 0..4u32 {
                for y in 0..20u32 {
                    for x in 0..20u32 {
                        let gx = f * 20 + x;
                        let idx = ((y * 80 + gx) * 4) as usize;
                        let edge = x == 0 || y == 0 || x == 19 || y == 19;
                        let px = if edge { [200, 200, 200, 255] } else { fill };
                        pixels[idx..idx + 4].copy_from_slice(&px);
                    }
                }
            }
            Rgba { width: 80, height: 20, pixels, scale: 1 }
        };
        LobbySkinAssets {
            layout: LobbyLayout::new(),
            main_bg: solid_rgba(64, 48, [34, 24, 18, 255]).handle(),
            main_bg_tile: solid_rgba(32, 32, [214, 204, 192, 255]).handle(),
            fleet_bg: solid_rgba(64, 48, [18, 24, 34, 255]).handle(),
            game_logo: framed_rgba(64, 36, [236, 228, 210, 255], [140, 120, 90, 255]).handle(),
            sierra_logo: solid_rgba(32, 10, [110, 110, 110, 255]).handle(),
            default_banner: framed_rgba(96, 16, [230, 230, 230, 255], [60, 60, 60, 255]).handle(),
            tab_border: LobbyNineSlice::cut(
                &framed_rgba(16, 16, [0, 0, 0, 0], [180, 180, 180, 255]),
                [3, 3, 3, 3],
                true,
            ),
            dialog_back: LobbyNineSlice::cut(
                &framed_rgba(64, 64, [24, 34, 62, 255], [190, 198, 212, 255]),
                [12, 12, 12, 12],
                false,
            ),
            tabs: LobbyButtonFrames::cut_strip(
                &strip5([20, 20, 20, 255], [0, 0, 0, 255], [153, 153, 102, 255]),
                [6, 4, 6, 4],
            ),
            menu_button: LobbyButtonFrames::cut_strip(
                &strip5([20, 20, 20, 255], [36, 32, 22, 255], [153, 153, 102, 255]),
                [6, 4, 6, 4],
            ),
            option_button: LobbyButtonFrames::cut_strip(
                &strip5([12, 14, 18, 190], [28, 32, 42, 220], [180, 180, 180, 255]),
                [6, 4, 6, 4],
            ),
            header_button: LobbyButtonFrames::cut_strip(
                &strip5([12, 14, 18, 140], [28, 32, 42, 180], [200, 200, 200, 255]),
                [2, 2, 2, 2],
            ),
            checkbox: LobbyCheckFrames::cut_strip(&strip8()),
            radio: LobbyCheckFrames::cut_strip(&strip8()),
            combo_button: LobbySimpleFrames::cut_strip(&strip4([75, 75, 82, 255])),
            close_button: LobbySimpleFrames::cut_strip(&strip4([120, 52, 46, 255])),
            password_icon: solid_rgba(16, 16, [235, 200, 70, 255]).handle(),
            game_closed_icon: solid_rgba(16, 16, [206, 8, 8, 255]).handle(),
            game_open_icon: solid_rgba(16, 16, [8, 206, 8, 255]).handle(),
            skill_icons: std::array::from_fn(|i| solid_rgba(16, 16, [40 * i as u8, 200, 200, 255]).handle()),
            ready_icon: solid_rgba(16, 16, [60, 110, 230, 255]).handle(),
            searching_icon: solid_rgba(16, 16, [230, 220, 120, 255]).handle(),
            failed_icon: solid_rgba(16, 16, [150, 150, 150, 255]).handle(),
        }
    }

    /// Loads the real lobby textures from `Data/WONLobby Resources/` with pure-Rust layout geometry.
    pub fn load() -> Result<Self, String> {
        let main_bg = load_lobby_handle("Images/main_menu_compilation.jpg")?;
        let main_bg_tile = load_lobby_handle("Images/MainBackgroundTile.jpg")?;
        let fleet_bg = load_lobby_handle("Images/bkg_fleet.jpg")?;
        let game_logo_img = load_lobby_jpg("Images/Logo.jpg")?;
        let sierra_logo_img = load_lobby_png("Images/SierraLogo.png")?;
        let default_banner_img = load_lobby_jpg("Images/DefaultBanner.jpg")?;

        let layout = LobbyLayout::new();
        let sk = &layout.skin;

        let tab_border_img = load_lobby_png("Skin/TabBorder.png")?;
        let dialog_back_img = load_lobby_png("Skin/Dialog2.png")?;
        let tabs_img = load_lobby_png("Skin/Tabs.png")?;
        let menu_btn_img = load_lobby_png("Skin/MenuButtons.png")?;
        let option_btn_img = load_lobby_png("Skin/OptionButtons.png")?;
        let checkbox_img = load_lobby_png("Skin/Checkbox.png")?;
        let radio_img = load_lobby_png("Skin/Radio.png")?;
        let combo_img = load_lobby_png("Skin/ComboButton.png")?;
        let close_img = load_lobby_png("Skin/CloseButton.png")?;

        let password_icon = load_lobby_handle("Icons/Password.png")
            .unwrap_or_else(|_| solid_rgba(16, 16, [235, 200, 70, 255]).handle());
        let game_closed_icon = load_lobby_handle("Icons/GameClosed.png")?;
        let game_open_icon = load_lobby_handle("Icons/GameOpen.png")?;
        let skill_icons = [
            load_lobby_handle("Icons/SkillNovice.png")?,
            load_lobby_handle("Icons/SkillIntermediate.png")?,
            load_lobby_handle("Icons/SkillAdvanced.png")?,
            load_lobby_handle("Icons/SkillExpert.png")?,
        ];
        let ready_icon = load_lobby_handle("Icons/BlueCheck.png")?;
        let searching_icon = load_lobby_handle("Icons/Flashlight.png")?;
        let failed_icon = load_lobby_handle("Icons/Tombstone.png")?;

        let tab_border = LobbyNineSlice::cut_tiled(
            &tab_border_img,
            sk.tab_frame_borders.edges,
            true,
            sk.tab_frame_borders.tile_horz,
            sk.tab_frame_borders.tile_vert,
        );
        let dialog_back = LobbyNineSlice::cut_tiled(
            &dialog_back_img,
            sk.dialog_back_borders.edges,
            false,
            sk.dialog_back_borders.tile_horz,
            sk.dialog_back_borders.tile_vert,
        );
        let tabs = LobbyButtonFrames::cut_strip(&tabs_img, sk.tab_button_borders.edges);
        let menu_button = LobbyButtonFrames::cut_strip(&menu_btn_img, sk.push_button_borders.edges);
        let option_button = LobbyButtonFrames::cut_strip(&option_btn_img, sk.push_button_borders.edges);
        // `TransparentHeaderButton` (`_LobbySkin.cfg`) uses `OptionButtons.png` with transparent interior.
        let header_button = LobbyButtonFrames::cut_strip_opts(&option_btn_img, sk.header_button_borders.edges, true);
        let combo_button = LobbySimpleFrames::cut_strip_borders(&combo_img, sk.combo_button_borders.edges);

        Ok(LobbySkinAssets {
            layout,
            main_bg,
            main_bg_tile,
            fleet_bg,
            game_logo: game_logo_img.handle(),
            sierra_logo: sierra_logo_img.handle(),
            default_banner: default_banner_img.handle(),
            tab_border,
            dialog_back,
            tabs,
            menu_button,
            option_button,
            header_button,
            checkbox: LobbyCheckFrames::cut_strip(&checkbox_img),
            radio: LobbyCheckFrames::cut_strip(&radio_img),
            combo_button,
            close_button: LobbySimpleFrames::cut_strip(&close_img),
            password_icon,
            game_closed_icon,
            game_open_icon,
            skill_icons,
            ready_icon,
            searching_icon,
            failed_icon,
        })
    }
}
