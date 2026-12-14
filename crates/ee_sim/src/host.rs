//! The game's functions the simulation calls: a table ee_game fills and registers at startup (`register`), in
//! place of the link-time imports of ee_game's symbols this crate had. A simulation call before the registration
//! panics: a missing function is a compile error in the table's literal (crates/ee_game/src/sim_host.rs), never an
//! unresolved symbol.
//!
//! All entries use the Rust ABI; entries taking safe Rust types are safe `fn`s, while entries accepting raw
//! pointers that they dereference retain their safety preconditions.

#![allow(clippy::type_complexity)]

use std::sync::OnceLock;

/// A graphic resource can be preloaded, unloaded, or released when its
/// owning template is destroyed. Unloading alone does not release ownership.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxMediaOp {
    Load,
    Unload,
    Release,
}

/// The game's functions (each field names the symbol it replaced).
pub struct GameHost {
    pub ee_units_uc_host: fn(crate::units::uc_class::UnitClassRequest) -> i64,
    pub ee_units_snd_play: fn(crate::units::audio::Command<'_>),
    pub ee_units_uu_host_sound_view: fn([f32; 3]) -> crate::units::uu_world::SoundProjection,
    pub ee_units_fx_media: fn(u64, FxMediaOp),
    pub ee_units_media_load: fn(crate::units::upgrade_media::MediaRef, bool) -> i32,
    pub ee_units_g_calamity_create: fn(crate::tech::calamity_record::ResolvedCast),
    pub complex_service: fn(crate::units::cu_body::ComplexService<'_>),
    pub apply_unit_action: fn(crate::units::uu_body::UnitAction),
    /// `EECalamityClass::CanCastAt` (gamecpp calamity_objects.rs)
    pub ee_gamecpp_calamity_class_can_cast: fn([u64; 3], &[f32; 3], [u32; 2], bool) -> i32,
}

static HOST: OnceLock<&'static GameHost> = OnceLock::new();

/// Registers the game's table (once, at startup; a second call with another table panics).
pub fn register(host: &'static GameHost) {
    let now = HOST.get_or_init(|| host);
    assert!(std::ptr::eq(*now, host), "ee_sim::host::register: a second game table");
}

/// The registered table.
#[inline]
pub fn game() -> &'static GameHost {
    HOST.get().expect("ee_sim: the game's table is not registered (ee_sim::host::register)")
}
