//! The game around the effects ([`EffectGame`]): its sound manager, the player's settings and view, the terrain's
//! picture and colours, and the effect manager of the game that is played.

use ee_audio::sound::managerobj::{self as sound_manager, Node};
use ee_base::math::types::Ge3DPoint;
use ee_render::gfx::effect_game::{EffectGame, EffectVisibility, NoMedia};
use ee_render::gfx::effect_obj::SoundNode;
use ee_render::gfx::effects::EeGfxColor;
use ee_sim::ids::GraphicObjectHandle;

use super::{db_media, global_objects, rast};

pub(super) struct GameAroundEffects;

/// The sound engine's node an effect holds.
fn node(sound: SoundNode) -> Node {
    Node::new(sound.0)
}

/// The node as an effect's record holds it.
fn held_by_effect(node: Node) -> SoundNode {
    SoundNode(node.number())
}

impl EffectGame for GameAroundEffects {
    fn play_animation(
        &self,
        at: &Ge3DPoint,
        object: Option<GraphicObjectHandle>,
        held: Option<SoundNode>,
        frame: u32,
        start: bool,
        world: &ee_sim::World,
    ) -> Option<SoundNode> {
        super::utilities::play_animation_sound(at, object, 0, held.map(node), frame, start, world).map(held_by_effect)
    }

    fn play_sound(&self, id: u32) -> Result<Option<SoundNode>, NoMedia> {
        let row = crate::preload_media::sound_get(id).and_then(crate::preload_media::sound_obj).ok_or(NoMedia)?;
        let fields = row.fields();
        let node = sound_manager::current()
            .zip(row.sample())
            .and_then(|(manager, sample)| manager.play_node(sample, fields.volume, 0.0, 1.0, fields.looping));
        Ok(node.map(held_by_effect))
    }

    fn set_sound_level(&self, sound: SoundNode, volume: f32, pan: f32, pitch: f32) {
        if let Some(manager) = sound_manager::current() {
            let _ = manager.node_set_parameters(node(sound), volume, pan, pitch);
        }
    }

    fn reference_sound(&self, sound: SoundNode) {
        node(sound).reference();
    }

    fn dereference_sound(&self, sound: SoundNode) {
        node(sound).dereference();
    }

    fn stop_sound(&self, sound: SoundNode) {
        if let Some(manager) = sound_manager::current() {
            manager.stop_node(node(sound), false);
        }
        node(sound).dereference();
    }

    fn visibility(&self) -> EffectVisibility {
        global_objects::with_settings(|settings| EffectVisibility {
            blood: settings.show_blood,
            battlefield: settings.display_battlefield_ambients,
        })
    }

    fn screen(&self) -> usize {
        rast::screen_index() as usize
    }

    fn volcano_picture(&self, side: usize) -> Result<Vec<u32>, i32> {
        let picture = db_media::data_picture("textures\\Volcano.png", side);
        super::gameops_direct::verify(picture != Err(ee_base::fs::Error::NotFound.code()), 238);
        picture
    }

    fn terrain_color(&self, texture_set: u32) -> EeGfxColor {
        let color = db_media::terrain_color(texture_set as i32);
        EeGfxColor { red: color.red, green: color.green, blue: color.blue }
    }

    fn terrain_light(&self, index: u32) -> EeGfxColor {
        let [red, green, blue] =
            if db_media::terrain_color_exists(index) { db_media::terrain_color_at(index) } else { [1.0; 3] };
        EeGfxColor { red, green, blue }
    }
}

#[cfg(test)]
mod tests {
    use ee_base::math::types::Ge3DPoint;
    use ee_render::gfx::effect_kinds::EffectKind;
    use ee_sim::world::game_hooks::GameWorld;

    /// An emitter's sound once read the head while an earlier read still held it, and the game stopped.
    #[test]
    fn an_emitters_sound_steps_through_the_games_answers() {
        step_through_the_games_answers(EffectKind(0x3a));
    }

    #[test]
    fn an_impact_steps_through_the_games_answers() {
        step_through_the_games_answers(EffectKind(6));
    }

    #[test]
    fn rains_sounds_step_through_the_games_answers() {
        step_through_the_games_answers(EffectKind(0x2a));
    }

