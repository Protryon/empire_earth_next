//! Deliver the downloaded menu and lobby tables to the regular game catalogs.
//! Settings read and write the next-launch preference through the storage host.
use super::{theme, BrowserUi};
use ee_base::util::strings::{self, LanguagePreference};
use serde::Deserialize;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
pub(super) struct Assets {
    metadata: BTreeMap<String, String>,
    strings: String,
    translation: Option<Translation>,
}

#[derive(Deserialize)]
struct Translation {
    tag: String,
    strings: String,
    lobby: Option<String>,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

impl Assets {
    pub(super) fn install(self) -> Result<(), String> {
        const KEY: &str = "ee.language";
        let preference = LanguagePreference {
            read: || storage().and_then(|s| s.get_item(KEY).ok().flatten()).unwrap_or_else(|| "en".to_owned()),
            write: |tag| storage().is_some_and(|s| s.set_item(KEY, tag).is_ok()),
        };
        strings::initialize_language_from_assets(
            self.metadata,
            self.strings.as_bytes(),
            self.translation.as_ref().map(|t| (t.tag.as_str(), t.strings.as_bytes())),
            preference,
        )
        .map_err(|e| e.to_string())?;
        if let Some(table) = self.translation.filter(|t| t.tag == strings::active_tag()).and_then(|t| t.lobby) {
            ee_game::lobby::strings::install_translation(table.as_bytes())?;
        }
        Ok(())
    }
}

pub(super) fn text(id: u32) -> String {
    u16::try_from(id).ok().and_then(strings::resource_string).unwrap_or_default().to_owned()
}

#[wasm_bindgen]
impl BrowserUi {
    pub fn language_fonts(tag: &str) -> Vec<String> {
        theme::CjkLocale::from_lang_tag(tag).map(theme::locale_font_files).unwrap_or_default()
    }

    pub fn load_font(&mut self, file: &str, bytes: Vec<u8>) -> Result<(), JsValue> {
        if !Self::language_fonts(strings::active_tag()).iter().any(|name| name == file) {
            return Err("Unexpected font file".into());
        }
        ee_iced::load_host_fallback_font(file, bytes).ok_or_else(|| format!("Unable to load {file}"))?;
        Ok(())
    }
}
