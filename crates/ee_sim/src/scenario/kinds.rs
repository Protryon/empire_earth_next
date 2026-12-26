//! What the conditions and effects of a trigger do. The records keep the number of the file, also one no version
//! of the game knew (a save writes it back unchanged); everything that acts on a record reads its kind from here.

use crate::game_ids::{ArmorKind, ResourceType};
use crate::ids::CalamityId;
use crate::scenario::fields::{EeScenarioConditionFields, EeScenarioEffectFields};
use crate::units::player_stats::Statistic;

/// A closed set stored as a number from 0 up in the order of its names.
macro_rules! stored {
    ($(#[$doc:meta])* $name:ident { $($(#[$variant_doc:meta])* $variant:ident,)+ }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$variant_doc])* $variant,)+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The kind stored as `code`, none for a number past the last kind.
            pub fn from_code(code: u32) -> Option<Self> {
                Self::ALL.get(code as usize).copied()
            }

            pub const fn code(self) -> u32 {
                self as u32
            }
        }

        /// The number 0 of a new record.
        impl Default for $name {
            fn default() -> Self {
                Self::ALL[0]
            }
        }
    };
}

stored! {
    /// The type of a condition.
    ConditionKind {
        AlwaysTrue,
        Object,
        PlayerAttribute,
        PlayerTechnology,
        TriggerAttribute,
        PlayerDiplomacy,
        GameAttribute,
        ChatContains,
    }
}

stored! {
    /// How a condition compares a value with its target.
    Comparison {
        Less,
        LessOrEqual,
        Equal,
        GreaterOrEqual,
        Greater,
    }
}

stored! {
    /// The type of an effect: which of its actions counts.
    EffectKind {
        None,
        Object,
        Player,
        Trigger,
        Media,
        Game,
        Computer,
    }
}

stored! {
    ObjectAction {
        Create,
        Freeze,
        Unfreeze,
        Kill,
        Remove,
        TaskObject,
        TaskArea,
        Stance,
        UnitAttribute,
        Owner,
        ClassName,
        Face,
        ClassAttribute,
    }
}

stored! {
    PlayerAction {
        Victory,
        ScriptCamera,
        Defeat,
        Diplomacy,
        SetAttribute,
        ModifyTechTree,
        AwardCivPoints,
        FadeIn,
        FadeOut,
        VisibilityOn,
        VisibilityOff,
        MiniMapFlare,
    }
}

stored! {
    /// What an effect changes in a trigger.
    TriggerState {
        On,
        Off,
        Fired,
        NotFired,
    }
}

stored! {
    MediaKind {
        PlaySound,
        ChangeText,
        SendDialogue,
        SendChat,
    }
}

stored! {
    GameAction {
        DaylightHour,
        DayNightCycle,
        Calamity,
        GraphicEffect,
        StartCinematic,
        EndCinematic,
        AmbientWeather,
    }
}

stored! {
    /// What an effect asks of a computer player.
    ComputerAction {
        MilitaryTarget,
        MilitaryGroup,
        BuildObject,
        /// Offered by the editor; the game does nothing for it.
        MaintainObject,
        Toggle,
        Variable,
        FavoriteUnits,
    }
}

stored! {
    AiToggle {
        Active,
        Cheating,
        Attack,
        Defense,
        Building,
        Exploration,
        IgnoreOthers,
        Gathering,
    }
}

/// How an entry of a trigger is joined to the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    #[default]
    End,
    And,
    Or,
    /// A number without a meaning: the chain goes on to the next entry whatever this one gives.
    Other(i32),
}

impl Join {
    pub fn from_code(code: i32) -> Self {
        match code {
            0 => Self::End,
            1 => Self::And,
            2 => Self::Or,
            _ => Self::Other(code),
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Self::End => 0,
            Self::And => 1,
            Self::Or => 2,
            Self::Other(code) => code,
        }
    }
}

