//! Options belong to the whole match. The population base is sampled when
//! the match starts and can no longer be inferred from the surviving seats.
//! A standalone caller can also supply just the variant or just the limits.
use crate::{
    app::options_fields::EeAppOptionsFields,
    units::{player_econ::PopulationRules, save_prim::NativeFields},
    world::view::game_variant_id,
    World,
};

const OPTIONS: u8 = 1;
const POPULATION: u8 = 2;
const VARIANT_ONLY: u8 = 4;
// Keep older checkpoints byte-identical for games with unlocked difficulty.
const LOCK_DIFFICULTY: u8 = 8;

#[derive(Clone, Copy)]
pub(super) struct Rules {
    options: Option<EeAppOptionsFields>,
    population: Option<PopulationRules>,
    variant: u32,
}

impl Rules {
    pub(super) fn capture(world: &World) -> Result<Option<Self>, &'static str> {
        let rules = Self {
            options: world.standalone_options,
            population: world.population_rules,
            variant: game_variant_id(world) as u32,
        };
        if rules.options.is_none() && rules.population.is_none() && rules.variant == 0 {
            return Ok(None);
        }
        rules.validate()?;
        Ok(Some(rules))
    }

    fn validate(self) -> Result<(), &'static str> {
        // Native population setup passes the total to the signed limit API.
        // Catalog indices depend on the supplied game data. In particular
        // the start epoch can be the random-epoch sentinel past the end.
        if self.options.is_some_and(|o| o.mUnitLimit > i32::MAX as u32)
            || self.population.is_some_and(|p| p.player_limit < 0)
        {
            return Err("invalid match population limit");
        }
        Ok(())
    }

    pub(super) fn install(self, world: &mut World) {
        world.standalone_options = self.options;
        world.set_game_variant(self.variant);
        world.population_rules = self.population;
    }

    pub(super) fn encode(self) -> Vec<u8> {
        let mut flags = if self.population.is_some() { POPULATION } else { 0 };
        if let Some(options) = self.options {
            flags |= OPTIONS;
            if options.mLockDifficulty {
                flags |= LOCK_DIFFICULTY;
            }
        } else if self.variant != 0 {
            flags |= VARIANT_ONLY;
        }
        let mut out = vec![flags];
        if let Some(o) = self.options {
            for value in [
                o.mGameSpeed,
                o.mLoadType,
                o.mMapSize,
                o.mEpochStart as u32,
                o.mEpochEnd as u32,
                o.mVariant,
                o.mResources,
                o.mUnitLimit,
                o.mWondersForVictory,
                o.mDifficulty,
                o.mCampaignChecksum,
            ] {
                out.extend(value.to_le_bytes());
            }
            out.extend(
                [
                    o.mVictory,
                    o.mLockTeams,
                    o.mLockSpeed,
                    o.mRevealMap,
                    o.mCheatCodes,
                    o.mRecordGames,
                    o.mAllowCustomCivs,
                    o.mB407,
                    o.mIsMultiplayer,
                    o.mIsScenarioGame,
                ]
                .map(u8::from),
            );
        } else if self.variant != 0 {
            out.extend(self.variant.to_le_bytes());
        }
        if let Some(p) = self.population {
            out.extend(p.player_limit.to_le_bytes());
            out.push(p.deathmatch.into());
            out.extend(p.lobby_difficulty.to_le_bytes());
            out.extend(p.wonders_to_win.to_le_bytes());
        }
        out
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut input = NativeFields(bytes);
        let [flags] = input.take().ok_or("missing match rules")?;
        if flags == 0
            || flags & !(OPTIONS | POPULATION | VARIANT_ONLY | LOCK_DIFFICULTY) != 0
            || flags & LOCK_DIFFICULTY != 0 && flags & OPTIONS == 0
            || flags & OPTIONS != 0 && flags & VARIANT_ONLY != 0
        {
            return Err("invalid match rule flags");
        }
        let options = if flags & OPTIONS != 0 {
            Some(EeAppOptionsFields {
                mGameSpeed: input.number()?,
                mLoadType: input.number()?,
                mMapSize: input.number()?,
                mEpochStart: input.number()? as i32,
                mEpochEnd: input.number()? as i32,
                mVariant: input.number()?,
                mResources: input.number()?,
                mUnitLimit: input.number()?,
                mWondersForVictory: input.number()?,
                mDifficulty: input.number()?,
                mCampaignChecksum: input.number()?,
                mVictory: input.flag()?,
                mLockTeams: input.flag()?,
                mLockSpeed: input.flag()?,
                mLockDifficulty: flags & LOCK_DIFFICULTY != 0,
                mRevealMap: input.flag()?,
                mCheatCodes: input.flag()?,
                mRecordGames: input.flag()?,
                mAllowCustomCivs: input.flag()?,
                mB407: input.flag()?,
                mIsMultiplayer: input.flag()?,
                mIsScenarioGame: input.flag()?,
            })
        } else {
            None
        };
        let variant = if flags & VARIANT_ONLY != 0 {
            let id = input.number()?;
            if id == 0 {
                return Err("redundant default variant");
            }
            id
        } else {
            options.map_or(0, |o| o.mVariant)
        };
        let population = if flags & POPULATION != 0 {
            Some(PopulationRules {
                player_limit: input.number()? as i32,
                deathmatch: input.flag()?,
                lobby_difficulty: input.number()?,
                wonders_to_win: input.number()?,
            })
        } else {
            None
        };
        if !input.0.is_empty() {
            return Err("trailing match rules");
        }
        let rules = Self { options, population, variant };
        rules.validate()?;
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkpoint_preserves_difficulty_lock_only_with_options() {
        for locked in [false, true] {
            let options = EeAppOptionsFields { mLockDifficulty: locked, ..Default::default() };
            let bytes = Rules { options: Some(options), population: None, variant: 0 }.encode();
            assert_eq!(bytes[0], if locked { OPTIONS | LOCK_DIFFICULTY } else { OPTIONS });
            assert_eq!(Rules::decode(&bytes).unwrap().options.unwrap().mLockDifficulty, locked);
        }
        assert!(Rules::decode(&[LOCK_DIFFICULTY]).is_err());
    }
}
