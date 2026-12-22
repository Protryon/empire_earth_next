//! A trigger condition's test (`EESMCondition::Evaluate`, `Compare`, `GetPlayerValue`) and the scenario's player
//! choice (`EEScenarioManager::ChoosePlayer`) over the host's reads, in the original's order of reads and draws.

use crate::scenario::ftol;
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;

/// `kSMCondition*` (ee_sim scenario::ids).
pub const EE_SCENARIO_CONDITION_ALWAYS_TRUE: u32 = 0;
pub const EE_SCENARIO_CONDITION_OBJECT: u32 = 1;
pub const EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE: u32 = 2;
pub const EE_SCENARIO_CONDITION_PLAYER_TECHNOLOGY: u32 = 3;
pub const EE_SCENARIO_CONDITION_TRIGGER_ATTRIBUTE: u32 = 4;
pub const EE_SCENARIO_CONDITION_PLAYER_DIPLOMACY: u32 = 5;
pub const EE_SCENARIO_CONDITION_GAME_ATTRIBUTE: u32 = 6;
pub const EE_SCENARIO_CONDITION_CHAT_CONTAINS: u32 = 7;

/// `kSMCompare*`: <, <=, ==, >=, >.
const EE_SCENARIO_K_LESS: u32 = 0;
const EE_SCENARIO_K_LESS_OR_EQUAL: u32 = 1;
const EE_SCENARIO_K_EQUAL: u32 = 2;
const EE_SCENARIO_K_GREATER_OR_EQUAL: u32 = 3;
const EE_SCENARIO_K_GREATER: u32 = 4;

/// `kResource*`: the player's resource indices.
const EE_SCENARIO_K_FOOD: i32 = 2;
const EE_SCENARIO_K_WOOD: i32 = 3;
const EE_SCENARIO_K_STONE: i32 = 4;
const EE_SCENARIO_K_GOLD: i32 = 5;
const EE_SCENARIO_K_IRON: i32 = 6;

/// `kSMConditionGameAttribute`'s time of day factor (0x44605c).
const EE_SCENARIO_K_HOURS_PER_DAY: f32 = -24.0;
/// `kSMPlayerValueMiningLimit`.
const EE_SCENARIO_K_VALUE_MINING_LIMIT: u32 = 61;

/// A condition's settings (`EESMCondition`'s plain members).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioCondition {
    pub kind: u32,
    pub op: u32,
    pub difficulty: u32,
    pub diplomacy: u32,
    pub attribute: u32,
    pub other_attribute: u32,
    pub technology: i32,
    pub amount: u32,
    pub object_index: u32,
    pub player: u32,
    pub other_player: u32,
    pub min_time: u32,
    pub max_time: u32,
    pub hour: u32,
    pub trigger: u32,
    pub is_trigger_on: bool,
    pub has_trigger_fired: bool,
    pub uses_difficulty: bool,
    pub uses_elapsed_time: bool,
    pub uses_hour: bool,
    pub uses_player_attribute: bool,
}

/// `EESMCondition::Compare`: the value against the target under the operator; false for an unknown operator.
pub fn compare(value: u32, op: u32, target: u32) -> bool {
    match op {
        EE_SCENARIO_K_LESS => value < target,
        EE_SCENARIO_K_LESS_OR_EQUAL => value <= target,
        EE_SCENARIO_K_EQUAL => value == target,
        EE_SCENARIO_K_GREATER_OR_EQUAL => value >= target,
        EE_SCENARIO_K_GREATER => value > target,
        _ => false,
    }
}

/// `EEAIRandomShuffle` (Dinkum's `random_shuffle` with the AI's generator): element k swaps with a draw of
/// `GetRandom(0, k)` for k from 1, the first element left alone.
pub fn shuffle<H: Host, T>(host: &mut H, values: &mut [T], sim_world: &mut crate::World) {
    shuffle_with(values, |low, high| host.read(ScenarioRead::Random(low, high), sim_world) as i32)
}

fn shuffle_with<T>(values: &mut [T], mut draw: impl FnMut(i32, i32) -> i32) {
    for at in 1..values.len() {
        // the generator's `max(n - 1, 0)` of n = at + 1
        let pick = draw(0, at as i32) as usize;
        values.swap(at, pick);
    }
}