/// What the units of an object do about others from now on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Explore,
    Idle,
    Locked,
    Unlocked,
    TownPatrol,
    /// The behaviour at this index of the list the unit panel offers.
    Behavior(usize),
}

impl Stance {
    const FIRST_BEHAVIOR: u32 = 5;
    const LAST_BEHAVIOR: u32 = 10;

    pub fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Explore,
            1 => Self::Idle,
            2 => Self::Locked,
            3 => Self::Unlocked,
            4 => Self::TownPatrol,
            Self::FIRST_BEHAVIOR..=Self::LAST_BEHAVIOR => Self::Behavior((code - Self::FIRST_BEHAVIOR) as usize),
            _ => return None,
        })
    }
}

/// What the units of an object are sent to do at an object or an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskAction {
    Normal,
    Patrol,
    AttackMove,
    Load,
    Unload,
    Garrison,
    /// The empty first line of the calamities: the units may still gather and heal, but go nowhere.
    NoCalamity,
    /// Cast this calamity.
    Calamity(CalamityId),
}

impl TaskAction {
    const NO_CALAMITY: u32 = 6;

    pub fn from_code(code: u32) -> Self {
        match code {
            0 => Self::Normal,
            1 => Self::Patrol,
            2 => Self::AttackMove,
            3 => Self::Load,
            4 => Self::Unload,
            5 => Self::Garrison,
            Self::NO_CALAMITY => Self::NoCalamity,
            // a number past every table names none
            _ => CalamityId::from_record((code - Self::NO_CALAMITY) as i32).map_or(Self::NoCalamity, Self::Calamity),
        }
    }

    pub fn code(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::Patrol => 1,
            Self::AttackMove => 2,
            Self::Load => 3,
            Self::Unload => 4,
            Self::Garrison => 5,
            Self::NoCalamity => Self::NO_CALAMITY,
            Self::Calamity(id) => Self::NO_CALAMITY + u32::from(id.raw()),
        }
    }
}

/// An effect's type with the action that counts for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectAction {
    Object(ObjectAction),
    Player(PlayerAction),
    Trigger(TriggerState),
    Media(MediaKind),
    Game(GameAction),
    Computer(ComputerAction),
}

impl EeScenarioEffectFields {
    /// What the effect does: nothing for the type None and for numbers without a meaning.
    pub fn action(&self) -> Option<EffectAction> {
        match EffectKind::from_code(self.kind)? {
            EffectKind::None => None,
            EffectKind::Object => ObjectAction::from_code(self.object_action).map(EffectAction::Object),
            EffectKind::Player => PlayerAction::from_code(self.player_action).map(EffectAction::Player),
            EffectKind::Trigger => TriggerState::from_code(self.trigger_state).map(EffectAction::Trigger),
            EffectKind::Media => MediaKind::from_code(self.media_action).map(EffectAction::Media),
            EffectKind::Game => GameAction::from_code(self.game_action).map(EffectAction::Game),
            EffectKind::Computer => ComputerAction::from_code(self.ai_action).map(EffectAction::Computer),
        }
    }

    /// The stored number of the action that counts for the effect's type.
    pub fn action_code(&self) -> u32 {
        match EffectKind::from_code(self.kind) {
            Some(EffectKind::Object) => self.object_action,
            Some(EffectKind::Player) => self.player_action,
            Some(EffectKind::Trigger) => self.trigger_state,
            Some(EffectKind::Media) => self.media_action,
            Some(EffectKind::Game) => self.game_action,
            Some(EffectKind::Computer) => self.ai_action,
            Some(EffectKind::None) | None => 0,
        }
    }

    pub fn is(&self, kind: EffectKind) -> bool {
        self.kind == kind.code()
    }

