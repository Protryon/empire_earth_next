//! What the effects share around `effect_state.rs`: the terrain the particles bounce off, the weather storms' tiles
//! and moves, the damage controller's lists, Load and Save.

use crate::gfx::effect_state::{OpResult, SaveVersion};
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::Ge3DPoint;

use crate::gfx::effect_state::{
    self, DamagedHost, EeGfxDamagedTick, EeGfxEffectDamaged, EeGfxEffectLists, EffectOf, ParticleGround,
};
use crate::gfx::effect_storm::{self, EeGfxEffectStorm, EeGfxStormLists};

/// The terrain a bouncing particle asks (`gWorld.mMap->mTerrainMesh`).
pub enum EeGfxParticleGround<'a> {
    Terrain(&'a ee_sim::terrain::TerrainField),
    Flat,
    Empty,
}

impl EeGfxParticleGround<'_> {
    pub(crate) fn valid(&self, x: u32, y: u32) -> bool {
        match self {
            Self::Terrain(t) => t.is_valid_tile(x, y),
            Self::Flat => true,
            Self::Empty => false,
        }
    }
    pub(crate) fn z(&self, x: f32, y: f32) -> f32 {
        match self {
            Self::Terrain(t) => t.mesh_z(x, y),
            _ => 0.0,
        }
    }
}

pub(crate) struct Ground<'a>(pub(crate) &'a EeGfxParticleGround<'a>);

pub(crate) fn flat_ground() -> EeGfxParticleGround<'static> {
    EeGfxParticleGround::Flat
}

impl ParticleGround for Ground<'_> {
    fn is_valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.0.valid(x, y)
    }
    fn is_space_tile(&mut self, x: u32, y: u32) -> bool {
        matches!(self.0, EeGfxParticleGround::Terrain(t) if t.is_space_tile(x, y))
    }
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        self.0.z(x, y)
    }
    fn mesh_normal(&mut self, x: f32, y: f32) -> Ge3DPoint {
        match self.0 {
            EeGfxParticleGround::Terrain(t) => {
                let n = t.mesh_normal(x, y);
                Ge3DPoint { x: n.x, y: n.y, z: n.z }
            }
            EeGfxParticleGround::Flat => Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 },
            EeGfxParticleGround::Empty => Ge3DPoint::default(),
        }
    }
}

impl EeGfxEffectDamaged {
    /// The finished flag and the children's handles (made on first use).
    fn parts(&mut self) -> (&mut bool, &mut EeGfxEffectLists) {
        (&mut self.finished, self.lists.get_or_insert_with(Box::default))
    }

    /// `EEEDamagedEffect::Step`: 7 when it ends.
    pub fn step(&mut self, tick: &EeGfxDamagedTick, host: &mut impl DamagedHost) -> OpResult {
        let (finished, lists) = self.parts();
        effect_state::damaged_step(finished, lists, tick, host)
    }

    /// `EEEDamagedEffect::Load`'s own reads.
    pub fn load(&mut self, file: &mut impl FileIo, version: SaveVersion) -> Result<()> {
        let (finished, lists) = self.parts();
        effect_state::load_damaged(finished, lists, file, version)
    }

    /// `EEEDamagedEffect::Save`'s own writes (`has_linked2`: the graphic effect's linked effect 2 is set).
    pub fn save(&mut self, file: &mut impl FileIo, has_linked2: bool) -> Result<()> {
        let (finished, lists) = self.parts();
        effect_state::save_damaged(*finished, lists, file, has_linked2)
    }
}

// ---- the weather storms (effect_storm.rs)

/// Runs `f` on the storm and its lists taken out of it (empty when it has none yet), then puts them back (made on
/// first use).
pub(crate) fn with_storm<T>(
    r: &mut EffectOf<'_, EeGfxEffectStorm>,
    f: impl FnOnce(&mut EffectOf<'_, EeGfxEffectStorm>, &mut EeGfxStormLists) -> T,
) -> T {
    let mut lists = r.own.lists.as_deref_mut().map(std::mem::take).unwrap_or_default();
    let res = f(r, &mut lists);
    **r.own.lists.get_or_insert_with(Box::default) = lists;
    res
}

impl EeGfxEffectStorm {
    /// `EEE3DStorm`'s constructor: the storm over `tiles`.
    pub fn set_tiles(&mut self, tiles: &[[i32; 2]]) {
        effect_storm::storm_new(self.lists.get_or_insert_with(Box::default), tiles)
    }

    /// The legacy effect archive carries the weather manager's ordered tiles.
    /// Borrow them only while reconnecting the saved storm.
    pub fn tiles(&self) -> &[[i32; 2]] {
        self.lists.as_deref().map_or(&[], |l| l.tiles.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_kinds::EffectKind;
    use crate::gfx::effect_state::EffectBase;

    #[test]
    fn storms_own_their_tiles() {
        let mut storm = EeGfxEffectStorm::default();
        assert!(storm.tiles().is_empty());
        let tiles = [[1, 2], [3, 4]];
        storm.set_tiles(&tiles);
        assert_eq!(storm.tiles(), tiles);
        storm.set_tiles(&[[2, 2], [4, 4]]);
        assert_eq!(storm.tiles(), [[2, 2], [4, 4]]);
        assert!(storm.lists.expect("made with the tiles").drops.is_empty());
    }

    #[test]
    fn records_are_made_changed_and_reset() {
        let mut r = EffectBase::new(EffectKind(0x2b));
        r.tile_x = 4;
        r.handle = 9;
        assert_eq!(EffectBase::region_of(40.5, 3.0, 8), (5, 0));
        assert_eq!(EffectBase::region_of(47.9, 7.9, 8), (5, 0));
        r.transformation.m[0][0] = 3.0;
        r.init();
        assert_eq!((r.handle, r.tile_x, r.transformation.m[0][0]), (0, -1, 3.0));
    }
}
