//! The skin's stretched borders: cut from a picture and drawn at any size.

use super::*;

/// A 9-slice image cut into 9 handles (`tl, t, tr, l, c, r, bl, b, br`).
#[derive(Clone, Debug)]
pub struct LobbyNineSlice {
    pub slices: [image::Handle; 9],
    pub borders: [f32; 4], // [left, top, right, bottom]
    pub center_size: [f32; 2],
    pub skip_center: bool,
    pub tile_horz: bool,
    pub tile_vert: bool,
}

impl LobbyNineSlice {
    pub fn cut(img: &Rgba, borders: [u32; 4], skip_center: bool) -> Self {
        Self::cut_tiled(img, borders, skip_center, false, false)
    }

    pub fn cut_tiled(img: &Rgba, borders: [u32; 4], skip_center: bool, tile_horz: bool, tile_vert: bool) -> Self {
        let w = img.width.max(1);
        let h = img.height.max(1);
        let l = borders[0].min(w / 2);
        let t = borders[1].min(h / 2);
        let r = borders[2].min(w - l);
        let b = borders[3].min(h - t);
        let x1 = l;
        let x2 = w.saturating_sub(r).max(x1);
        let y1 = t;
        let y2 = h.saturating_sub(b).max(y1);

        let cut_h = |xr: std::ops::Range<u32>, yr: std::ops::Range<u32>| {
            let xr = if xr.is_empty() { 0..1.min(w) } else { xr };
            let yr = if yr.is_empty() { 0..1.min(h) } else { yr };
            img.cut(xr, yr).handle()
        };

        LobbyNineSlice {
            slices: [
                cut_h(0..x1, 0..y1),
                cut_h(x1..x2, 0..y1),
                cut_h(x2..w, 0..y1),
                cut_h(0..x1, y1..y2),
                cut_h(x1..x2, y1..y2),
                cut_h(x2..w, y1..y2),
                cut_h(0..x1, y2..h),
                cut_h(x1..x2, y2..h),
                cut_h(x2..w, y2..h),
            ],
            borders: [l as f32, t as f32, r as f32, b as f32],
            center_size: [(x2 - x1).max(1) as f32, (y2 - y1).max(1) as f32],
            skip_center,
            tile_horz,
            tile_vert,
        }
    }

    pub fn draw<R: UiRenderer>(&self, renderer: &mut R, bounds: Rectangle, sx: f32, sy: f32, viewport: &Rectangle) {
        let Some(clip) = bounds.intersection(viewport) else { return };
        let x0 = bounds.x.round();
        let y0 = bounds.y.round();
        let x3 = (bounds.x + bounds.width).round();
        let y3 = (bounds.y + bounds.height).round();
        let bw = (x3 - x0).max(0.0);
        let bh = (y3 - y0).max(0.0);
        if bw <= 0.0 || bh <= 0.0 {
            return;
        }
        let l = (self.borders[0] * sx).round().min(bw * 0.5);
        let t = (self.borders[1] * sy).round().min(bh * 0.5);
        let r = (self.borders[2] * sx).round().min(bw - l);
        let b = (self.borders[3] * sy).round().min(bh - t);
        let x1 = x0 + l;
        let x2 = x3 - r;
        let y1 = y0 + t;
        let y2 = y3 - b;

        let rects = [
            Rectangle { x: x0, y: y0, width: x1 - x0, height: y1 - y0 },
            Rectangle { x: x1, y: y0, width: x2 - x1, height: y1 - y0 },
            Rectangle { x: x2, y: y0, width: x3 - x2, height: y1 - y0 },
            Rectangle { x: x0, y: y1, width: x1 - x0, height: y2 - y1 },
            Rectangle { x: x1, y: y1, width: x2 - x1, height: y2 - y1 },
            Rectangle { x: x2, y: y1, width: x3 - x2, height: y2 - y1 },
            Rectangle { x: x0, y: y2, width: x1 - x0, height: y3 - y2 },
            Rectangle { x: x1, y: y2, width: x2 - x1, height: y3 - y2 },
            Rectangle { x: x2, y: y2, width: x3 - x2, height: y3 - y2 },
        ];
        let tile_w = (self.center_size[0] * sx).round().max(1.0);
        let tile_h = (self.center_size[1] * sy).round().max(1.0);
        for (i, rect) in rects.into_iter().enumerate() {
            if i == 4 && self.skip_center {
                continue;
            }
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }
            let do_th = self.tile_horz && matches!(i, 1 | 4 | 7);
            let do_tv = self.tile_vert && matches!(i, 3..=5);
            if !do_th && !do_tv {
                let pic =
                    image::Image::new(self.slices[i].clone()).filter_method(image::FilterMethod::Nearest).snap(true);
                renderer.draw_image(pic, rect, clip);
            } else if let Some(sub_clip) = rect.intersection(&clip) {
                let step_x = if do_th { tile_w } else { rect.width };
                let step_y = if do_tv { tile_h } else { rect.height };
                let cols = if do_th { (rect.width / step_x).ceil().max(1.0) as u32 } else { 1 };
                let rows = if do_tv { (rect.height / step_y).ceil().max(1.0) as u32 } else { 1 };
                for rr in 0..rows {
                    let ty = rect.y + (rr as f32) * step_y;
                    for cc in 0..cols {
                        let tx = rect.x + (cc as f32) * step_x;
                        let trect = Rectangle { x: tx, y: ty, width: step_x, height: step_y };
                        if trect.intersection(&sub_clip).is_some() {
                            let pic = image::Image::new(self.slices[i].clone())
                                .filter_method(image::FilterMethod::Nearest)
                                .snap(true);
                            renderer.draw_image(pic, trect, sub_clip);
                        }
                    }
                }
            }
        }
    }
}