    /// Make this an effect that does `action`.
    pub fn set_action(&mut self, action: EffectAction) {
        let (kind, field, code) = match action {
            EffectAction::Object(a) => (EffectKind::Object, &mut self.object_action, a.code()),
            EffectAction::Player(a) => (EffectKind::Player, &mut self.player_action, a.code()),
            EffectAction::Trigger(a) => (EffectKind::Trigger, &mut self.trigger_state, a.code()),
            EffectAction::Media(a) => (EffectKind::Media, &mut self.media_action, a.code()),
            EffectAction::Game(a) => (EffectKind::Game, &mut self.game_action, a.code()),
            EffectAction::Computer(a) => (EffectKind::Computer, &mut self.ai_action, a.code()),
        };
        *field = code;
        self.kind = kind.code();
    }

    pub fn task(&self) -> TaskAction {
        TaskAction::from_code(self.task_action)
    }

    pub fn stance(&self) -> Option<Stance> {
        Stance::from_code(self.stance)
    }
}

impl EeScenarioConditionFields {
    pub fn is(&self, kind: ConditionKind) -> bool {
        self.kind == kind.code()
    }
}

/// The resources in the order of the editor's lists, where they have the numbers 2 to 6.
const RESOURCES: [ResourceType; 5] =
    [ResourceType::STONE, ResourceType::GOLD, ResourceType::WOOD, ResourceType::FOOD, ResourceType::IRON];

/// What a condition reads of one unit or an effect changes, numbered as in the editor's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitAttribute {
    HitPoints,
    /// The amount of whatever resource the unit has.
    AnyResource,
    Resource(ResourceType),
    FlightTime,
    Cargo,
    Garrison,
    Ammunition,
    AnimationPaused,
    ReloadTime,
    Scale,
    Power,
    RottingTime,
    Built,
    /// One of the unit's three variables.
    Variable(usize),
    /// What its player's upgrades add to its class: the attributes an effect changes for a whole class.
    Bonus(ClassAttribute),
    /// The class's value with the upgrades.
    Total(ClassAttribute),
    TransportCapacity,
    Weight,
    TileSize,
    CruiseAltitude,
    MinRange,
    EntersAirTransports,
    EntersLandTransports,
    EntersSeaTransports,
    EntersFortresses,
    /// The two last lines of the list.
    Placeholder,
}

/// A value of a class that upgrades change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassAttribute {
    /// One of the six kinds of armor: shock, arrow, pierce, gun, laser, missile.
    Armor(ArmorKind),
    ReloadTime,
    Attack,
    WorkRate,
    FlightTime,
    Leadership,
    MaxObjectsCarried,
    Repair,
    HitPoints,
    CarryAmount,
    Healing,
    Range,
    LineOfSight,
    MaxVelocity,
    Power,
    AnimalAiActive,
    CameraFocus,
}

impl ClassAttribute {
    /// The attribute `index` lines after the first armor.
    fn from_index(index: u32) -> Option<Self> {
        Some(match index {
            0..=5 => Self::Armor(ArmorKind::from_id(index)?),
            6 => Self::ReloadTime,
            7 => Self::Attack,
            8 => Self::WorkRate,
            9 => Self::FlightTime,
            10 => Self::Leadership,
            11 => Self::MaxObjectsCarried,
            12 => Self::Repair,
            13 => Self::HitPoints,
            14 => Self::CarryAmount,
            15 => Self::Healing,
            16 => Self::Range,
            17 => Self::LineOfSight,
            18 => Self::MaxVelocity,
            19 => Self::Power,
            20 => Self::AnimalAiActive,
            21 => Self::CameraFocus,
            _ => return None,
        })
    }
}

impl UnitAttribute {
    pub fn from_number(number: u32) -> Option<Self> {
        Some(match number {
            0 => Self::HitPoints,
            1 => Self::AnyResource,
            2..=6 => Self::Resource(RESOURCES[(number - 2) as usize]),
            7 => Self::FlightTime,
            8 => Self::Cargo,
            9 => Self::Garrison,
            10 => Self::Ammunition,
            11 => Self::AnimationPaused,
            12 => Self::ReloadTime,
            13 => Self::Scale,
            14 => Self::Power,
            15 => Self::RottingTime,
            16 => Self::Built,
            17..=19 => Self::Variable((number - 17) as usize),
            20..=41 => Self::Bonus(ClassAttribute::from_index(number - 20)?),
            // (the list's lines 62 and 63 have no value)
            42..=61 => Self::Total(ClassAttribute::from_index(number - 42)?),
            64 => Self::TransportCapacity,
            65 => Self::Weight,
            66 => Self::TileSize,
            67 => Self::CruiseAltitude,
            68 => Self::MinRange,
            69 => Self::EntersAirTransports,
            70 => Self::EntersLandTransports,
            71 => Self::EntersSeaTransports,
            72 => Self::EntersFortresses,
            73 | 74 => Self::Placeholder,
            _ => return None,
        })
    }

