//! The game's two background classes' C++ bodies in Rust over one-statement C++ shims (UI lane round 8; the shims
//! are `ee_screenscpp_gb_*` and `_mb_*` in `User Interface Thread/EEUIBGenericBackground.cpp`): the framed background's constructor and `Open`; the campaign map
//! background's `LoadBackground` (the image cut into 256 x 256 textures). `bg` is the background.

use crate::screens::game_cpp::Cpp;

/// The framed background's constructor body (`color` its `GEColor*`).
pub(crate) fn construct(c: &mut impl Cpp, bg: usize, opacity: f32, flags: u32, color: usize, sx: f32, sy: f32) {
    c.gb_set_opacity(bg, opacity);
    c.gb_set_flags(bg, flags);
    c.gb_set_color(bg, color);
    c.gb_set_scale_x(bg, sx);
    c.gb_set_scale_y(bg, sy);
}

/// `EEUIBGenericBackground::Open`: the base's open, the frame scaled to the window against the form's designed size.
pub(crate) fn open(c: &mut impl Cpp, bg: usize) {
    c.gb_base_open(bg);
    let sx = c.gb_window_width() / c.gb_designed_width(bg);
    c.gb_set_scale_x(bg, sx);
    let sy = c.gb_window_height() / c.gb_designed_height(bg);
    c.gb_set_scale_y(bg, sy);
}

/// `EEUIBMapBackground::LoadBackground`: the campaign map image (from the saved game's resources, else the startup
/// path; PNG, else JPG) cut into 256 x 256 textures, one per cell, and kept whole for the iced UI; the last step's
/// result.
pub(crate) fn load_map(c: &mut impl Cpp, bg: usize) -> i64 {
    c.mb_forget_picture(bg);
    c.mb_file_clear();
    c.mb_image_clear();
    c.mb_directory_reset();
    let secondary = c.mb_secondary_surface();
    let screen = c.mb_screen();
    c.mb_desc_reset();
    c.mb_desc_pixel_format(secondary);
    c.mb_desc_pixel_depth(secondary);
    c.mb_desc_system_memory();
    c.mb_desc_volatility(1);
    c.mb_desc_m14(0);
    c.mb_desc_mip_levels(0);
    c.mb_desc_3d(false);
    c.mb_desc_transparency(false);
    let mut result = c.mb_open_save_game_file(bg);
    if result != 0 {
        c.mb_directory_volume();
        c.mb_directory_directory();
        let path = c.mb_path_new();
        c.mb_path_add(path);
        result = c.mb_path_find(path, bg);
        c.mb_path_dereference(path);
        if result != 0 {
            return result;
        }
    }
    let png = c.mb_is_png();
    result = if png { c.mb_attributes_png() } else { c.mb_attributes_jpg() };
    if result == 0 {
        c.mb_create_image(screen);
        result = if png { c.mb_load_png() } else { c.mb_load_jpg() };
        if result == 0 {
            // the same picture for the iced UI's backdrop (iced_ui/bridge/menus.rs), decoded once
            c.mb_keep_picture(bg);
            result = cut_cells(c, bg, screen);
        }
        // the image surface released also when its load failed
        if c.mb_image() {
            c.mb_image_dereference();
        }
    }
    if c.mb_file() {
        c.mb_file_delete();
    }
    result
}

/// The loaded image's 256 x 256 cells as the background's textures; the last cell's result.
fn cut_cells(c: &mut impl Cpp, bg: usize, screen: usize) -> i64 {
    let (width, height) = (c.mb_width(), c.mb_height());
    let columns = (width >> 8) + (width & 0xff != 0) as u32;
    let rows = (height >> 8) + (height & 0xff != 0) as u32;
    c.mb_cell_desc();
    c.mb_cell_texture();
    c.mb_cell_width(256);
    c.mb_cell_height(256);
    c.mb_columns_rows(bg, columns, rows);
    c.mb_texture_description(bg);
    c.mb_texture_rectangle(bg, width.wrapping_sub(1) as f32, height.wrapping_sub(1) as f32);
    let mut result = 0;
    for column in 0..columns {
        let x = column * 256;
        for row in 0..rows {
            let y = row * 256;
            let right = (x + 256).min(width);
            let bottom = (y + 256).min(height);
            result = c.mb_create_cell(screen);
            if result == 0 {
                c.mb_source(x as f32, y as f32, right as f32, bottom as f32);
                c.mb_destination((right - x) as f32, (bottom - y) as f32);
                result = c.mb_copy();
                if result == 0 {
                    let texture = c.mb_make_texture(screen);
                    if texture != 0 {
                        c.mb_cell_texture_set(bg, texture, column, row);
                    }
                }
                c.mb_cell_dereference();
            }
        }
    }
    result
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use crate::screens::game_cpp::Ffi;

    /// `EEUIBGenericBackground`'s constructor's body (`color` the `GEColor*`).
    pub fn ee_screens_gb_construct(bg: usize, opacity: f32, flags: u32, color: usize, sx: f32, sy: f32) {
        super::construct(&mut Ffi, bg, opacity, flags, color, sx, sy)
    }
    /// `EEUIBGenericBackground::Open`.
    pub fn ee_screens_gb_open(bg: usize) {
        super::open(&mut Ffi, bg)
    }
    /// `EEUIBMapBackground::LoadBackground`.
    pub fn ee_screens_mb_load(bg: usize) -> i64 {
        super::load_map(&mut Ffi, bg)
    }
}

#[cfg(test)]
#[path = "backgrounds_calls_tests.rs"]
mod tests;
