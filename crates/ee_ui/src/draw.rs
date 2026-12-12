//! Text clipping used by the historical form replay.

use crate::form_state::intersects;
use crate::rect::UiRect;

/// The text draws of `UIForm::DrawClippedText`: `Draw(text, rectangle, drawing surface)` -> its result.
pub trait TextDraw {
    fn draw(&mut self, r: UiRect) -> i32;
}

/// What the form clips a text draw against, as `DrawClippedText` tests it in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Clipping {
    /// The form's clip rectangles (at least one).
    Rectangles(Vec<UiRect>),
    /// No clip rectangle, a copied popup: whether the drawing control is the popup (`mCopiedPopup ==
    /// mControls[control->GetIndex()]`), the popup's rectangle and its copied draw rectangle.
    Popup { is_control: bool, rect: UiRect, draw_rect: UiRect },
    /// No clip rectangle, no popup: the IME candidate window's copied rectangle while it is drawn.
    Plain { candidate: Option<UiRect> },
}

/// `RemoveIntersectingRectangle(other, out)` appending to `out` (`existing` = its size before the call).
fn remove_intersecting(r: &UiRect, other: &UiRect, out: &mut Vec<UiRect>) {
    let g = |x: &UiRect| ee_base::math::types::GeRectangle::new(x.left, x.top, x.right, x.bottom);
    let existing = out.len();
    g(r).remove_intersecting(&g(other), existing, |p| out.push(UiRect::new(p.left, p.top, p.right, p.bottom)));
}

/// The pieces of `r` drawn while `around` covers part of it, stopping at the first draw that fails.
fn draw_pieces(h: &mut impl TextDraw, pieces: &[UiRect]) -> i32 {
    let mut result = 0;
    for p in pieces {
        if result != 0 {
            break;
        }
        result = h.draw(*p);
    }
    result
}

/// `UIForm::DrawClippedText(r, text, control)`: the text drawn into `r` whole, or into the pieces of `r` outside
/// the rectangles that cover it (none when they cover it all). The whole draw's result is returned as it is; a
/// pieced draw stops at its first failing piece.
pub(crate) fn draw_clipped_text(h: &mut impl TextDraw, r: UiRect, clipping: &Clipping) -> i32 {
    let mut pieces = Vec::new();
    match clipping {
        Clipping::Plain { candidate: None } => h.draw(r),
        Clipping::Plain { candidate: Some(c) } => {
            if !intersects(&r, c) {
                return h.draw(r);
            }
            remove_intersecting(&r, c, &mut pieces);
            draw_pieces(h, &pieces)
        }
        Clipping::Popup { is_control, rect, draw_rect } => {
            if *is_control || !intersects(&r, rect) {
                return h.draw(r);
            }
            remove_intersecting(&r, draw_rect, &mut pieces);
            draw_pieces(h, &pieces)
        }
        Clipping::Rectangles(clips) => {
            let mut clipped = false;
            for clip in clips {
                if intersects(&r, clip) {
                    if !clipped {
                        pieces.push(r);
                        clipped = true;
                    }
                    let mut remaining = Vec::new();
                    for p in &pieces {
                        remove_intersecting(p, clip, &mut remaining);
                    }
                    pieces = remaining;
                }
            }
            if clipped {
                draw_pieces(h, &pieces)
            } else {
                h.draw(r)
            }
        }
    }
}
