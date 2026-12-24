//! The effects' sounds: which node an effect keeps while it plays (`effect_game.rs` plays them).

use ee_base::math::types::Ge3DPoint;
use ee_sim::ids::UnitHandle;
use ee_sim::units::uu_ffi::compute_sound_in;
use ee_sim::world::unit_class_fields::GraphicObjectHandle;
use ee_sim::world::UnitView;

use crate::gfx::effect_game::EffectGame;
use crate::gfx::effect_obj::{EeGfxEffectAsk, SoundNode};
use crate::gfx::effect_reads::{physical, EffectScope};
use crate::gfx::effect_state::EffectOf;
use crate::gfx::effect_storm::EeGfxEffectStorm;
use crate::gfx::effect_weather::{EE_GFX_RAIN_FADE_SHARE, EE_GFX_RAIN_FADE_TIME};

/// The effect's sound slot replaced by a node (referenced), then the slot's reference dropped (`EESetEffectSound`,
/// `Ask::KeepSound`: the original's order).
fn set_sound(game: &dyn EffectGame, slot: &mut Option<SoundNode>, sound: Option<SoundNode>) {
    if sound != *slot {
        if let Some(old) = std::mem::replace(slot, sound) {
            game.dereference_sound(old);
        }
        if let Some(new) = sound {
            game.reference_sound(new);
        }
    }
    if let Some(node) = *slot {
        game.dereference_sound(node);
    }
}

/// The effect's own sound slot (`mSound`) replaced.
fn keep_sound(ask: &EeGfxEffectAsk, sound: Option<SoundNode>) {
    let mut slot = ask.head().sound;
    set_sound(ask.effect.game(), &mut slot, sound);
    ask.edit_head(|head| head.sound = slot);
}

/// `object`'s sound for the frame at `at`, kept as the effect's.
fn play(
    ask: &EeGfxEffectAsk,
    at: &Ge3DPoint,
    object: GraphicObjectHandle,
    frame: u32,
    start: bool,
    world: &ee_sim::World,
) {
    let node = ask.effect.game().play_animation(at, object, ask.head().sound, frame, start, world);
    keep_sound(ask, node);
}

/// The frame's sound at the unit (EEE3DDisease::Step and SetSound, 0xec6bd). `changed`: a new frame.
pub(super) fn animation(ask: &EeGfxEffectAsk, frame: u32, changed: bool, world: &ee_sim::World) {
    let at = UnitView::from_world_handle(world, UnitHandle::opt_u64(ask.head().unit.handle()))
        .and_then(|unit| unit.complex_unit_in(world))
        .map(|unit| physical(&unit).location)
        .expect("live disease effect unit");
    play(ask, &Ge3DPoint { x: at.x(), y: at.y(), z: at.z() }, ask.head().graphic_object, frame, changed, world);
}

/// The emitter's animation sound at its place (its graphic effect's object, if any). `first`: its first step.
pub(super) fn emitter(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    location: &Ge3DPoint,
    first: bool,
    world: &ee_sim::World,
) {
    if let Some(object) = token.graphic(ask.head().graphic_effect).object() {
        play(ask, location, object.handle(), 0, first, world);
    }
}

/// The kept object's (`part0`: the first part's) animation sound for the frame at the location (EEE2DImpact::Step and
/// SetSound, 0xe166b / 0xe17ed).
pub(super) fn part(ask: &EeGfxEffectAsk, at: Ge3DPoint, frame: u32, changed: bool, part0: bool, world: &ee_sim::World) {
    let object = if part0 { ask.part_object(0) } else { ask.head().graphic_object };
    play(ask, &at, object, frame, changed, world);
}

/// The rain's sounds (EEE3DRain::StartSounds, 0xf8195): the loop at the start or after a load, the thunder `rumble`
/// (1 or 2: the record's `storm.sounds[rumble]`), then both levels from the camera's distance. A sound without its media
/// leaves the old one alone; one that does not play clears it.
pub(super) fn rain(
    ask: &EeGfxEffectAsk,
    r: &EffectOf<'_, EeGfxEffectStorm>,
    start: bool,
    rumble: i32,
    world: &ee_sim::World,
) {
    let game = ask.effect.game();
    let ids = r.own.sounds;
    if start {
        if let Ok(node) = game.play_sound(ids[0]) {
            keep_sound(ask, node);
        }
    }
    if rumble != 0 {
        if let Ok(node) = game.play_sound(ids[rumble as usize]) {
            let mut slot = ask.head().rumble;
            set_sound(game, &mut slot, node);
            ask.edit_head(|head| head.rumble = slot);
        }
    }
    rain_level(game, r, ask.head().sound, 0.5, world);
    rain_level(game, r, ask.head().rumble, 1.0, world);
}

/// A rain sound's volume, pan and pitch from the camera's distance to the storm (range 5 times its radius), scaled by
/// `volume` and by 0.4 in the first 6.5 s (`EESetRainSoundLevel`, EEE3DRain::SetSoundLevel 0xf80e8).
fn rain_level(
    game: &dyn EffectGame,
    r: &EffectOf<'_, EeGfxEffectStorm>,
    sound: Option<SoundNode>,
    volume: f32,
    world: &ee_sim::World,
) {
    let Some(sound) = sound else { return };
    let at = &r.base.transformation;
    let [mut v, pan, pitch] = compute_sound_in(1.0, [at.x(), at.y(), at.z()], world);
    v *= volume;
    if r.own.elapsed < EE_GFX_RAIN_FADE_TIME {
        v = EE_GFX_RAIN_FADE_SHARE * v;
    }
    game.set_sound_level(sound, v, pan, pitch);
}
