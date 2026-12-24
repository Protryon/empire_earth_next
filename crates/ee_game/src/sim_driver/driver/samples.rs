//! The players' samples, counted over their units.

use super::*;

/// The categories a sample counts as buildings.
pub fn is_building_category(category: EEUnitCategory) -> bool {
    use EEUnitCategory as C;
    matches!(
        category,
        C::kUnitCategoryBuilding
            | C::kUnitCategoryNavalBuilding
            | C::kUnitCategoryMiningBuilding
            | C::kUnitCategoryGate
            | C::kUnitCategoryFortress
            | C::kUnitCategoryBuildingPriest
            | C::kUnitCategorySpaceBuilding
    )
}

/// One unit's part of a sample: its category, family, wall and tower flags, hit points and attack (None: no stats).
pub struct SampleUnit {
    pub category: EEUnitCategory,
    pub family: FamilyId,
    pub wall: bool,
    pub tower: bool,
    pub hit_points: i32,
    pub attack: Option<f32>,
}

/// A living unit counted into a player's sample (`value` its class's cost).
pub fn count_unit(p: &mut PlayerSample, u: &SampleUnit, value: i32) -> bool {
    use EEUnitCategory as C;
    if matches!(u.category, C::kUnitCategoryAmbient | C::kUnitCategoryResource | C::kUnitCategoryProjectile) {
        return false; // the AI's path points (ambient units), resources, shots
    }
    if matches!(u.category, C::kUnitCategoryLandCitizen | C::kUnitCategoryNavalCitizen) {
        p.citizens += 1;
    } else if is_building_category(u.category) {
        p.buildings += 1;
        if u.family == ee_data::known::family::TOWERS || u.family == ee_data::known::family::TOWER_SPACE_TURRET {
            p.towers += 1;
        }
        if u.wall && !u.tower {
            p.walls += 1;
        }
    } else {
        p.army += 1;
        if matches!(u.category, C::kUnitCategoryNaval | C::kUnitCategorySubmergedNaval | C::kUnitCategoryNavalTransport)
        {
            p.naval += 1;
        } else if matches!(
            u.category,
            C::kUnitCategoryAirplane | C::kUnitCategoryHelicopter | C::kUnitCategoryHelicopterTransport
        ) {
            p.air += 1;
        }
        if let Some(attack) = u.attack {
            p.strength = p.strength.wrapping_add(ee_sim::units::player::trunc_long(u.hit_points as f32 * attack));
        }
    }
    p.value = p.value.wrapping_add(value);
    true
}

pub(super) fn sample_player(
    game: &dyn Game,
    player: &ee_sim::world::PlayerView,
    i: usize,
    human: bool,
    epoch: i32,
    sim_world: &ee_sim::World,
) -> PlayerSample {
    let saved = &player.player().saved;
    let tree = player.tech_tree_id();
    let caps: [i32; 7] = saved.resource_caps;
    let mut p = PlayerSample {
        index: i as u32,
        human,
        epoch,
        population: saved.population_count,
        victory_units: saved.end_of_game_count,
        result: saved.game_result,
        wonders: player.wonders().len() as i32,
        resources: [caps[2], caps[3], caps[4], caps[5], caps[6]],
        ..PlayerSample::default()
    };
    let mut live = Vec::new();
    crate::gamecpp::records::visit_player_units(
        player,
        |_, unit| {
            if unit.complex_key().is_none() || unit.hit_points() <= 0 {
                return;
            }
            let Some(class) = unit.class() else { return };
            let fields = &class.unit_class().fields;
            let u = SampleUnit {
                category: class.category(),
                family: class.family(),
                wall: fields.is_wall,
                tower: fields.is_tower,
                hit_points: unit.hit_points() as i32,
                attack: unit.stats().map(|s| s.upgrade().fields.attack),
            };
            live.push((u, class.technology(), class.unit_type() as u32));
        },
        sim_world,
    );
    // Pricing calls into the technology tree, after releasing the arena.
    for (u, technology, kind) in live {
        let value = if tree.is_some() { game.unit_value(player.key(), technology, kind, sim_world) } else { 0 };
        count_unit(&mut p, &u, value);
    }
    p
}