    /// Whether an effect with this number changes classes and not units: any number from the first bonus on, also one
    /// that names nothing.
    pub fn is_of_classes(number: u32) -> bool {
        number >= 20
    }
}

/// How an effect's amount changes a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountMode {
    Increase,
    Decrease,
    Exactly,
}

impl AmountMode {
    /// The number that the effects on units and classes use for [`Self::Exactly`].
    pub const EXACTLY_OF_UNIT: i32 = 2;

    /// From the number of an effect on units or classes: "Increase", "Decrease", "Exactly".
    pub fn of_unit(number: i32) -> Self {
        match number {
            0 => Self::Increase,
            1 => Self::Decrease,
            _ => Self::Exactly,
        }
    }

    /// From the number of an effect on players: "To Exactly", "To Increase By", "To Decrease By".
    pub fn of_player(number: i32) -> Self {
        match number {
            0 => Self::Exactly,
            2 => Self::Decrease,
            _ => Self::Increase,
        }
    }
}

/// What a condition or a text token reads of a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerValue {
    /// One of the resources, drawn anew at each read.
    Random,
    AllResources,
    Resource(ResourceType),
    Population,
    PopulationLimit,
    UnitCount,
    Difficulty,
    /// One of the ten scenario variables.
    Variable(u32),
    /// The tribute sent and received.
    Sent(ResourceType),
    Received(ResourceType),
    /// A line of the statistics, from 1 on.
    Statistic(Statistic),
    MiningLimit,
}

impl PlayerValue {
    /// The numbers of the five resources.
    pub const RESOURCES: std::ops::RangeInclusive<u32> = 2..=6;

