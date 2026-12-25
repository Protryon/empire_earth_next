//! Where the game's textures are: on the data search path, or in the texture pack the settings ask for.

use ee_render::openformats::find::find_texture_file_in_path;
use ee_render::renderer::texture_blocks::TextureFile;
use ee_render::renderer::texture_files::TexturePack;
use ee_render::renderer::textures::TextureSource;

use super::{preferences, ro_views, startup};

pub(crate) struct GamePictures;

impl TextureSource for GamePictures {
    fn pack(&self) -> TexturePack {
        preferences::settings_texture_pack()
    }

    /// The headless simulation draws no model, and only the renderer reads their textures.
    fn read(&self, file: &str) -> Option<TextureFile> {
        if ee_base::plat_core::sim::SIM_MODE.get() {
            return None;
        }
        find_texture_file_in_path(startup::data_path().as_deref(), file.as_bytes()).ok()
    }

    fn picture(&self, name: &str) -> Option<TextureFile> {
        let path = startup::data_path();
        let stem = name.rsplit(['\\', '/']).next().unwrap_or(name);
        let found = [name, stem]
            .into_iter()
            .find_map(|n| find_texture_file_in_path(path.as_deref(), n.as_bytes()).ok())
            .or_else(|| ro_views::sky_texture_png(name).map(TextureFile::Png));
        if found.is_none() {
            ee_render::renderer::system::log_line(&format!(
                "renderer: model texture {name} not found (drawn untextured)"
            ));
        }
        found
    }
}
