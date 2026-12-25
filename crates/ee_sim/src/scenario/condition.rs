//! A trigger condition's test (`EESMCondition::Evaluate`, `Compare`, `GetPlayerValue`) and the scenario's player
//! choice (`EEScenarioManager::ChoosePlayer`) over the host's reads, in the original's order of reads and draws.

use crate::game_ids::ResourceType;
use crate::ids::PlayerId;
use crate::ids::TechnologyId;
use crate::scenario::ftol;
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
use crate::scenario::kinds::{Comparison, ConditionKind, PlayerValue};

/// `kSMConditionGameAttribute`'s time of day factor (0x44605c).
const HOURS_PER_DAY: f32 = -24.0;

/// A condition's settings (`EESMCondition`'s plain members).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioCondition {
    /// None for a number without a meaning: such a condition never holds.
    pub kind: Option<ConditionKind>,
    pub op: Option<Comparison>,
    pub difficulty: u32,
    pub diplomacy: u32,
    pub technology: TechnologyId,
    pub amount: u32,
    pub object_index: u32,
    pub subject: PlayerOperand,
    pub other: PlayerOperand,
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
pub fn compare(value: u32, op: Option<Comparison>, target: u32) -> bool {
    match op {
        Some(Comparison::Less) => value < target,
        Some(Comparison::LessOrEqual) => value <= target,
        Some(Comparison::Equal) => value == target,
        Some(Comparison::GreaterOrEqual) => value >= target,
        Some(Comparison::Greater) => value > target,
        None => false,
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

/// The player field of a scenario record. Keep its original bits for
/// capture, even when it names a seat outside the installed roster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerReference(pub u32);

/// One side of a player condition. An unknown attribute still selects
/// players and checks existence. Its value for each existing player is zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerOperand {
    pub player: PlayerReference,
    pub attribute: Option<PlayerValue>,
}

impl PlayerOperand {
    pub fn from_fields(player: u32, attribute: u32) -> Self {
        Self { player: PlayerReference(player), attribute: PlayerValue::from_number(attribute) }
    }
}

impl Default for PlayerOperand {
    fn default() -> Self {
        Self::from_fields(0, 0)
    }
}

/// The caller decides which results it needs. A condition can examine
/// the whole shuffled list. An effect takes the selected targets, and
/// changing ownership only needs the chosen seat.
#[derive(Clone, Copy)]
enum Selection {
    Candidates,
    Targets,
    Owner,
}

/// What a single selection reported, borrowed until its SMCP record is written.
#[derive(Clone, Copy)]
pub struct PlayerCapture<'a> {
    pub reference: PlayerReference,
    pub single: bool,
    pub chosen: Option<PlayerId>,
    pub players: Option<&'a [PlayerId]>,
    pub seed: u32,
}

impl PlayerReference {
    pub fn selector(self) -> PlayerSelector {
        (self.0 as i32).into()
    }

    pub fn candidates<H: Host>(self, host: &mut H, world: &mut crate::World) -> (Option<PlayerId>, Vec<PlayerId>) {
        self.select(host, Selection::Candidates, world)
    }

    pub fn targets<H: Host>(self, host: &mut H, world: &mut crate::World) -> Vec<PlayerId> {
        self.select(host, Selection::Targets, world).1
    }

    pub fn owner<H: Host>(self, host: &mut H, world: &mut crate::World) -> Option<PlayerId> {
        self.select(host, Selection::Owner, world).0
    }

    fn select<H: Host>(
        self,
        host: &mut H,
        selection: Selection,
        world: &mut crate::World,
    ) -> (Option<PlayerId>, Vec<PlayerId>) {
        let seed = host.read(ScenarioRead::CaptureSeed, world);
        let single = !matches!(selection, Selection::Candidates);
        let (chosen, players) = host.select_players(self.selector(), single, world);
        if seed >= 0 {
            let players = (!matches!(selection, Selection::Owner)).then_some(players.as_slice());
            host.players(PlayerCapture { reference: self, single, chosen, players, seed: seed as u32 }, world);
        }
        (chosen, players)
    }
}

/// Decode the wire choice once. Reading candidates and drawing from
/// them must agree about whether nature participates and whether a
/// random choice consumes the simulation stream.
#[derive(Clone, Copy)]
pub enum PlayerSelector {
    Nature,
    Seat(Option<PlayerId>),
    ByController { human: bool, random: bool },
    Random { include_nature: bool },
}

