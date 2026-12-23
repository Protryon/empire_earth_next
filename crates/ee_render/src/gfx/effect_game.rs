//! What the effects ask of the game besides its World: the sounds, the player's settings, the view, and the terrain's
//! picture and colours. The game gives one [`EffectGame`] when it makes its graphics. What an effect reads of the
//! simulation it reads from the World itself (`effect_world.rs`, `goal_reads.rs`).

use std::sync::Arc;

use ee_base::math::types::Ge3DPoint;
use ee_sim::world::unit_class_fields::GraphicObjectHandle;

use crate::gfx::effect_obj::SoundNode;
use crate::gfx::effects::EeGfxColor;
use crate::gfx::manager_obj::EeGfxEffectManager;

/// The player's settings on what effects show.
#[derive(Clone, Copy, Debug)]
pub struct EffectVisibility {
    pub blood: bool,
    pub battlefield: bool,
}

/// A sound object whose media is not loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoMedia;

/// The game around the effects. A sound that plays is a node; whoever keeps one holds a reference to it.
pub trait EffectGame: Send + Sync {
    /// The sound that belongs to `frame` of the graphic `object`'s animation 0, played at `at`: the node that plays now
    /// (`held` when that one goes on), with a reference for the caller. `start`: the frame has just begun.
    fn play_animation(
        &self,
        at: &Ge3DPoint,
        object: GraphicObjectHandle,
        held: Option<SoundNode>,
        frame: u32,
        start: bool,
        world: &ee_sim::World,
    ) -> Option<SoundNode>;
    /// The sound object `id` played, with a reference for the caller (`Ok(None)`: it could not play).
    ///
    /// # Errors
    /// When its media is not loaded.
    fn play_sound(&self, id: u32) -> Result<Option<SoundNode>, NoMedia>;
    fn set_sound_level(&self, sound: SoundNode, volume: f32, pan: f32, pitch: f32);
    /// One more reference to the node.
    fn reference_sound(&self, sound: SoundNode);
    /// One reference less.
    fn dereference_sound(&self, sound: SoundNode);
    /// The node stopped, then one reference less.
    fn stop_sound(&self, sound: SoundNode);

    fn visibility(&self) -> EffectVisibility;
    /// Whether the player's view shows any of a sphere.
    fn in_view(&self, center: &Ge3DPoint, radius: f32) -> bool;
    /// The player's screen size (`gScreenIndex`): which of a graphic object's textures an icon wears.
    fn screen(&self) -> usize;

    /// The volcano's picture as `side` x `side` pixels (0xAARRGGBB).
    ///
    /// # Errors
    /// The original's status when there is no such picture.
    fn volcano_picture(&self, side: usize) -> Result<Vec<u32>, i32>;
    /// The colour of the terrain with the texture set `texture_set`.
    fn terrain_color(&self, texture_set: u32) -> EeGfxColor;
    /// The terrain palette's colour `index` (white past the palette).
    fn terrain_light(&self, index: u32) -> EeGfxColor;

    /// The effect manager of the game that is played (none between games).
    fn manager(&self, world: &ee_sim::World) -> Option<Arc<EeGfxEffectManager>>;
}
