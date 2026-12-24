//! The Sound Engine's sound manager (`docs/RUST_PLAN.md` R3.6) behind the C++ `SESoundManager` facade: which channel
//! an instance gets, the category and instance limits and priorities, the paused queue of looping sounds, the
//! scavenger thread's decisions, one-shot sounds and the random start offsets; and `SEConductor`'s score table and
//! decisions (`conductor`), over the music engine (`crate::dmusic`); and the game's music manager's decisions
//! (`music`: `EEMusicManager`'s song changes, fades, intensity rules and timers); and the mixers' registry and the
//! Sound Engine's start and shutdown decisions (`mixers`).
//!
//! The objects: the instance nodes and their pool, and the scores (`objects`), the mixers with their plug-ins
//! (`mixerobj`), the conductor on the music engine (`conductorobj`) and the sound manager with its scavenger thread
//! (`managerobj`). The process has one [`engine`]: the directory that turns the game's handles into these objects,
//! which own everything else. What they reach outside the crate (threads, files, the clock) is in `sys`. The
//! decisions see the objects through [`manager::Host`] and [`conductor::Host`].
//!
//! `golden_sound.txt` holds the C++ implementation's behaviour (scenario scripts over a fake mixer, and MSVC
//! `std::sort` permutations), dumped by a throwaway driver before the C++ was replaced.

pub mod categories;
pub mod conductor;
pub mod conductorobj;
pub mod engine;
pub mod manager;
pub mod managerobj;
pub mod menu_music;
pub mod mixerobj;
pub mod mixers;
pub mod msvc_sort;
pub mod music;
pub mod objects;
/// cbindgen:ignore
pub mod sys;

#[cfg(test)]
mod codes;
#[cfg(test)]
mod fake;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden_conductor;
#[cfg(test)]
mod golden_mixers;
#[cfg(test)]
mod golden_music;
#[cfg(test)]
mod golden_objects;