impl From<i32> for PlayerSelector {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Nature,
            1..=4 => Self::ByController { human: matches!(value, 1 | 3), random: value <= 2 },
            5 | 6 => Self::Random { include_nature: value == 5 },
            _ => Self::Seat(usize::try_from(value.wrapping_sub(6)).ok().and_then(PlayerId::from_index)),
        }
    }
}

/// Resolve all roster queries before a random draw can reenter that roster.
pub(super) struct PlayerChoice {
    selector: PlayerSelector,
    count: u32,
    players: Vec<PlayerId>,
}

impl PlayerChoice {
    #[cfg(not(test))]
    pub(super) fn supports_population(
        world: &crate::World,
        reference: PlayerReference,
        rules: crate::units::player_econ::PopulationRules,
    ) -> bool {
        Self::installed_players(world, reference.selector())
            .all(|p| crate::cp::player_game::can_recount(world, p, rules))
    }

    /// All installed candidates, in scenario order, before any random choice.
    #[cfg(not(test))]
    pub(super) fn installed_players(
        world: &crate::World,
        selector: PlayerSelector,
    ) -> impl Iterator<Item = &crate::world::Player> {
        Self::installed_slots(world, selector).into_iter().filter_map(move |slot| world.player(slot))
    }
    #[cfg(not(test))]
    pub(super) fn installed_slots(world: &crate::World, selector: PlayerSelector) -> Vec<PlayerId> {
        Self::installed(world, selector).players
    }

    pub(super) fn installed(world: &crate::World, selector: PlayerSelector) -> Self {
        let count = world.players().last().map_or(0, |(id, _)| u32::from(id.raw()) + 1);
        Self::read(selector, count, |slot, human| {
            world.player(slot).is_some_and(|p| if human { p.is_human() } else { p.is_computer() })
        })
    }
    pub(super) fn read(selector: PlayerSelector, count: u32, mut matches: impl FnMut(PlayerId, bool) -> bool) -> Self {
        let seats = |first: usize| (first..count as usize).filter_map(PlayerId::from_index);
        let players = match selector {
            PlayerSelector::Nature => vec![PlayerId::GAIA],
            PlayerSelector::Seat(slot) => slot.filter(|slot| slot.index() < count as usize).into_iter().collect(),
            PlayerSelector::ByController { human, .. } => seats(1).filter(|&slot| matches(slot, human)).collect(),
            PlayerSelector::Random { include_nature } => seats(usize::from(!include_nature)).collect(),
        };
        Self { selector, count, players }
    }

    /// A fixed seat or roster needs no RNG observer boundary. A controller
    /// shuffle of zero or one entry also leaves the order unchanged.
    pub(super) fn fixed(self) -> Result<Vec<PlayerId>, Self> {
        match self.selector {
            PlayerSelector::Random { .. } => Err(self),
            PlayerSelector::ByController { random: true, .. } if self.players.len() > 1 => Err(self),
            _ => Ok(self.players),
        }
    }

    pub(super) fn resolve(
        self,
        single: bool,
        mut draw: impl FnMut(i32, i32) -> i32,
    ) -> (Option<PlayerId>, Vec<PlayerId>) {
        let Self { selector, count, mut players } = self;
        let result = match selector {
            PlayerSelector::ByController { random: true, .. } if !players.is_empty() => {
                shuffle_with(&mut players, draw);
                players.first().copied()
            }
            PlayerSelector::ByController { .. } => return (None, players),
            PlayerSelector::Random { include_nature } => {
                PlayerId::from_index(draw(i32::from(!include_nature), count.wrapping_sub(1) as i32) as usize)
            }
            PlayerSelector::Nature | PlayerSelector::Seat(_) => return (players.first().copied(), players),
        };
        if single {
            players = result.into_iter().collect();
        }
        (result, players)
    }
}

