//! The player's plain members as records: `RTSPlayer`'s ([`EeUnitsRtsPlayerFields`]), `EEPlayer`'s saved numbers
//! ([`EeUnitsPlayerSaved`]) and its other members ([`EeUnitsPlayerFields`]), with the two Rust objects the last one
//! points to ([`EeUnitsQueued`], [`EeUnitsPlayerWonders`]). The fields keep their C++ names, types and order. The
//! loads, saves and bodies over them are ee_sim::units' (rts_player_save.rs, player_save.rs, player.rs,
//! player_units.rs).

use crate::game_ids::EEImprovementKind;
use crate::ids::{ClassId, PlayerHandle, PlayerId};
use crate::unit_ids::WonderPower;
use std::collections::BTreeMap;

/// The directed enemy flag and bilateral alliance are separate. A player
/// may see shared terrain only when both players have enabled it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Relation {
    pub allied: bool,
    pub enemy: bool,
    pub shared_sight: bool,
}

struct Toward(Option<PlayerHandle>);
impl crate::units::player::PlayerQuery for Toward {
    type Output = Relation;
    fn read(self, w: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Relation {
        let Some((a, b)) = w.player_by_handle(player).zip(w.player_by_handle(self.0)) else {
            return Relation { allied: player == self.0, ..Relation::default() };
        };
        let allied = a.is_allied_with(b);
        Relation {
            allied,
            enemy: a.saved.enemies.get(b.rts.player_id.index()).is_some_and(|&value| value != 0),
            shared_sight: allied && a.saved.shared_los && b.saved.shared_los,
        }
    }
}

pub fn relation(
    world: &crate::World,
    player: impl Into<Option<PlayerHandle>>,
    other: impl Into<Option<PlayerHandle>>,
) -> Relation {
    use crate::units::player::PlayerQuery;
    Toward(other.into()).read(world, player.into())
}

/// `RTSPlayer`'s plain members, in the class's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsRtsPlayerFields {
    /// the next unit id's low 24 bits (saved)
    pub next_unique_id: u32,
    /// the player's number, its place in the world (saved)
    pub player_id: PlayerId,
    /// its units (saved)
    pub unit_count: u32,
    /// the lobby slot (0xff none; not saved)
    pub slot: u8,
    /// sees the whole map (saved; cleared for 0.207 and older)
    pub sees_all: bool,
    /// keeps a visibility map (saved)
    pub save_vis_map: bool,
    /// an observer (saved)
    pub observer_mode: bool,
}

/// A player before its session names it: number 0, nature's.
impl Default for EeUnitsRtsPlayerFields {
    fn default() -> Self {
        Self {
            next_unique_id: 0,
            player_id: PlayerId::GAIA,
            unit_count: 0,
            slot: 0,
            sees_all: false,
            save_vis_map: false,
            observer_mode: false,
        }
    }
}

/// `EEPlayer`'s saved numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPlayerSaved {
    /// the scenario's player variables (zeroed together; saved)
    pub scenario_variables: [u32; 10],
    /// non-zero: at war with that player (calamity targets; the store's diplomacy table)
    pub enemies: [u32; 17],
    /// the tributes given and received by resource (two rows of 5)
    pub tributes: [u32; 10],
    /// 0..3 (the chat form's radio buttons 3, 2, 4, 5)
    pub chat_type: u32,
    pub combat_state: u32,
    pub game_result: u32,
    pub free_unit_counter: u32,
    pub free_unit_interval: u32,
    /// indexed by a resource (2..6 used)
    pub resource_caps: [i32; 7],
    pub pop_limit: i32,
    pub population_count: i32,
    pub end_of_game_count: i32,
    /// written, never read back (a load reads and drops the word)
    pub num_capitols: i32,
    /// indexed by a resource 2..6 as `[resource - 2]`
    pub resource_trade: [i32; 5],
    pub insurance_refunds: [i32; 5],
    pub num_vital_buildings: i32,
    pub high_ground_bonus: f32,
    pub heal_timer: f32,
    pub send_chat_message: [bool; 17],
    pub shared_los: bool,
    pub disconnected: bool,
    pub civilization_locked: bool,
    pub civilization_chosen: bool,
    pub civ_upgrades_purchased: bool,
}

/// The queued improvements: per unit type the running timer (`first`) and the improvements in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeUnitsQueued {
    pub map: BTreeMap<ClassId, (f32, Vec<EEImprovementKind>)>,
}

impl EeUnitsQueued {
    /// `operator[]`: the entry, made (0, empty) if absent.
    pub fn entry(&mut self, key: ClassId) -> &mut (f32, Vec<EEImprovementKind>) {
        self.map.entry(key).or_insert((0.0, Vec::new()))
    }
}

