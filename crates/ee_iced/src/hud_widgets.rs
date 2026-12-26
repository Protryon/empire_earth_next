//! HUD-specific safe widgets for the in-game HUD (form 11, `scott_main_game_form`).
//!
//! - [`TiledSprite`]: draws an `image::Handle` tiled `across` x `down` times across its layout bounds
//!   (matching `UIStretchedTiledBackground`: `tile_w = bounds.width / across`, `tile_h = bounds.height / down`),
//!   snapped to whole pixels and clipped to `bounds` so sub-tile edges never bleed.
//! - [`SpriteButton`]: draws a sprite-cut button (normal / pressed `image::Handle`, optional overlay icon,
//!   optional aligned text label, optional backdrop/border, disabled dimming) and reports itself to the
//!   fixture's [`ProbeTag`].
//! - [`HudMinimap`]: draws the minimap image inside a black frame with 4 crisp 1px camera viewport trapezoid
//!   lines clipped to `bounds`, and forwards left/right clicks with normalized `[0..1]` coordinates.
//! - [`HudStatusBar`]: draws a toolkit-style status bar (translucent track, optional border, proportional fill,
//!   optional centered readout).

mod bars;
mod canvas;
mod minimap;
mod sprites;
mod unit_icons;

#[cfg(not(target_os = "emscripten"))]
use std::any::Any;

use iced_core::layout::{self, Layout};
use iced_core::widget::tree::{self, Tree};
use iced_core::widget::{Operation, Widget};
use iced_core::{
    alignment, image, keyboard, mouse, overlay, renderer, text, Background, Border, Color, Element, Event, Length,
    Pixels, Point, Rectangle, Shell, Size, Vector,
};

use crate::probe::ProbeTag;

pub use bars::{HudStatusBar, PortraitProgressOverlay};
pub use canvas::{subtract_rects, ClippedLabel, FixedCanvas, LayeredQuad};
pub use minimap::{HudMinimap, MinimapButton, MinimapEvent, MinimapFlare};
pub use sprites::{ButtonClick, SpriteButton, TiledSprite};
pub use unit_icons::{HudUnitIconBar, UnitIconClick, UnitIconSlot};

#[cfg(test)]
#[path = "hud_widgets_tests.rs"]
mod tests;