    fn step_through_the_games_answers(kind: EffectKind) {
        use crate::gamecpp::fx_world;
        with_an_effect(kind, |cell, made, world| {
            let manager = fx_world::current(cell, world).unwrap();
            for _ in 0..2 {
                let tick = ee_render::gfx::effect_world::shown(world.effect_tick(), world);
                crate::sim_world::WorldScope::outputs(world).apply(|scope| manager.update(scope.token(), tick, world));
            }
            assert!(manager.find(made).is_some());
        });
    }

    /// A game loaded over one that is played: both managers are there until the new one is installed. An effect of the
    /// old one that a storm still holds goes when the storm lets go of it.
    #[test]
    fn a_loaded_games_manager_takes_the_place_of_the_played_ones() {
        use crate::gamecpp::fx_world;
        with_an_effect(EffectKind(6), |cell, made, world| {
            let session = cell.shared();
            let played = world.world_record.effect_manager.unwrap();
            let staged = fx_world::new_manager(cell, &session);
            let current = fx_world::current(cell, world).unwrap();
            let held = current.visual(made).expect("the old game's effect");
            held.get().reference();
            assert!(fx_world::manager(cell, staged).unwrap().find(made).is_none());
            drop(current);
            fx_world::install_manager(cell, Some(staged), world);
            assert!(fx_world::manager(cell, played).is_none());
            assert_eq!(world.world_record.effect_manager, Some(staged));
            assert!(fx_world::current(cell, world).is_some());
            assert!(held.get().is_live(), "the storm's reference");
            held.get().release(world);
            assert!(!held.get().is_live());
            fx_world::install_manager(cell, None, world);
            assert!(fx_world::manager(cell, staged).is_none());
        });
    }

    /// `test` of a game with the game's own answers and one effect, of a kind that needs no unit.
    fn with_an_effect(
        kind: EffectKind,
        test: impl FnOnce(&'static crate::sim_world::WorldCell, u32, &mut ee_sim::World),
    ) {
        use crate::gamecpp::fx_world::{self, EffectSite};
        use ee_data::tables::EeDataGraphicEffectFields;
        use ee_render::gfx::gobj_media::{GraphicMedia, GraphicMediaLoader, LoadedGraphic};
        use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicRow, GraphicTable};
        use ee_sim::world::{game_hooks::GameSession, view::PublishedWorld};

        struct NoFiles;
        impl GraphicMediaLoader for NoFiles {
            fn want(&self, _: std::sync::Arc<GraphicRow>) {}
            fn load(&self, _: &GraphicRow) -> LoadedGraphic {
                LoadedGraphic::default()
            }
            fn unload(&self, _: &GraphicRow, _: LoadedGraphic) {}
        }
        let cell: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let session = cell.shared();
        let owner: &dyn GameWorld = cell;
        owner.update(|world| {
            let mut table = GraphicTable::default();
            let mut row = GraphicDefinition::default();
            row.fields.media_index = 1;
            let media = GraphicMedia::new(std::sync::Arc::new(NoFiles));
            let object = table.push_with_media(row, Default::default(), Some(Box::new(media)));
            world.install_graphics(table);
            let mut map = Box::new(ee_sim::world::Map::new(1.0));
            map.rts.size = 4;
            map.terrain.create_flat_mesh(2, 2); // the ground that the rain falls on
            let map = world.install_map(map);
            let player = world.register_unplaced_player(Box::new(ee_sim::world::Player::new()));
            world.install_player_from_handle(ee_sim::ids::PlayerId::new(1).unwrap(), player);
            let mut rts = ee_sim::records::EeRtsWorldFields { map: Some(map), num_players: 2, ..Default::default() };
            rts.players[1] = Some(player);
            let fields = ee_sim::records::EeWorldFields { current_player: 1, ..Default::default() };
            GameSession::publish(
                world,
                PublishedWorld::standalone(rts, fields, Default::default(), Default::default()),
            );
            let manager = fx_world::new_manager(cell, &session);
            world.world_record.effect_manager = Some(manager);
            let fields = EeDataGraphicEffectFields { kind: kind.0, duration: 5000, ..Default::default() };
            let graphic = Some(session.graphic_effects.fixture(fields, object));
            let at = Ge3DPoint::new(1.5, 1.5, 0.0);
            let site = if kind == EffectKind(0x2a) { EffectSite::Weather(&[[1, 1]]) } else { EffectSite::Placed(at) };
            let made = fx_world::create(cell, graphic, site, world).expect("an effect");
            test(cell, made, world);
        });
    }
}