/// `EEScenarioManager::ChoosePlayer` with its capture record (`listed`: whether the caller takes the players).
pub fn choose_player_recorded<H: Host>(
    host: &mut H,
    kind: i32,
    single: bool,
    listed: bool,
    sim_world: &mut crate::World,
) -> (i32, Vec<i32>) {
    let seed = host.read(ScenarioRead::CaptureSeed, sim_world);
    let (result, players) = choose_player(host, kind, single, sim_world);
    if seed >= 0 {
        host.players(kind, single, result, if listed { Some(&players) } else { None }, seed as u32, sim_world);
    }
    (result, players)
}

/// `EEScenarioManager::ChoosePlayer`: a scenario player choice (0 nature, 1/3 a random/every human, 2/4 a
/// random/every computer, 5/6 a random player with/without nature, 7+ player n-6) as the players and the chosen one
/// (-1 for none or a group).
pub fn choose_player<H: Host>(host: &mut H, kind: i32, single: bool, sim_world: &mut crate::World) -> (i32, Vec<i32>) {
    host.select_players(kind.into(), single, sim_world)
}

/// Decode the wire choice once. Reading candidates and drawing from
/// them must agree about whether nature participates and whether a
/// random choice consumes the simulation stream.
#[derive(Clone, Copy)]
pub enum PlayerSelector {
    Nature,
    Seat(i32),
    ByController { human: bool, random: bool },
    Random { include_nature: bool },
}

impl From<i32> for PlayerSelector {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Nature,
            1..=4 => Self::ByController { human: matches!(value, 1 | 3), random: value <= 2 },
            5 | 6 => Self::Random { include_nature: value == 5 },
            _ => Self::Seat(value.wrapping_sub(6)),
        }
    }
}

/// Resolve all roster queries before a random draw can reenter that roster.
pub(super) struct PlayerChoice {
    selector: PlayerSelector,
    count: u32,
    players: Vec<i32>,
}

impl PlayerChoice {
    #[cfg(not(test))]
    pub(super) fn supports_population(
        world: &crate::World,
        kind: u32,
        rules: crate::units::player_econ::PopulationRules,
    ) -> bool {
        Self::installed_players(world, (kind as i32).into())
            .all(|p| crate::cp::player_game::can_recount(world, p, rules))
    }

    /// All installed candidates, in scenario order, before any random choice.
    #[cfg(not(test))]
    pub(super) fn installed_players(
        world: &crate::World,
        selector: PlayerSelector,
    ) -> impl Iterator<Item = &crate::world::Player> {
        Self::installed_slots(world, selector)
            .into_iter()
            .filter_map(move |slot| crate::ids::PlayerId::from_index(slot as usize).and_then(|id| world.player(id)))
    }
    #[cfg(not(test))]
    pub(super) fn installed_slots(world: &crate::World, selector: PlayerSelector) -> Vec<i32> {
        Self::installed(world, selector).players
    }

    pub(super) fn installed(world: &crate::World, selector: PlayerSelector) -> Self {
        let count = world.players().last().map_or(0, |(id, _)| u32::from(id.raw()) + 1);
        Self::read(selector, count, |slot, human| {
            crate::ids::PlayerId::from_index(slot as usize).and_then(|id| world.player(id)).is_some_and(|p| {
                if human {
                    p.is_human()
                } else {
                    p.is_computer()
                }
            })
        })
    }
    pub(super) fn read(selector: PlayerSelector, count: u32, mut matches: impl FnMut(i32, bool) -> bool) -> Self {
        let mut players = Vec::new();
        match selector {
            PlayerSelector::Nature => players.push(0),
            PlayerSelector::Seat(slot) => {
                if slot < count as i32 {
                    players.push(slot);
                }
            }
            PlayerSelector::ByController { human, .. } => {
                for i in 1..count {
                    if matches(i as i32, human) {
                        players.push(i as i32);
                    }
                }
            }
            PlayerSelector::Random { include_nature } => {
                players.extend((u32::from(!include_nature)..count).map(|slot| slot as i32))
            }
        }
        Self { selector, count, players }
    }

