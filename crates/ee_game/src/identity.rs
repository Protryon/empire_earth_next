//! The lobby compares this identity before joining. Use the same source
//! build on every platform. Keep content and mod settings separate so that
//! the lobby can explain a refusal without sending a player's config.
use ee_lobby_api::Identity;

pub const COMMIT: &str = env!("EE_GIT_COMMIT");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), "@", env!("EE_GIT_COMMIT"));

pub fn multiplayer(data: String, mod_checksum: u32) -> Identity {
    Identity { build: BUILD.into(), data, mods: (mod_checksum != 0).then(|| format!("{mod_checksum:08x}")) }
}

/// The short status in the original game list. The service rechecks the
/// same identity on join even if the list changed under the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mismatch {
    Build,
    Data,
    Mods,
}

pub fn mismatch(mine: &Identity, host: &Identity) -> Option<Mismatch> {
    if mine.build != host.build {
        Some(Mismatch::Build)
    } else if mine.data != host.data {
        Some(Mismatch::Data)
    } else if mine.mods != host.mods {
        Some(Mismatch::Mods)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_lobby_api::ProblemCode;

    #[test]
    fn identity_compares_source_version_data_and_active_mods_separately() {
        let mine = multiplayer("same".into(), 0);
        assert_eq!(mine.build, format!("{VERSION}@{COMMIT}"));
        assert!(mine.mods.is_none());
        assert_eq!(mismatch(&mine, &mine), None);
        let mut host = mine.clone();
        for build in [format!("0.0.0@{COMMIT}"), format!("{VERSION}@other")] {
            host.build = build;
            assert_eq!(mismatch(&mine, &host), Some(Mismatch::Build));
            assert_eq!(mine.refusal(&host), Some(ProblemCode::IdentityMismatch));
        }
        let changed = multiplayer("other".into(), 0);
        assert_eq!(mismatch(&mine, &changed), Some(Mismatch::Data));
        assert_eq!(mine.refusal(&changed), Some(ProblemCode::IdentityMismatch));
        let modded = multiplayer("same".into(), 0x1234);
        assert_eq!(modded.mods.as_deref(), Some("00001234"));
        assert_eq!(mismatch(&mine, &modded), Some(Mismatch::Mods));
        assert_eq!(mine.refusal(&modded), Some(ProblemCode::ModsMismatch));
    }
}