/// `EEPlayer`'s other members.
#[derive(Clone, Debug, PartialEq)]
pub struct EeUnitsPlayerFields {
    /// `kNoUnitClass` (0xffffffff): none; a unit class table index
    pub hack_unit_class: Option<ClassId>,
    pub conversion_factor: f32,
    /// the tribute fee (0.4)
    pub tribute_fee: f32,
    /// food, wood, stone, gold, iron: taken out of the store for a tribute that is not paid yet
    pub tribute_held: [u32; 5],
    pub max_starting_citizens: i32,
    /// the damage taken from each player
    pub damage_from: [i32; 17],
    pub num_attacks: i32,
    pub last_acknowledgement_time: i32,
    pub last_acknowledged_group: i32,
    pub hero_limit: i32,
    pub mining_limit: i32,
    pub laf0: i32,
    pub share_bonus: i32,
    pub population_limit_bonus: i32,
    pub num_heroes: i32,
    pub num_heroes_in_production: i32,
    pub num_teleporters: i32,
    pub area_conversion: bool,
    pub bb42: bool,
    pub bb44: bool,
    pub instant_build: bool,
    pub heals_units: bool,
    pub behind_firewall: bool,
    pub earthquake_shaken: bool,
    pub shift_mode: bool,
    pub jit_manufacturing: bool,
    /// the queued improvements
    pub queued: EeUnitsQueued,
    /// the wonders' types and powers (player_units.rs)
    pub wonder_state: EeUnitsPlayerWonders,
}

impl Default for EeUnitsPlayerFields {
    /// zeros and empty queue/wonders (`Reset` sets the C++ values)
    fn default() -> Self {
        EeUnitsPlayerFields {
            hack_unit_class: Some(ClassId::new(0)),
            conversion_factor: 0.0,
            tribute_fee: 0.0,
            tribute_held: [0; 5],
            max_starting_citizens: 0,
            damage_from: [0; 17],
            num_attacks: 0,
            last_acknowledgement_time: 0,
            last_acknowledged_group: 0,
            hero_limit: 0,
            mining_limit: 0,
            laf0: 0,
            share_bonus: 0,
            population_limit_bonus: 0,
            num_heroes: 0,
            num_heroes_in_production: 0,
            num_teleporters: 0,
            area_conversion: false,
            bb42: false,
            bb44: false,
            instant_build: false,
            heals_units: false,
            behind_firewall: false,
            earthquake_shaken: false,
            shift_mode: false,
            jit_manufacturing: false,
            queued: EeUnitsQueued::default(),
            wonder_state: EeUnitsPlayerWonders::default(),
        }
    }
}

/// The wonders' Rust state: the count of the player's wonders per unit type (`mWonderTypeCounts`) and the powers
/// they grant, in the order granted (`mWonderPowers`: a power once per wonder type that grants it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeUnitsPlayerWonders {
    pub counts: BTreeMap<ClassId, i32>,
    pub powers: Vec<WonderPower>,
}

#[cfg(test)]
mod tests {
    use super::relation;
    use crate::ids::PlayerId;
    use crate::world::player::Player;

    #[test]
    fn saved_allies_are_resolved_before_install_even_when_slots_are_occupied() {
        let one = PlayerId::new(1).unwrap();
        let two = PlayerId::new(2).unwrap();
        let mut w = crate::World::new();
        let (a, b) = {
            let mut a = Box::new(Player::new());
            a.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            let mut b = Box::new(Player::new_computer());
            b.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
            (w.register_unplaced_player(a), w.register_unplaced_player(b))
        };
        assert!(relation(&w, a, b).allied);
        {
            let mut old = Box::new(Player::new());
            old.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            old.saved.enemies[2] = 1;
            w.set_player(one, old);
            w.stage_player(one, a);
            w.stage_player(two, b);
        }
        assert!(relation(&w, b, a).allied);
        {
            w.install_player_from_handle(one, a);
            w.install_player_from_handle(two, b);
        }
        assert!(relation(&w, a, b).allied);
        w.player_mut(two).unwrap().saved.enemies[1] = 1;
        assert!(!relation(&w, a, b).allied);
        assert!(!relation(&w, a, b).enemy);
        assert!(relation(&w, b, a).enemy);
        assert!(relation(&w, None, None).allied);
        {
            w.player_mut(two).unwrap().saved.enemies[1] = 0;
            w.player_mut(two).unwrap().saved.shared_los = true;
            w.player_mut(one).unwrap().saved.shared_los = false;
        }
        assert!(!relation(&w, a, b).shared_sight);
        w.player_mut(one).unwrap().saved.shared_los = true;
        assert!(relation(&w, a, b).shared_sight);
        w.clear();
    }
}
