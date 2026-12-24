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
        if self.options.is_some_and(|o| o.unit_limit > i32::MAX as u32)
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
            if options.lock_difficulty {
                flags |= LOCK_DIFFICULTY;
            }
        } else if self.variant != 0 {
            flags |= VARIANT_ONLY;
        }
        let mut out = vec![flags];
        if let Some(o) = self.options {
            for value in [
                o.game_speed,
                o.load_type,
                o.map_size,
                o.epoch_start as u32,
                o.epoch_end as u32,
                o.variant,
                o.resources,
                o.unit_limit,
                o.wonders_for_victory,
                o.difficulty,
                o.campaign_checksum,
            ] {
                out.extend(value.to_le_bytes());
            }
            out.extend(
                [
                    o.victory,
                    o.lock_teams,
                    o.lock_speed,
                    o.reveal_map,
                    o.cheat_codes,
                    o.record_games,
                    o.allow_custom_civs,
                    o.b407,
                    o.is_multiplayer,
                    o.is_scenario_game,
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
                game_speed: input.number()?,
                load_type: input.number()?,
                map_size: input.number()?,
                epoch_start: input.number()? as i32,
                epoch_end: input.number()? as i32,
                variant: input.number()?,
                resources: input.number()?,
                unit_limit: input.number()?,
                wonders_for_victory: input.number()?,
                difficulty: input.number()?,
                campaign_checksum: input.number()?,
                victory: input.flag()?,
                lock_teams: input.flag()?,
                lock_speed: input.flag()?,
                lock_difficulty: flags & LOCK_DIFFICULTY != 0,
                reveal_map: input.flag()?,
                cheat_codes: input.flag()?,
                record_games: input.flag()?,
                allow_custom_civs: input.flag()?,
                b407: input.flag()?,
                is_multiplayer: input.flag()?,
                is_scenario_game: input.flag()?,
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
            options.map_or(0, |o| o.variant)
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