    /// A fixed seat or roster needs no RNG observer boundary. A controller
    /// shuffle of zero or one entry also leaves the order unchanged.
    pub(super) fn fixed(self) -> Result<Vec<i32>, Self> {
        match self.selector {
            PlayerSelector::Random { .. } => Err(self),
            PlayerSelector::ByController { random: true, .. } if self.players.len() > 1 => Err(self),
            _ => Ok(self.players),
        }
    }

    pub(super) fn resolve(self, single: bool, mut draw: impl FnMut(i32, i32) -> i32) -> (i32, Vec<i32>) {
        let Self { selector, count, mut players } = self;
        let result = match selector {
            PlayerSelector::ByController { random: true, .. } if !players.is_empty() => {
                shuffle_with(&mut players, draw);
                players[0]
            }
            PlayerSelector::ByController { .. } => return (-1, players),
            PlayerSelector::Random { include_nature } => draw(i32::from(!include_nature), count.wrapping_sub(1) as i32),
            PlayerSelector::Nature | PlayerSelector::Seat(_) => {
                return (players.first().copied().unwrap_or(-1), players)
            }
        };
        if single {
            players = vec![result];
        }
        (result, players)
    }
}

/// `EESMCondition::GetPlayerValue`: a player's value for a condition (a resource, a random one, population,
/// units, difficulty, a scenario variable, tribute, a statistic, the mining limit); 0 without the player.
pub fn player_value<H: Host>(host: &mut H, player: i32, kind: u32, sim_world: &mut crate::World) -> u32 {
    if host.read(ScenarioRead::PlayerExists(player), sim_world) == 0 {
        return 0;
    }
    let resource = |sim_world: &mut crate::World, host: &mut H, r: i32| {
        host.read(ScenarioRead::Resource(player, r), sim_world) as i32
    };
    let tribute = |sim_world: &mut crate::World, host: &mut H, t: i32| {
        host.read(ScenarioRead::Tribute(player, t), sim_world) as u32
    };
    match kind {
        0 => {
            let pick = host.read(ScenarioRead::Random(2, 6), sim_world) as u32;
            player_value(host, player, pick, sim_world)
        }
        1 => {
            let sum = resource(sim_world, host, EE_SCENARIO_K_IRON)
                .wrapping_add(resource(sim_world, host, EE_SCENARIO_K_GOLD))
                .wrapping_add(resource(sim_world, host, EE_SCENARIO_K_STONE))
                .wrapping_add(resource(sim_world, host, EE_SCENARIO_K_WOOD))
                .wrapping_add(resource(sim_world, host, EE_SCENARIO_K_FOOD));
            sum as u32
        }
        2 => resource(sim_world, host, EE_SCENARIO_K_STONE) as u32,
        3 => resource(sim_world, host, EE_SCENARIO_K_GOLD) as u32,
        4 => resource(sim_world, host, EE_SCENARIO_K_WOOD) as u32,
        5 => resource(sim_world, host, EE_SCENARIO_K_FOOD) as u32,
        6 => resource(sim_world, host, EE_SCENARIO_K_IRON) as u32,
        7 => host.read(ScenarioRead::Population(player), sim_world) as u32,
        8 => host.read(ScenarioRead::PopulationLimit(player), sim_world) as u32,
        9 => host.read(ScenarioRead::UnitCount(player), sim_world) as u32,
        10 => {
            let d = host.read(ScenarioRead::ComputerDifficulty(player), sim_world);
            if d < 0 {
                0
            } else {
                d as u32
            }
        }
        11..=20 => host.read(ScenarioRead::Variable(player, (kind - 11) as i32), sim_world) as u32,
        // the tributes: food, wood, stone, gold, iron sent [0..4], received [5..9]
        21 => tribute(sim_world, host, 0),
        22 => tribute(sim_world, host, 5),
        23 => tribute(sim_world, host, 1),
        24 => tribute(sim_world, host, 6),
        25 => tribute(sim_world, host, 2),
        26 => tribute(sim_world, host, 7),
        27 => tribute(sim_world, host, 3),
        28 => tribute(sim_world, host, 8),
        29 => tribute(sim_world, host, 4),
        30 => tribute(sim_world, host, 9),
        _ => {
            if kind.wrapping_sub(30) < 31 {
                host.read(ScenarioRead::Statistic(player, (kind - 30) as i32), sim_world) as u32
            } else if kind == EE_SCENARIO_K_VALUE_MINING_LIMIT {
                host.read(ScenarioRead::MiningLimit(player), sim_world) as u32
            } else {
                0
            }
        }
    }
}