/// `EESMCondition::GetPlayerValue`: a player's value for a condition (a resource, a random one, population,
/// units, difficulty, a scenario variable, tribute, a statistic, the mining limit); 0 without the player.
pub fn player_value<H: Host>(
    host: &mut H,
    player: PlayerId,
    attribute: Option<PlayerValue>,
    sim_world: &mut crate::World,
) -> u32 {
    if host.read(ScenarioRead::PlayerExists(player), sim_world) == 0 {
        return 0;
    }
    let resource = |sim_world: &mut crate::World, host: &mut H, r: ResourceType| {
        host.read(ScenarioRead::Resource(player, r), sim_world) as i32
    };
    // the tributes of food, wood, stone, gold and iron: sent 0..4, received 5..9
    let tribute = |r: ResourceType, first: i32| ScenarioRead::Tribute(player, first + r.stock_index());
    let read = match attribute {
        None => return 0,
        Some(PlayerValue::Random) => {
            let pick = host.read(ScenarioRead::Random(2, 6), sim_world) as u32;
            return player_value(host, player, PlayerValue::from_number(pick), sim_world);
        }
        Some(PlayerValue::AllResources) => {
            return [ResourceType::IRON, ResourceType::GOLD, ResourceType::STONE, ResourceType::WOOD, ResourceType::FOOD]
                .into_iter()
                .fold(0i32, |sum, r| sum.wrapping_add(resource(sim_world, host, r))) as u32;
        }
        Some(PlayerValue::Resource(r)) => return resource(sim_world, host, r) as u32,
        Some(PlayerValue::Difficulty) => {
            return host.read(ScenarioRead::ComputerDifficulty(player), sim_world).max(0) as u32;
        }
        Some(PlayerValue::Population) => ScenarioRead::Population(player),
        Some(PlayerValue::PopulationLimit) => ScenarioRead::PopulationLimit(player),
        Some(PlayerValue::UnitCount) => ScenarioRead::UnitCount(player),
        Some(PlayerValue::Variable(index)) => ScenarioRead::Variable(player, index as i32),
        Some(PlayerValue::Sent(r)) => tribute(r, 0),
        Some(PlayerValue::Received(r)) => tribute(r, 5),
        Some(PlayerValue::Statistic(index)) => ScenarioRead::Statistic(player, index),
        Some(PlayerValue::MiningLimit) => ScenarioRead::MiningLimit(player),
    };
    host.read(read, sim_world) as u32
}