    pub fn from_number(number: u32) -> Option<Self> {
        Some(match number {
            0 => Self::Random,
            1 => Self::AllResources,
            2..=6 => Self::Resource(RESOURCES[(number - 2) as usize]),
            7 => Self::Population,
            8 => Self::PopulationLimit,
            9 => Self::UnitCount,
            10 => Self::Difficulty,
            11..=20 => Self::Variable(number - 11),
            21..=30 => {
                let resource = ResourceType::STOCKED[(number - 21) as usize / 2];
                if number % 2 == 1 {
                    Self::Sent(resource)
                } else {
                    Self::Received(resource)
                }
            }
            31..=60 => Self::Statistic(Statistic::ALL[(number - 30) as usize]),
            61 => Self::MiningLimit,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scenario_addresses_series_one_through_thirty() {
        for number in 31..=60 {
            let Some(PlayerValue::Statistic(series)) = PlayerValue::from_number(number) else {
                panic!("missing scenario statistic {number}");
            };
            assert_eq!(series.index(), number as usize - 30);
        }
        assert!(matches!(PlayerValue::from_number(30), Some(PlayerValue::Received(ResourceType::IRON))));
        assert!(matches!(PlayerValue::from_number(61), Some(PlayerValue::MiningLimit)));
    }

    /// The files' numbers: a new name in the middle of a list would change what every saved scenario does.
    #[test]
    fn stored_numbers() {
        assert_eq!(ConditionKind::ChatContains.code(), 7);
        assert_eq!(Comparison::Greater.code(), 4);
        assert_eq!(EffectKind::Computer.code(), 6);
        assert_eq!((ObjectAction::Stance.code(), ObjectAction::ClassAttribute.code()), (7, 12));
        assert_eq!((PlayerAction::ModifyTechTree.code(), PlayerAction::MiniMapFlare.code()), (5, 11));
        assert_eq!(TriggerState::NotFired.code(), 3);
        assert_eq!(MediaKind::SendChat.code(), 3);
        assert_eq!((GameAction::Calamity.code(), GameAction::AmbientWeather.code()), (2, 6));
        assert_eq!((ComputerAction::Toggle.code(), ComputerAction::FavoriteUnits.code()), (4, 6));
        assert_eq!(AiToggle::Gathering.code(), 7);
        for (code, join) in [(0, Join::End), (1, Join::And), (2, Join::Or), (3, Join::Other(3)), (-2, Join::Other(-2))]
        {
            assert_eq!((join.code(), Join::from_code(code)), (code, join));
        }
        for code in 0..9 {
            assert_eq!(TaskAction::from_code(code).code(), code);
        }
        assert_eq!(TaskAction::from_code(u32::MAX), TaskAction::NoCalamity);
        assert_eq!(TaskAction::from_code(9), TaskAction::Calamity(CalamityId::new(3)));
        assert_eq!((Stance::from_code(4), Stance::from_code(5)), (Some(Stance::TownPatrol), Some(Stance::Behavior(0))));
        assert_eq!((Stance::from_code(10), Stance::from_code(11)), (Some(Stance::Behavior(5)), None));
    }

    #[test]
    fn unit_attributes_and_modes_by_number() {
        use ClassAttribute as C;
        use UnitAttribute as U;
        let of = |number| U::from_number(number);
        assert_eq!(of(0), Some(U::HitPoints));
        assert_eq!(
            [2, 3, 4, 5, 6].map(of),
            [4, 5, 3, 2, 6].map(|kind| RESOURCES.into_iter().find(|&r| r.raw() == kind).map(U::Resource))
        );
        assert_eq!([12, 16, 17, 19].map(of), [U::ReloadTime, U::Built, U::Variable(0), U::Variable(2)].map(Some));
        assert_eq!(
            [20, 25, 26, 36, 41].map(of),
            [C::Armor(ArmorKind::Shock), C::Armor(ArmorKind::Missile), C::ReloadTime, C::Range, C::CameraFocus]
                .map(|a| Some(U::Bonus(a)))
        );
        assert_eq!(
            [42, 48, 61].map(of),
            [C::Armor(ArmorKind::Shock), C::ReloadTime, C::Power].map(|a| Some(U::Total(a)))
        );
        assert_eq!([64, 72, 74].map(of), [U::TransportCapacity, U::EntersFortresses, U::Placeholder].map(Some));
        assert_eq!([62, 63, 75, u32::MAX].map(of), [None; 4]);
        assert_eq!([19, 20, u32::MAX].map(U::is_of_classes), [false, true, true]);
        assert_eq!([0, 1, 2, 3].map(AmountMode::of_unit), {
            use AmountMode::*;
            [Increase, Decrease, Exactly, Exactly]
        });
        assert_eq!([0, 1, 2, 3].map(AmountMode::of_player), {
            use AmountMode::*;
            [Exactly, Increase, Decrease, Increase]
        });
    }

    #[test]
    fn an_action_belongs_to_its_type() {
        let mut e = EeScenarioEffectFields { object_action: 9, player_action: 5, ..Default::default() };
        assert_eq!((e.action(), e.action_code()), (None, 0));
        e.kind = EffectKind::Object.code();
        assert_eq!((e.action(), e.action_code()), (Some(EffectAction::Object(ObjectAction::Owner)), 9));
        e.set_action(EffectAction::Player(PlayerAction::Defeat));
        assert_eq!((e.kind, e.player_action, e.object_action), (2, 2, 9));
        e.player_action = 12;
        assert_eq!((e.action(), e.action_code()), (None, 12), "a number past the last action does nothing");
        e.kind = 7;
        assert_eq!((e.action(), e.action_code()), (None, 0));
    }
}