/// Technology reads can share one world borrow after player choice and
/// its capture have returned. Empty selections always fail, and only a
/// group choice may stop at its first match.
pub(super) trait ConditionHost: Host {
    fn matches_technology(&mut self, players: &[i32], technology: i32, any: bool, sim_world: &crate::World) -> bool;
}

pub(super) fn technology_matches(results: impl Iterator<Item = bool>, any: bool) -> bool {
    let mut matched = false;
    for (index, available) in results.enumerate() {
        if any && available {
            return true;
        }
        matched = (matched || index == 0) && available;
    }
    matched
}

#[cfg(not(test))]
impl ConditionHost for EeScenarioHost<'_> {
    fn matches_technology(&mut self, players: &[i32], technology: i32, any: bool, sim_world: &crate::World) -> bool {
        self.scene.records(|records| records.matches_technology(players, technology, any), sim_world)
    }
}

/// Read the condition and any related manager fields in one generation.
/// Recursive evaluation and player draws resume after releasing that generation.
#[derive(Debug, PartialEq)]
pub(super) enum Evaluation {
    Ready(bool),
    Object(u32),
    Players(EeScenarioCondition),
    Chat { needle: Vec<u8>, message: Vec<u8> },
}

impl Evaluation {
    pub(super) fn prepare(
        lists: &super::store::ScenarioLists<'_>,
        id: crate::ids::ScenarioElementId,
        c: EeScenarioCondition,
        day: f32,
        difficulty: i32,
    ) -> Self {
        match c.kind {
            EE_SCENARIO_CONDITION_ALWAYS_TRUE => Self::Ready(true),
            EE_SCENARIO_CONDITION_OBJECT => Self::Object(c.object_index),
            EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE
            | EE_SCENARIO_CONDITION_PLAYER_TECHNOLOGY
            | EE_SCENARIO_CONDITION_PLAYER_DIPLOMACY => Self::Players(c),
            EE_SCENARIO_CONDITION_TRIGGER_ATTRIBUTE => Self::Ready(
                (!c.has_trigger_fired && !c.is_trigger_on)
                    || lists.trigger(c.trigger as usize).is_some_and(|trigger| {
                        let state = &trigger.mFields;
                        (!c.has_trigger_fired || state.mHasFired) && (!c.is_trigger_on || state.mIsOn)
                    }),
            ),
            EE_SCENARIO_CONDITION_GAME_ATTRIBUTE => {
                let time = lists.manager().map_or(0., |manager| manager.fields.mTime);
                Self::Ready(game_matches(&c, time, day, difficulty))
            }
            EE_SCENARIO_CONDITION_CHAT_CONTAINS => Self::Chat {
                needle: lists
                    .by_id(id)
                    .and_then(|element| element.as_condition())
                    .map_or_else(Vec::new, |condition| condition.mChatText.bytes_vec()),
                message: lists.manager().map_or_else(Vec::new, |manager| manager.data.mLastChatText.bytes_vec()),
            },
            _ => Self::Ready(false),
        }
    }

    pub(super) fn resolve(
        self,
        host: &mut (impl ConditionHost + super::object_effects::ObjectEffects),
        sim_world: &mut crate::World,
    ) -> bool {
        match self {
            Self::Ready(result) => result,
            Self::Object(index) => host.evaluate_object(index, sim_world).unwrap_or(false),
            Self::Players(c) => evaluate_players(host, &c, sim_world),
            Self::Chat { needle, message } => super::object_reads::chat_contains(needle, message),
        }
    }
}

