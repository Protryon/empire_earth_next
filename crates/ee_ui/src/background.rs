use crate::form_state::and_in_place;
use crate::rect::{um_floor, UiRect};

/// `GERectangle::And(other, out)`: the overlap, `None` when there is none.
pub fn and(r: &UiRect, other: &UiRect) -> Option<UiRect> {
    let mut out = *r;
    and_in_place(&mut out, other).then_some(out)
}

/// `UIForm::DrawBackground(bitmap, rect, draw, tile)`: a bitmap tiled over the tile area from its top left, one piece
/// per tile under the rectangle; `draw(piece, location)` gets the piece of the bitmap's draw rectangle and where it
/// goes. The tile size is the draw rectangle's, floored to whole pixels.
pub trait FormTileHost {
    fn draw(&mut self, piece: UiRect, location: (f32, f32));
}

/// See [`FormTileHost`].
pub(crate) fn form_tiles(h: &mut impl FormTileHost, rect: UiRect, draw: UiRect, tiles: UiRect) {
    let Some(clipped) = and(&rect, &tiles) else {
        return;
    };
    let tile_w = um_floor(draw.width()) as u32;
    let tile_h = um_floor(draw.height()) as u32;
    let first_row = um_floor((clipped.top - tiles.top) / tile_h as f32) as u32;
    let last_row = um_floor((clipped.bottom - tiles.top) / tile_h as f32) as u32;
    let first_column = um_floor((clipped.left - tiles.left) / tile_w as f32) as u32;
    let last_column = um_floor((clipped.right - tiles.left) / tile_w as f32) as u32;
    let mut row = first_row;
    while row <= last_row {
        let mut column = first_column;
        while column <= last_column {
            let px = tiles.left + column.wrapping_mul(tile_w) as f32;
            let py = tiles.top + row.wrapping_mul(tile_h) as f32;
            let mut tile = UiRect::new(px, py, px + tile_w as f32, py + tile_h as f32);
            if and_in_place(&mut tile, &clipped) && tile.width() > 0.0 && tile.height() > 0.0 {
                let location = (tile.left, tile.top);
                let (ox, oy) = (draw.left, draw.top);
                tile.left = tile.left + ox - px;
                tile.right = tile.right + ox - px;
                tile.bottom = oy + tile.bottom - py;
                tile.top = tile.top + oy - py;
                h.draw(tile, location);
            }
            if column == u32::MAX {
                break;
            }
            column += 1;
        }
        if row == u32::MAX {
            break;
        }
        row += 1;
    }
}
