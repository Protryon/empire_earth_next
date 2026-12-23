//! The game's textures loaded for the renderer: their files on the data path or in the texture pack.

/// The renderer's texture `name` (a game texture name, as `textures\fx_cloudtexture`) loaded as `load` asks, sampled
/// with the stage it asks for: the raster table's `load_texture` (R4.5b step 5 part 2: the texture manager's
/// `LoadTexture` and stage settings made by the renderer, no GE texture). See [`load_animated`].
pub fn load_texture(
    library: &ee_render::renderer::textures::TextureLibrary,
    name: &str,
    load: &ee_render::gfx::raster::EeGfxTextureLoad,
) -> ee_render::gfx::raster::EeGfxTexture {
    let texture = load_animated(library, name, load).map(ee_render::renderer::textures::MaterialTexture::current);
    ee_render::gfx::raster::EeGfxTexture::new(texture)
}

/// The renderer's animated texture `name` loaded as `load` asks, sampled with the stage it asks for. Its files and
/// loads are `texture_files::texture_files`' choice on the data path with the game's texture pack; a name loaded
/// before and not released by all its users is the same texture (its first load decides its files), its stage set
/// again. Each load is a use [`release_loaded`] gives back. None when its file is not found.
pub fn load_animated(
    library: &ee_render::renderer::textures::TextureLibrary,
    name: &str,
    load: &ee_render::gfx::raster::EeGfxTextureLoad,
) -> Option<ee_render::renderer::textures::AnimatedTextureId> {
    #[cfg(not(test))]
    return live::load_animated(library, name, load);
    #[cfg(test)]
    {
        let _ = (library, name, load);
        None
    }
}

/// One use of a texture [`load_animated`] loaded given back: after its last, its name is loaded again by the next
/// load.
pub fn release_loaded(
    library: &ee_render::renderer::textures::TextureLibrary,
    texture: ee_render::renderer::textures::AnimatedTextureId,
) {
    #[cfg(not(test))]
    library.animated().release_loaded(texture);
    #[cfg(test)]
    let _ = (library, texture);
}

#[cfg(not(test))]
mod live {
    use ee_render::gfx::raster::EeGfxTextureLoad;
    use ee_render::renderer::textures::AnimatedTextureId;

    use crate::gamecpp::ro_views;

    /// [`super::load_animated`]. The headless simulation draws no model: only the renderer reads their textures.
    pub(super) fn load_animated(
        library: &ee_render::renderer::textures::TextureLibrary,
        name: &str,
        load: &EeGfxTextureLoad,
    ) -> Option<AnimatedTextureId> {
        if ee_base::plat_core::sim::SIM_MODE.get() {
            return None;
        }
        library.load_animated(
            name,
            load.stage,
            &load.request,
            crate::gamecpp::preferences::settings_texture_pack,
            |file| {
                let path = crate::gamecpp::startup::data_path();
                ee_render::openformats::find::find_texture_in_path(path.as_deref(), file.as_bytes()).ok()
            },
        )
    }

    pub(crate) fn model_texture_png(name: &str) -> Option<ee_base::png::PngTexture> {
        let path = crate::gamecpp::startup::data_path();
        let stem = name.rsplit(['\\', '/']).next().unwrap_or(name);
        let found = [name, stem]
            .into_iter()
            .find_map(|n| ee_render::openformats::find::find_texture_in_path(path.as_deref(), n.as_bytes()).ok())
            .or_else(|| ro_views::sky_texture_png(name));
        if found.is_none() {
            ee_render::renderer::system::log_line(&format!(
                "renderer: model texture {name} not found (drawn untextured)"
            ));
        }
        found
    }
}

/// A texture file's PNG on the data path (as named, else by its file name alone), as the renderer's loads decode it.
#[cfg(not(test))]
pub(crate) fn texture_png(name: &str) -> Option<ee_base::png::PngTexture> {
    live::model_texture_png(name)
}