fn game_matches(c: &EeScenarioCondition, time_ms: f32, day: f32, difficulty: i32) -> bool {
    if c.uses_elapsed_time {
        let time = time_ms * 0.001;
        if !(c.min_time as f32 <= time && c.max_time as f32 >= time) {
            return false;
        }
    }
    if c.uses_hour {
        // Convert to a signed 32-bit hour before the unsigned subtraction.
        let hour = ftol(day * EE_SCENARIO_K_HOURS_PER_DAY) as u32;
        if 30u32.wrapping_sub(hour) % 24 < c.hour {
            return false;
        }
    }
    if c.uses_difficulty {
        return difficulty == c.difficulty as i32;
    }
    c.uses_elapsed_time || c.uses_hour
}

impl EeScenarioCondition {
    /// A random controller may shuffle, a random attribute draws a resource,
    /// and checking a computer's population limit can initialize its cap.
    pub(super) fn fixed_players(self) -> bool {
        let fixed = |slot: u32| {
            matches!(
                PlayerSelector::from(slot as i32),
                PlayerSelector::Nature | PlayerSelector::Seat(_) | PlayerSelector::ByController { random: false, .. }
            )
        };
        fixed(self.player)
            && match self.kind {
                EE_SCENARIO_CONDITION_PLAYER_TECHNOLOGY => true,
                EE_SCENARIO_CONDITION_PLAYER_DIPLOMACY => fixed(self.other_player),
                EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE => {
                    !matches!(self.attribute, 0 | 8)
                        && (!self.uses_player_attribute
                            || (fixed(self.other_player) && !matches!(self.other_attribute, 0 | 8)))
                }
                _ => false,
            }
    }
}

