//! The desktop already has the simulation files. Check them against the
//! same ordered pack manifest that the browser uses. No network path is
//! ever used to install data, load scripts or choose another server.
use super::super::lobby_screens::duel::Profile;
use ee_lobby_api::{Launch, LaunchRoute};
use ee_play::assets::Assets;
use ee_web_api::catalog::{Catalog, Opening};
use reqwest::{Client, Url};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

fn asset_name(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn local_file(name: &str) -> Result<PathBuf, String> {
    let name = name.strip_prefix("/Data/").ok_or("Invalid content root")?;
    if name.len() > 240
        || name.split('/').any(|s| {
            s.is_empty()
                || s.starts_with('.')
                || s.ends_with(['.', ' '])
                || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
        })
    {
        return Err("Invalid content path".into());
    }
    let group = name.split_once('/').map(|(group, _)| group);
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    if !matches!(
        (group, extension),
        (Some("Models"), Some("gltf" | "bin"))
            | (Some("db" | "lang"), Some("csv" | "yaml"))
            | (Some("Unit AI Scripts"), Some("tai"))
            | (Some("ai"), Some("lua" | "json"))
    ) {
        return Err("Unexpected content type".into());
    }
    Ok(PathBuf::from(name))
}

fn check_files(root: &Path, catalog: &Catalog) -> Result<(), String> {
    if catalog.duels.is_empty() || catalog.parts.is_empty() || catalog.parts.len() > 64 {
        return Err("No compatible multiplayer starts".into());
    }
    for part in &catalog.parts {
        if !asset_name(&part.unpacked) || part.files.is_empty() {
            return Err("Missing content fingerprint".into());
        }
        let mut hash = Sha256::new();
        let mut size = 0_u64;
        for (name, length) in &part.files {
            size += u64::from(*length);
            if size > 32 << 20 {
                return Err("Oversized content pack".into());
            }
            let path = root.join(local_file(name)?);
            let file = std::fs::File::open(&path).map_err(|_| format!("Missing {name}"))?;
            use std::io::Read;
            let count = std::io::copy(&mut file.take(u64::from(*length) + 1), &mut hash)
                .map_err(|_| format!("Could not check {name}"))?;
            if count != u64::from(*length) {
                return Err(format!("Different game data in {name}"));
            }
        }
        if format!("{:x}", hash.finalize()) != part.unpacked {
            return Err(format!("Different game data in {}", part.name));
        }
    }
    Ok(())
}

/// Only the bundled play service and explicitly configured loopback
/// servers provide crossplay assets. All other lobbies remain unchanged.
pub(super) fn supports(server: &Url) -> bool {
    server.as_str() == ee_lobby_api::config::DEFAULT_SERVER
        || server
            .host_str()
            .and_then(|s| s.trim_matches(['[', ']']).parse::<std::net::IpAddr>().ok())
            .is_some_and(|ip| ip.is_loopback())
}

fn client() -> Result<Client, String> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())
}

async fn get(client: &Client, server: &Url, path: &str, limit: usize) -> Result<Vec<u8>, String> {
    let url = server.join(path).map_err(|e| e.to_string())?;
    let mut response = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Could not load {path} ({})", response.status()));
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if data.len() + chunk.len() > limit {
            return Err(format!("Too much data for {path}"));
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

pub(super) async fn profile(server: Url) -> Result<Arc<Profile>, String> {
    let bytes = get(&client()?, &server, "match.json", 2 << 20).await?;
    let catalog = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        check_files(Path::new("Data"), &catalog)?;
        Ok(Profile::new(catalog))
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(super) fn check_launch(server: &Url, launch: &Launch) -> Result<(), String> {
    let LaunchRoute::Relay { relay, .. } = &launch.route else { return Err("Expected an online match".into()) };
    let mut target = server.join(&format!("v1/games/{}/relay", launch.game_id)).map_err(|e| e.to_string())?;
    target.set_scheme(if server.scheme() == "https" { "wss" } else { "ws" }).map_err(|_| "Invalid game origin")?;
    if !supports(server) || relay != &target {
        return Err("Unexpected game relay".into());
    }
    Ok(())
}

pub(super) async fn load(server: &Url, opening: &Opening) -> Result<(Assets, Vec<u8>), String> {
    let client = client()?;
    let digest = opening.name.strip_suffix(".ees").filter(|s| asset_name(s)).ok_or("Invalid opening")?;
    let length = opening.bytes as usize;
    if length == 0 || length > (25 << 20) {
        return Err("Invalid opening length".into());
    }
    let path = format!("assets/{}", opening.name);
    let (bytes, media) =
        tokio::try_join!(get(&client, server, &path, length), get(&client, server, "media.json", 8 << 20))?;
    if bytes.len() != length || format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err("Game opening checksum mismatch".into());
    }
    let assets = serde_json::from_slice(&media).map_err(|e| e.to_string())?;
    Ok((assets, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_data_stays_below_the_game_root() {
        for p in ["/Data/db/a.csv", "/Data/Models/example.bin", "/Data/Unit AI Scripts/One.tai", "/Data/ai/foo/one.lua"]
        {
            assert!(local_file(p).is_ok(), "{p}");
        }
        for p in [
            "/Data/ai/../local.lua",
            "/Data/db/.. /secret.csv",
            "/Data/ai/a:stream.lua",
            "D:/Data/ai/a.lua",
            "/Data/ai/a\\b.lua",
            "/Data/Models/../a.gltf",
            "/Data/db/private.exe",
            "/Data/Profiles/one.yaml",
        ] {
            assert!(local_file(p).is_err(), "{p}");
        }
        assert!(supports(&Url::parse(ee_lobby_api::config::DEFAULT_SERVER).unwrap()));
        assert!(supports(&Url::parse("http://127.0.0.1:8794/").unwrap()));
        assert!(!supports(&Url::parse("https://example.org/").unwrap()));
    }
}
