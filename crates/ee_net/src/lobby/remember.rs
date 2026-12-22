//! "Remember me": the refresh token kept in a file in the player's profile folder, with the server it belongs to.
//! Never the password. The token rotates on every refresh, so the service writes it again when it changes.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

/// The file's name in the profile folder.
pub const FILE_NAME: &str = "lobby_session.yaml";

/// The file's contents.
#[derive(Serialize, Deserialize)]
struct Remembered {
    server: String,
    refresh_token: String,
}

/// Where the remembered sign-in lives; `None`: nothing is remembered (tests, or no profile folder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RememberStore {
    path: Option<PathBuf>,
}

impl RememberStore {
    /// Remembers nothing.
    pub fn none() -> Self {
        Self { path: None }
    }

    /// [`FILE_NAME`] in `profile` (the player's folder, `<data root>/Users/<player>`).
    pub fn in_profile(profile: impl AsRef<Path>) -> Self {
        Self { path: Some(profile.as_ref().join(FILE_NAME)) }
    }

    /// A file of the caller's choosing.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: Some(path.into()) }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The refresh token remembered for `server`; `None` when there is none, or it is another server's.
    pub fn load(&self, server: &Url) -> Option<String> {
        let data = std::fs::read(self.path.as_ref()?).ok()?;
        let remembered: Remembered = ee_base::yaml::from_slice(&data).ok()?;
        (remembered.server == server.as_str() && !remembered.refresh_token.is_empty())
            .then_some(remembered.refresh_token)
    }

    /// Keeps `refresh_token` for `server` (the file is written whole, then moved into place; owner-only on Unix).
    pub fn save(&self, server: &Url, refresh_token: &str) -> std::io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        let remembered = Remembered { server: server.as_str().to_owned(), refresh_token: refresh_token.to_owned() };
        let text = ee_base::yaml::to_string(&remembered).map_err(std::io::Error::other)?;
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("yaml.new");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    }

    /// Forgets the remembered sign-in.
    pub fn forget(&self) {
        if let Some(path) = &self.path {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_loads_and_forgets_per_server() {
        let directory = std::env::temp_dir().join(format!("ee_lobby_remember_{}", std::process::id()));
        let store = RememberStore::in_profile(&directory);
        let server: Url = "https://lobby.example.org".parse().unwrap();
        let other: Url = "https://other.example.org".parse().unwrap();
        assert_eq!(store.load(&server), None);
        store.save(&server, "token-1").unwrap();
        assert_eq!(store.load(&server).as_deref(), Some("token-1"));
        assert_eq!(store.load(&other), None, "another server's token is not used");
        store.save(&server, "token-2").unwrap();
        assert_eq!(store.load(&server).as_deref(), Some("token-2"));
        store.forget();
        assert_eq!(store.load(&server), None);
        let _ = std::fs::remove_dir_all(&directory);

        assert_eq!(RememberStore::none().load(&server), None);
        RememberStore::none().save(&server, "x").unwrap();
    }
}