/// 5-state horizontal strip of 9-slice button frames: `[normal, pressed_or_checked, disabled, over, default]`.
#[derive(Clone, Debug)]
pub struct LobbyButtonFrames {
    pub frames: [LobbyNineSlice; 5],
}

impl LobbyButtonFrames {
    pub fn cut_strip(strip: &Rgba, borders: [u32; 4]) -> Self {
        Self::cut_strip_opts(strip, borders, false)
    }

    pub fn cut_strip_opts(strip: &Rgba, borders: [u32; 4], skip_center: bool) -> Self {
        let cell_w = (strip.width / 5).max(1);
        let h = strip.height.max(1);
        let frame = |i: u32| {
            let x0 = i * cell_w;
            let x1 = if i == 4 { strip.width } else { (x0 + cell_w).min(strip.width) };
            LobbyNineSlice::cut(&strip.cut(x0..x1, 0..h), borders, skip_center)
        };
        LobbyButtonFrames { frames: [frame(0), frame(1), frame(2), frame(3), frame(4)] }
    }
}

/// 8-state checkbox/radio strip (`Checkbox.png` / `Radio.png`, 160x20 -> 8 frames of 20x20).
#[derive(Clone, Debug)]
pub struct LobbyCheckFrames {
    pub frames: [image::Handle; 8],
}

impl LobbyCheckFrames {
    pub fn cut_strip(strip: &Rgba) -> Self {
        let cell_w = (strip.width / 8).max(1);
        let h = strip.height.max(1);
        let f = |i: u32| {
            let x0 = i * cell_w;
            let x1 = (x0 + cell_w).min(strip.width);
            strip.cut(x0..x1, 0..h).handle()
        };
        LobbyCheckFrames { frames: [f(0), f(1), f(2), f(3), f(4), f(5), f(6), f(7)] }
    }
}

/// Integer floor 9-slice resample matching `ee_won_gui::StretchImage` (`floor(d * src / dst)`).
fn stretch_9slice_floor(src: &Rgba, borders: [u32; 4], dw: u32, dh: u32) -> Rgba {
    let sw = src.width.max(1);
    let sh = src.height.max(1);
    let l = borders[0].min(sw / 2).min(dw / 2);
    let t = borders[1].min(sh / 2).min(dh / 2);
    let r = borders[2].min(sw - l).min(dw - l);
    let b = borders[3].min(sh - t).min(dh - t);
    let mut pixels = vec![0u8; (dw * dh * 4) as usize];
    let map = |d: u32, dl: u32, dr: u32, dlen: u32, slen: u32| -> u32 {
        if d < dl {
            d
        } else if d >= dlen - dr {
            slen - (dlen - d)
        } else {
            let smid = slen.saturating_sub(dl + dr).max(1);
            let dmid = dlen.saturating_sub(dl + dr).max(1);
            dl + ((d - dl) * smid) / dmid
        }
    };
    for dy in 0..dh {
        let sy = map(dy, t, b, dh, sh).min(sh - 1);
        for dx in 0..dw {
            let sx = map(dx, l, r, dw, sw).min(sw - 1);
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((dy * dw + dx) * 4) as usize;
            pixels[di..di + 4].copy_from_slice(&src.pixels[si..si + 4]);
        }
    }
    Rgba { width: dw, height: dh, pixels, scale: 1 }
}

/// 4-state simple button strip (`CloseButton.png`, `ComboButton.png`, 80x20 -> 4 frames of 20x20).
#[derive(Clone, Debug)]
pub struct LobbySimpleFrames {
    pub frames: [image::Handle; 4],
    pub slices: [LobbyNineSlice; 4],
    pub baked_18x23: [image::Handle; 4],
    pub baked_18x21: [image::Handle; 4],
}

impl LobbySimpleFrames {
    pub fn cut_strip(strip: &Rgba) -> Self {
        Self::cut_strip_borders(strip, [1, 1, 1, 1])
    }

    pub fn cut_strip_borders(strip: &Rgba, borders: [u32; 4]) -> Self {
        let cell_w = (strip.width / 4).max(1);
        let h = strip.height.max(1);
        let cell = |i: u32| {
            let x0 = i * cell_w;
            let x1 = (x0 + cell_w).min(strip.width);
            strip.cut(x0..x1, 0..h)
        };
        let f = |i: u32| cell(i).handle();
        let s = |i: u32| LobbyNineSlice::cut(&cell(i), borders, false);
        let b23 = |i: u32| stretch_9slice_floor(&cell(i), borders, 18, 23).handle();
        let b21 = |i: u32| stretch_9slice_floor(&cell(i), borders, 18, 21).handle();
        LobbySimpleFrames {
            frames: [f(0), f(1), f(2), f(3)],
            slices: [s(0), s(1), s(2), s(3)],
            baked_18x23: [b23(0), b23(1), b23(2), b23(3)],
            baked_18x21: [b21(0), b21(1), b21(2), b21(3)],
        }
    }
}