/// Technology reads can share one world borrow after player choice and
/// its capture have returned. Empty selections always fail, and only a
/// group choice may stop at its first match.
pub(super) trait ConditionHost: Host {
    fn matches_technology(
        &mut self,
        players: &[PlayerId],
        technology: TechnologyId,
        any: bool,
        sim_world: &crate::World,
    ) -> bool;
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
    fn matches_technology(
        &mut self,
        players: &[PlayerId],
        technology: TechnologyId,
        any: bool,
        sim_world: &crate::World,
    ) -> bool {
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
            Some(ConditionKind::AlwaysTrue) => Self::Ready(true),
            Some(ConditionKind::Object) => Self::Object(c.object_index),
            Some(ConditionKind::PlayerAttribute | ConditionKind::PlayerTechnology | ConditionKind::PlayerDiplomacy) => {
                Self::Players(c)
            }
            Some(ConditionKind::TriggerAttribute) => Self::Ready(
                (!c.has_trigger_fired && !c.is_trigger_on)
                    || lists.trigger(c.trigger as usize).is_some_and(|trigger| {
                        let state = &trigger.fields;
                        (!c.has_trigger_fired || state.has_fired) && (!c.is_trigger_on || state.is_on)
                    }),
            ),
            Some(ConditionKind::GameAttribute) => {
                let time = lists.manager().map_or(0., |manager| manager.fields.time);
                Self::Ready(game_matches(&c, time, day, difficulty))
            }
            Some(ConditionKind::ChatContains) => Self::Chat {
                needle: lists
                    .by_id(id)
                    .and_then(|element| element.as_condition())
                    .map_or_else(Vec::new, |condition| condition.chat_text.bytes_vec()),
                message: lists.manager().map_or_else(Vec::new, |manager| manager.data.last_chat_text.bytes_vec()),
            },
            None => Self::Ready(false),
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
        let hour = ftol(day * HOURS_PER_DAY) as u32;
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
        let fixed = |slot: PlayerReference| {
            matches!(
                slot.selector(),
                PlayerSelector::Nature | PlayerSelector::Seat(_) | PlayerSelector::ByController { random: false, .. }
            )
        };
        fixed(self.subject.player)
            && match self.kind {
                Some(ConditionKind::PlayerTechnology) => true,
                Some(ConditionKind::PlayerDiplomacy) => fixed(self.other.player),
                Some(ConditionKind::PlayerAttribute) => {
                    let steady = |attribute| {
                        use PlayerValue::{PopulationLimit, Random};
                        !matches!(attribute, Some(Random | PopulationLimit))
                    };
                    steady(self.subject.attribute)
                        && (!self.uses_player_attribute || (fixed(self.other.player) && steady(self.other.attribute)))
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
    let (chosen, players) = c.subject.player.candidates(host, sim_world);
    let any = chosen.is_none();
    if c.kind == Some(ConditionKind::PlayerTechnology) {
        return !players.is_empty() && host.matches_technology(&players, c.technology, any, sim_world);
    }
    let mut result = false;
    for (i, &p) in players.iter().enumerate() {
        let mut player_result = false;
        if any && result {
            break;
        }
        if c.kind == Some(ConditionKind::PlayerDiplomacy) {
            if host.read(ScenarioRead::PlayerExists(p), sim_world) != 0 {
                let (other_chosen, others) = c.other.player.candidates(host, sim_world);
                let any_other = other_chosen.is_none();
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
        } else if c.kind == Some(ConditionKind::PlayerAttribute) {
            let value = player_value(host, p, c.subject.attribute, sim_world);
            if c.uses_player_attribute {
                let (other_chosen, others) = c.other.player.candidates(host, sim_world);
                let any_other = other_chosen.is_none();
                player_result = false;
                for (j, &q) in others.iter().enumerate() {
                    let other_value = player_value(host, q, c.other.attribute, sim_world);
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
            players: &[PlayerId],
            technology: TechnologyId,
            any: bool,
            _sim_world: &crate::World,
        ) -> bool {
            technology_matches(
                players.iter().map(|&player| {
                    self.exists[player.index()]
                        && player.raw() == 1
                        && (technology == TechnologyId::new(4)
                            || (technology == TechnologyId::new(100) && self.available))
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
                ScenarioRead::PlayerExists(a) => *self.exists.get(a.index()).unwrap_or(&false) as i64,
                ScenarioRead::PlayerHuman(a) => self.human[a.index()] as i64,
                ScenarioRead::PlayerComputer(a) => self.computer[a.index()] as i64,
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

    fn p(slot: u8) -> PlayerId {
        PlayerId::new(slot).unwrap()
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
        let compare = |value, op, target| compare(value, Comparison::from_code(op), target);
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
    fn a_player_reference_preserves_the_requested_list_and_the_original_word() {
        type Draw = (PlayerReference, bool, Option<PlayerId>, Option<Vec<PlayerId>>);
        #[derive(Default)]
        struct Capture(Vec<Draw>);
        impl Host for Capture {
            fn read(&mut self, op: ScenarioRead, _: &mut crate::World) -> i64 {
                match op {
                    ScenarioRead::CaptureSeed => 11,
                    ScenarioRead::NumPlayers => 3,
                    ScenarioRead::PlayerComputer(_) => 1,
                    ScenarioRead::Random(0, 1) => 0,
                    other => panic!("unexpected read {other:?}"),
                }
            }
            fn players(&mut self, record: PlayerCapture<'_>, _: &crate::World) {
                assert_eq!(record.seed, 11);
                self.0.push((record.reference, record.single, record.chosen, record.players.map(<[_]>::to_vec)));
            }
        }
        let mut host = Capture::default();
        let world = &mut crate::World::new();
        let random = PlayerReference(2);
        let missing = PlayerReference(u32::MAX);
        assert_eq!(random.candidates(&mut host, world), (Some(p(2)), vec![p(2), p(1)]));
        assert_eq!(random.targets(&mut host, world), vec![p(2)]);
        assert_eq!(random.owner(&mut host, world), Some(p(2)));
        assert_eq!(missing.candidates(&mut host, world), (None, Vec::new()));
        assert_eq!(
            host.0,
            [
                (random, false, Some(p(2)), Some(vec![p(2), p(1)])),
                (random, true, Some(p(2)), Some(vec![p(2)])),
                (random, true, Some(p(2)), None),
                (missing, false, None, Some(vec![])),
            ]
        );
    }

    #[test]
    fn choose_player_covers_every_kind() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        assert_eq!(w.select_players(PlayerSelector::from(0), false, sim_world), (PlayerId::new(0), vec![p(0)]));
        assert_eq!(w.select_players(PlayerSelector::from(3), false, sim_world), (None, vec![p(1)]));
        assert_eq!(w.select_players(PlayerSelector::from(4), true, sim_world), (None, vec![p(2), p(3)]));
        w.draws = vec![0];
        assert_eq!(w.select_players(PlayerSelector::from(2), false, sim_world), (PlayerId::new(3), vec![p(3), p(2)]));
        w.draws = vec![1];
        assert_eq!(w.select_players(PlayerSelector::from(2), true, sim_world), (PlayerId::new(2), vec![p(2)]));
        // one human: no draw
        let before = w.log.len();
        assert_eq!(w.select_players(PlayerSelector::from(1), true, sim_world), (PlayerId::new(1), vec![p(1)]));
        assert!(!w.log[before..].iter().any(|r| matches!(r, ScenarioRead::Random(_, _))));
        w.draws = vec![2];
        assert_eq!(
            w.select_players(PlayerSelector::from(5), false, sim_world),
            (PlayerId::new(2), vec![p(0), p(1), p(2), p(3)])
        );
        w.draws = vec![3];
        assert_eq!(w.select_players(PlayerSelector::from(6), true, sim_world), (PlayerId::new(3), vec![p(3)]));
        assert_eq!(w.select_players(PlayerSelector::from(8), false, sim_world), (PlayerId::new(2), vec![p(2)]));
        assert_eq!(w.select_players(PlayerSelector::from(10), false, sim_world), (None, vec![]));
        // a choice below 0 names no player
        assert_eq!(w.select_players(PlayerSelector::from(-1), false, sim_world), (None, vec![]));
        assert!(w.draws.is_empty());
    }

    #[test]
    fn player_values_read_the_original_fields() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        for (r, v) in ResourceType::STOCKED.into_iter().zip([10, 20, 30, 40, 50]) {
            w.values.insert(ScenarioRead::Resource(p(1), r), v);
        }
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(1), sim_world), 150);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(2), sim_world), 30);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(3), sim_world), 40);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(4), sim_world), 20);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(5), sim_world), 10);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(6), sim_world), 50);
        w.draws = vec![5];
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(0), sim_world), 10);
        // no player: no draw
        assert_eq!(player_value(&mut w, p(3), PlayerValue::from_number(0), sim_world), 0);
        w.values.insert(ScenarioRead::ComputerDifficulty(p(2)), 2);
        w.values.insert(ScenarioRead::ComputerDifficulty(p(1)), -1);
        assert_eq!(player_value(&mut w, p(2), PlayerValue::from_number(10), sim_world), 2);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(10), sim_world), 0);
        w.values.insert(ScenarioRead::Tribute(p(1), 7), 77);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(26), sim_world), 77);
        w.values.insert(ScenarioRead::Variable(p(1), 9), 99);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(20), sim_world), 99);
        w.values.insert(ScenarioRead::Statistic(p(1), crate::units::player_stats::Statistic::Reserved6), 5);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(60), sim_world), 5);
        // each resource's tribute: sent, then received
        for (kind, tribute) in (21..=30).zip([0, 5, 1, 6, 2, 7, 3, 8, 4, 9]) {
            w.values.insert(ScenarioRead::Tribute(p(1), tribute), 100 + i64::from(tribute));
            assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(kind), sim_world), 100 + tribute as u32);
        }
        w.values.insert(ScenarioRead::MiningLimit(p(1)), 12);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(61), sim_world), 12);
        assert_eq!(player_value(&mut w, p(1), PlayerValue::from_number(62), sim_world), 0);
        // the sum wraps as the C++ longs do
        w.values.insert(ScenarioRead::Resource(p(2), ResourceType::IRON), -1);
        assert_eq!(player_value(&mut w, p(2), PlayerValue::from_number(1), sim_world), u32::MAX);
    }

    fn condition(kind: ConditionKind) -> EeScenarioCondition {
        EeScenarioCondition {
            kind: Some(kind),
            subject: PlayerOperand::from_fields(9, 0),
            other: PlayerOperand::from_fields(8, 0),
            op: Some(Comparison::Equal),
            ..EeScenarioCondition::default()
        }
    }

    #[test]
    fn unknown_attributes_read_zero_and_random_attributes_wait_for_the_player() {
        use crate::scenario::fields::EeScenarioConditionFields;
        let mut fields = EeScenarioConditionFields {
            kind: ConditionKind::PlayerAttribute.code(),
            operator: Comparison::Equal.code(),
            player: 7,
            other_player: 8,
            attribute: u32::MAX,
            other_attribute: 0,
            ..Default::default()
        };
        let mut host = world();
        let world = &mut crate::World::new();
        let unknown = EeScenarioCondition::from(&fields);
        assert_eq!(unknown.subject.attribute, None);
        assert_eq!(unknown.other.attribute, Some(PlayerValue::Random));
        assert!(unknown.fixed_players());
        assert!(evaluate_players(&mut host, &unknown, world));
        assert!(!host.log.contains(&ScenarioRead::Random(2, 6)));
        fields.uses_player_attribute = true;
        let comparison = EeScenarioCondition::from(&fields);
        assert!(!comparison.fixed_players());
        host.draws = vec![2];
        assert!(evaluate_players(&mut host, &comparison, world));
        assert!(host.draws.is_empty());
        assert_eq!(fields.attribute, u32::MAX);
    }

    #[test]
    fn attribute_conditions_compare_against_the_amount_or_other_players() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.values.insert(ScenarioRead::Resource(p(3), ResourceType::STONE), 30);
        w.exists[3] = true;
        let mut c = condition(ConditionKind::PlayerAttribute);
        c.subject.player = PlayerReference(9); // player 3
        c.subject.attribute = PlayerValue::from_number(2);
        c.amount = 30;
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        c.amount = 31;
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        // against player 2's stone, every other of a group (all computers: 2 and 3)
        c.uses_player_attribute = true;
        c.other.player = PlayerReference(4);
        c.other.attribute = PlayerValue::from_number(2);
        c.op = Some(Comparison::Greater);
        w.values.insert(ScenarioRead::Resource(p(2), ResourceType::STONE), 20);
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        w.values.insert(ScenarioRead::Resource(p(2), ResourceType::STONE), 40);
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
    }

    #[test]
    fn group_conditions_need_any_player_and_a_random_one_every_player() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.exists[3] = true;
        let mut c = condition(ConditionKind::PlayerDiplomacy);
        c.subject.player = PlayerReference(4); // every computer: a group (the choice -1), so any of them
        c.other.player = PlayerReference(7); // player 1
        c.diplomacy = 1;
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        w.values.insert(ScenarioRead::Enemy(p(3), p(1)), 1);
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        // a random player with nature, not single: one chosen, so every listed player must hold
        c.subject.player = PlayerReference(5);
        w.draws = vec![3];
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        for slot in 0..3 {
            w.values.insert(ScenarioRead::Enemy(p(slot), p(1)), 1);
        }
        w.draws = vec![1];
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        assert!(w.draws.is_empty());
    }

    #[test]
    fn technology_conditions_take_epochs_then_nodes() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let mut c = condition(ConditionKind::PlayerTechnology);
        c.subject.player = PlayerReference(7);
        c.technology = TechnologyId::new(4);
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        c.technology = TechnologyId::new(5);
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        c.technology = TechnologyId::new(100);
        assert!(!Evaluation::Players(c).resolve(&mut w, sim_world));
        w.available = true;
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
    }

    #[test]
    fn technology_groups_short_circuit_and_random_choices_visit_every_slot() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let mut c = condition(ConditionKind::PlayerTechnology);
        c.technology = TechnologyId::new(4);
        c.subject.player = PlayerReference(3);
        w.human[2] = true;
        assert!(Evaluation::Players(c).resolve(&mut w, sim_world));
        c.subject.player = PlayerReference(6);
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
        let mut c = condition(ConditionKind::GameAttribute);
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
        mgr.data.last_chat_text.assign_bytes(b"new MESSAGE");
        store.element_mut(id).unwrap().as_condition_mut().unwrap().chat_text.assign_bytes(b"message");
        let prepare =
            |store: &ScenarioStore, c| Evaluation::prepare(&ScenarioLists::new(store, Some(manager)), id, c, 0., 0);
        let mut w = world();
        let mut c = condition(ConditionKind::TriggerAttribute);
        c.trigger = 3;
        assert!(prepare(&store, c).resolve(&mut w, sim_world));
        c.has_trigger_fired = true;
        assert!(!prepare(&store, c).resolve(&mut w, sim_world));
        c.trigger = 0;
        let fields = &mut store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().fields;
        fields.has_fired = true;
        fields.is_on = false;
        assert!(prepare(&store, c).resolve(&mut w, sim_world));
        c.is_trigger_on = true;
        assert!(!prepare(&store, c).resolve(&mut w, sim_world));
        store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().fields.is_on = true;
        let ready = prepare(&store, c);
        let chat = prepare(&store, condition(ConditionKind::ChatContains));
        store.remove_manager(manager);
        assert!(ready.resolve(&mut w, sim_world));
        assert!(chat.resolve(&mut w, sim_world));
    }
}