/// The player conditions (attribute, technology, diplomacy) for any or all of the chosen players.
pub(super) fn evaluate_players<H: ConditionHost>(
    host: &mut H,
    c: &EeScenarioCondition,
    sim_world: &mut crate::World,
) -> bool {
    let (chosen, players) = choose_player_recorded(host, c.player as i32, false, true, sim_world);
    let any = chosen == -1;
    if c.kind == EE_SCENARIO_CONDITION_PLAYER_TECHNOLOGY {
        return !players.is_empty() && host.matches_technology(&players, c.technology, any, sim_world);
    }
    let mut result = false;
    for (i, &p) in players.iter().enumerate() {
        let mut player_result = false;
        if any && result {
            break;
        }
        if c.kind == EE_SCENARIO_CONDITION_PLAYER_DIPLOMACY {
            if host.read(ScenarioRead::PlayerExists(p), sim_world) != 0 {
                let (other_chosen, others) =
                    choose_player_recorded(host, c.other_player as i32, false, true, sim_world);
                let any_other = other_chosen == -1;
                for (j, &q) in others.iter().enumerate() {
                    if any_other {
                        player_result = host.read(ScenarioRead::Enemy(p, q), sim_world) as u32 == c.diplomacy;
                        if player_result {
                            break;
                        }
                    } else {
                        if (player_result || j == 0)
                            && host.read(ScenarioRead::Enemy(p, q), sim_world) as u32 == c.diplomacy
                        {
                            player_result = true;
                            continue;
                        }
                        player_result = false;
                    }
                }
            }
        } else if c.kind == EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE {
            let value = player_value(host, p, c.attribute, sim_world);
            if c.uses_player_attribute {
                let (other_chosen, others) =
                    choose_player_recorded(host, c.other_player as i32, false, true, sim_world);
                let any_other = other_chosen == -1;
                player_result = false;
                for (j, &q) in others.iter().enumerate() {
                    let other_value = player_value(host, q, c.other_attribute, sim_world);
                    if any_other {
                        player_result = compare(value, c.op, other_value);
                        if player_result {
                            break;
                        }
                    } else {
                        player_result = (player_result || j == 0) && compare(value, c.op, other_value);
                    }
                }
            } else {
                player_result = compare(value, c.op, c.amount);
            }
        }
        if any {
            result = player_result;
            if player_result {
                break;
            }
        } else {
            result = (result || i == 0) && player_result;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A scripted world: players with flags and values, a random stream, a log of every read.
    #[derive(Default)]
    struct World {
        available: bool,
        players: u32,
        exists: Vec<bool>,
        human: Vec<bool>,
        computer: Vec<bool>,
        values: BTreeMap<ScenarioRead, i64>,
        draws: Vec<i64>,
        log: Vec<ScenarioRead>,
    }

    impl ConditionHost for World {
        fn matches_technology(
            &mut self,
            players: &[i32],
            technology: i32,
            any: bool,
            _sim_world: &crate::World,
        ) -> bool {
            technology_matches(
                players.iter().map(|&player| {
                    self.exists[player as usize]
                        && player == 1
                        && (technology == 4 || (technology == 100 && self.available))
                }),
                any,
            )
        }
    }

    impl Host for World {
        fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
            self.log.push(op);
            match op {
                ScenarioRead::NumPlayers => self.players as i64,
                ScenarioRead::PlayerExists(a) => *self.exists.get(a as usize).unwrap_or(&false) as i64,
                ScenarioRead::PlayerHuman(a) => self.human[a as usize] as i64,
                ScenarioRead::PlayerComputer(a) => self.computer[a as usize] as i64,
                ScenarioRead::CaptureSeed => -1,
                ScenarioRead::Random(a, b) => {
                    let d = self.draws.remove(0);
                    assert!(d >= a as i64 && d <= b as i64, "draw {d} outside {a}..={b}");
                    d
                }
                _ => *self.values.get(&op).unwrap_or(&0),
            }
        }
    }

    fn world() -> World {
        World {
            players: 4,
            exists: vec![true, true, true, false],
            human: vec![false, true, false, false],
            computer: vec![false, false, true, true],
            ..World::default()
        }
    }

    #[test]
    fn compare_takes_the_five_operators_and_nothing_else() {
        assert!(compare(1, 0, 2) && !compare(2, 0, 2));
        assert!(compare(2, 1, 2) && !compare(3, 1, 2));
        assert!(compare(2, 2, 2) && !compare(1, 2, 2));
        assert!(compare(2, 3, 2) && !compare(1, 3, 2));
        assert!(compare(3, 4, 2) && !compare(2, 4, 2));
        assert!(!compare(2, 5, 2) && !compare(0, u32::MAX, 0));
    }

    #[test]
    fn the_shuffle_draws_from_one_up_as_random_shuffle() {
        let sim_world = &mut crate::World::new();
        let mut w = World { draws: vec![0, 2, 1], ..World::default() };
        let mut v = [10, 20, 30, 40];
        shuffle(&mut w, &mut v, sim_world);
        // at 1: swap with 0; at 2: with 2; at 3: with 1
        assert_eq!(v, [20, 40, 30, 10]);
        assert_eq!(w.log, vec![ScenarioRead::Random(0, 1), ScenarioRead::Random(0, 2), ScenarioRead::Random(0, 3)]);
        let mut one = [7];
        shuffle(&mut w, &mut one, sim_world);
        assert_eq!(w.log.len(), 3);
    }

    #[test]
    fn choose_player_covers_every_kind() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        assert_eq!(choose_player(&mut w, 0, false, sim_world), (0, vec![0]));
        assert_eq!(choose_player(&mut w, 3, false, sim_world), (-1, vec![1]));
        assert_eq!(choose_player(&mut w, 4, true, sim_world), (-1, vec![2, 3]));
        w.draws = vec![0];
        assert_eq!(choose_player(&mut w, 2, false, sim_world), (3, vec![3, 2]));
        w.draws = vec![1];
        assert_eq!(choose_player(&mut w, 2, true, sim_world), (2, vec![2]));
        // one human: no draw
        let before = w.log.len();
        assert_eq!(choose_player(&mut w, 1, true, sim_world), (1, vec![1]));
        assert!(!w.log[before..].iter().any(|r| matches!(r, ScenarioRead::Random(_, _))));
        w.draws = vec![2];
        assert_eq!(choose_player(&mut w, 5, false, sim_world), (2, vec![0, 1, 2, 3]));
        w.draws = vec![3];
        assert_eq!(choose_player(&mut w, 6, true, sim_world), (3, vec![3]));
        assert_eq!(choose_player(&mut w, 8, false, sim_world), (2, vec![2]));
        assert_eq!(choose_player(&mut w, 10, false, sim_world), (-1, vec![]));
        // a negative choice is "player n - 6" as the original computes it
        assert_eq!(choose_player(&mut w, -1, false, sim_world), (-7, vec![-7]));
        assert!(w.draws.is_empty());
    }

    #[test]
    fn player_values_read_the_original_fields() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        for (r, v) in [(2, 10), (3, 20), (4, 30), (5, 40), (6, 50)] {
            w.values.insert(ScenarioRead::Resource(1, r), v);
        }
        assert_eq!(player_value(&mut w, 1, 1, sim_world), 150);
        assert_eq!(player_value(&mut w, 1, 2, sim_world), 30);
        assert_eq!(player_value(&mut w, 1, 3, sim_world), 40);
        assert_eq!(player_value(&mut w, 1, 4, sim_world), 20);
        assert_eq!(player_value(&mut w, 1, 5, sim_world), 10);
        assert_eq!(player_value(&mut w, 1, 6, sim_world), 50);
        w.draws = vec![5];
        assert_eq!(player_value(&mut w, 1, 0, sim_world), 10);
        // no player: no draw
        assert_eq!(player_value(&mut w, 3, 0, sim_world), 0);
        w.values.insert(ScenarioRead::ComputerDifficulty(2), 2);
        w.values.insert(ScenarioRead::ComputerDifficulty(1), -1);
        assert_eq!(player_value(&mut w, 2, 10, sim_world), 2);
        assert_eq!(player_value(&mut w, 1, 10, sim_world), 0);
        w.values.insert(ScenarioRead::Tribute(1, 7), 77);
        assert_eq!(player_value(&mut w, 1, 26, sim_world), 77);
        w.values.insert(ScenarioRead::Variable(1, 9), 99);
        assert_eq!(player_value(&mut w, 1, 20, sim_world), 99);
        w.values.insert(ScenarioRead::Statistic(1, 30), 5);
        assert_eq!(player_value(&mut w, 1, 60, sim_world), 5);
        w.values.insert(ScenarioRead::MiningLimit(1), 12);
        assert_eq!(player_value(&mut w, 1, 61, sim_world), 12);
        assert_eq!(player_value(&mut w, 1, 62, sim_world), 0);
        // the sum wraps as the C++ longs do
        w.values.insert(ScenarioRead::Resource(2, 6), -1);
        assert_eq!(player_value(&mut w, 2, 1, sim_world), u32::MAX);
    }

    fn condition(kind: u32) -> EeScenarioCondition {
        EeScenarioCondition { kind, player: 9, other_player: 8, op: 2, ..EeScenarioCondition::default() }
    }

    #[test]
    fn attribute_conditions_compare_against_the_amount_or_other_players() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.values.insert(ScenarioRead::Resource(3, 4), 30);
        w.exists[3] = true;
        let mut c = condition(EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE);
        c.player = 9; // player 3
        c.attribute = 2;
        c.amount = 30;
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        c.amount = 31;
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        // against player 2's stone, every other of a group (all computers: 2 and 3)
        c.uses_player_attribute = true;
        c.other_player = 4;
        c.other_attribute = 2;
        c.op = 4; // >
        w.values.insert(ScenarioRead::Resource(2, 4), 20);
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        w.values.insert(ScenarioRead::Resource(2, 4), 40);
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
    }

    #[test]
    fn group_conditions_need_any_player_and_a_random_one_every_player() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.exists[3] = true;
        let mut c = condition(EE_SCENARIO_CONDITION_PLAYER_DIPLOMACY);
        c.player = 4; // every computer: a group (the choice -1), so any of them
        c.other_player = 7; // player 1
        c.diplomacy = 1;
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        w.values.insert(ScenarioRead::Enemy(3, 1), 1);
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        // a random player with nature, not single: one chosen, so every listed player must hold
        c.player = 5;
        w.draws = vec![3];
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        for p in 0..3 {
            w.values.insert(ScenarioRead::Enemy(p, 1), 1);
        }
        w.draws = vec![1];
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        assert!(w.draws.is_empty());
    }

    #[test]
    fn technology_conditions_take_epochs_then_nodes() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let mut c = condition(EE_SCENARIO_CONDITION_PLAYER_TECHNOLOGY);
        c.player = 7;
        c.technology = 4;
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        c.technology = 5;
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        c.technology = 100;
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        w.available = true;
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
    }

    #[test]
    fn technology_groups_short_circuit_and_random_choices_visit_every_slot() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let mut c = condition(EE_SCENARIO_CONDITION_PLAYER_TECHNOLOGY);
        c.technology = 4;
        c.player = 3;
        w.human[2] = true;
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        c.player = 6;
        w.draws = vec![1];
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        assert!(w.draws.is_empty());
        for (any, expected) in [(true, 1), (false, 3)] {
            let mut checked = 0;
            let outcomes = [true, false, true].into_iter().inspect(|_| checked += 1);
            assert_eq!(technology_matches(outcomes, any), any);
            assert_eq!(checked, expected);
        }
        assert!(!technology_matches(std::iter::empty(), false));
    }

    #[test]
    fn game_attributes_chain_time_hour_and_difficulty() {
        let mut c = condition(EE_SCENARIO_CONDITION_GAME_ATTRIBUTE);
        assert!(!game_matches(&c, 0., 0., 0));
        c.uses_elapsed_time = true;
        c.min_time = 10;
        c.max_time = 20;
        assert!(game_matches(&c, 15000., 0., 0));
        assert!(!game_matches(&c, 25000., 0., 0));
        c.uses_elapsed_time = false;
        c.uses_hour = true;
        // At day 0.25 the signed hour is -6, so (30 + 6) % 24 is 12.
        c.hour = 12;
        assert!(game_matches(&c, 0., 0.25, 0));
        c.hour = 13;
        assert!(!game_matches(&c, 0., 0.25, 0));
        c.hour = 0;
        c.uses_difficulty = true;
        c.difficulty = 2;
        assert!(game_matches(&c, 0., 0.25, 2));
        assert!(!game_matches(&c, 0., 0.25, 1));
    }

    #[test]
    fn trigger_and_chat_tests_keep_the_records_selected_before_evaluation() {
        let sim_world = &mut crate::World::new();
        use crate::scenario::{
            lists::ScenarioElementKind::{Conditions, Triggers},
            store::{ScenarioLists, ScenarioStore},
        };
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let trigger = store.new_element(Triggers);
        let id = store.new_element(Conditions);
        let mgr = store.manager_mut(manager).unwrap();
        mgr.lists.list_mut(Conditions).push(id);
        mgr.lists.list_mut(Triggers).push(trigger);
        mgr.data.mLastChatText.assign_bytes(b"new MESSAGE");
        store.element_mut(id).unwrap().as_condition_mut().unwrap().mChatText.assign_bytes(b"message");
        let prepare =
            |store: &ScenarioStore, c| Evaluation::prepare(&ScenarioLists::new(store, Some(manager)), id, c, 0., 0);
        let mut w = world();
        let mut c = condition(EE_SCENARIO_CONDITION_TRIGGER_ATTRIBUTE);
        c.trigger = 3;
        assert!(prepare(&store, c).resolve(&mut w, sim_world));
        c.has_trigger_fired = true;
        assert!(!prepare(&store, c).resolve(&mut w, sim_world));
        c.trigger = 0;
        let fields = &mut store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields;
        fields.mHasFired = true;
        fields.mIsOn = false;
        assert!(prepare(&store, c).resolve(&mut w, sim_world));
        c.is_trigger_on = true;
        assert!(!prepare(&store, c).resolve(&mut w, sim_world));
        store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields.mIsOn = true;
        let ready = prepare(&store, c);
        let chat = prepare(&store, condition(EE_SCENARIO_CONDITION_CHAT_CONTAINS));
        store.remove_manager(manager);
        assert!(ready.resolve(&mut w, sim_world));
        assert!(chat.resolve(&mut w, sim_world));
    }
}
