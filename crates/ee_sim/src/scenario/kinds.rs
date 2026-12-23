//! What the conditions and effects of a trigger do. The records keep the number of the file, also one no version
//! of the game knew (a save writes it back unchanged); everything that acts on a record reads its kind from here.

use crate::game_ids::EEResourceType;
use crate::scenario::fields::{EeScenarioConditionFields, EeScenarioEffectFields};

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
    /// Cast the calamity of this index, from 1.
    Calamity(u32),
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
            _ => Self::Calamity(code - Self::NO_CALAMITY),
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
            Self::Calamity(index) => Self::NO_CALAMITY + index,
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
        match EffectKind::from_code(self.mType)? {
            EffectKind::None => None,
            EffectKind::Object => ObjectAction::from_code(self.mObjectAction).map(EffectAction::Object),
            EffectKind::Player => PlayerAction::from_code(self.mPlayerAction).map(EffectAction::Player),
            EffectKind::Trigger => TriggerState::from_code(self.mTriggerState).map(EffectAction::Trigger),
            EffectKind::Media => MediaKind::from_code(self.mMediaAction).map(EffectAction::Media),
            EffectKind::Game => GameAction::from_code(self.mGameAction).map(EffectAction::Game),
            EffectKind::Computer => ComputerAction::from_code(self.mAIAction).map(EffectAction::Computer),
        }
    }

    /// The stored number of the action that counts for the effect's type.
    pub fn action_code(&self) -> u32 {
        match EffectKind::from_code(self.mType) {
            Some(EffectKind::Object) => self.mObjectAction,
            Some(EffectKind::Player) => self.mPlayerAction,
            Some(EffectKind::Trigger) => self.mTriggerState,
            Some(EffectKind::Media) => self.mMediaAction,
            Some(EffectKind::Game) => self.mGameAction,
            Some(EffectKind::Computer) => self.mAIAction,
            Some(EffectKind::None) | None => 0,
        }
    }

    pub fn is(&self, kind: EffectKind) -> bool {
        self.mType == kind.code()
    }

    /// Make this an effect that does `action`.
    pub fn set_action(&mut self, action: EffectAction) {
        let (kind, field, code) = match action {
            EffectAction::Object(a) => (EffectKind::Object, &mut self.mObjectAction, a.code()),
            EffectAction::Player(a) => (EffectKind::Player, &mut self.mPlayerAction, a.code()),
            EffectAction::Trigger(a) => (EffectKind::Trigger, &mut self.mTriggerState, a.code()),
            EffectAction::Media(a) => (EffectKind::Media, &mut self.mMediaAction, a.code()),
            EffectAction::Game(a) => (EffectKind::Game, &mut self.mGameAction, a.code()),
            EffectAction::Computer(a) => (EffectKind::Computer, &mut self.mAIAction, a.code()),
        };
        *field = code;
        self.mType = kind.code();
    }

    pub fn task(&self) -> TaskAction {
        TaskAction::from_code(self.mTaskAction)
    }

    pub fn stance(&self) -> Option<Stance> {
        Stance::from_code(self.mStance)
    }
}

impl EeScenarioConditionFields {
    pub fn is(&self, kind: ConditionKind) -> bool {
        self.mType == kind.code()
    }
}

/// What a condition or a text token reads of a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerValue {
    /// One of the resources, drawn anew at each read.
    Random,
    AllResources,
    Resource(EEResourceType),
    Population,
    PopulationLimit,
    UnitCount,
    Difficulty,
    /// One of the ten scenario variables.
    Variable(u32),
    /// The tribute sent and received.
    Sent(EEResourceType),
    Received(EEResourceType),
    /// A line of the statistics, from 1 on.
    Statistic(u32),
    MiningLimit,
}

impl PlayerValue {
    pub fn from_number(number: u32) -> Option<Self> {
        use EEResourceType::*;
        const TRIBUTES: [EEResourceType; 5] =
            [kResourceFood, kResourceWood, kResourceStone, kResourceGold, kResourceIron];
        Some(match number {
            0 => Self::Random,
            1 => Self::AllResources,
            2 => Self::Resource(kResourceStone),
            3 => Self::Resource(kResourceGold),
            4 => Self::Resource(kResourceWood),
            5 => Self::Resource(kResourceFood),
            6 => Self::Resource(kResourceIron),
            7 => Self::Population,
            8 => Self::PopulationLimit,
            9 => Self::UnitCount,
            10 => Self::Difficulty,
            11..=20 => Self::Variable(number - 11),
            21..=30 => {
                let resource = TRIBUTES[(number - 21) as usize / 2];
                if number % 2 == 1 {
                    Self::Sent(resource)
                } else {
                    Self::Received(resource)
                }
            }
            31..=60 => Self::Statistic(number - 30),
            61 => Self::MiningLimit,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(TaskAction::from_code(9), TaskAction::Calamity(3));
        assert_eq!((Stance::from_code(4), Stance::from_code(5)), (Some(Stance::TownPatrol), Some(Stance::Behavior(0))));
        assert_eq!((Stance::from_code(10), Stance::from_code(11)), (Some(Stance::Behavior(5)), None));
    }

    #[test]
    fn an_action_belongs_to_its_type() {
        let mut e = EeScenarioEffectFields { mObjectAction: 9, mPlayerAction: 5, ..Default::default() };
        assert_eq!((e.action(), e.action_code()), (None, 0));
        e.mType = EffectKind::Object.code();
        assert_eq!((e.action(), e.action_code()), (Some(EffectAction::Object(ObjectAction::Owner)), 9));
        e.set_action(EffectAction::Player(PlayerAction::Defeat));
        assert_eq!((e.mType, e.mPlayerAction, e.mObjectAction), (2, 2, 9));
        e.mPlayerAction = 12;
        assert_eq!((e.action(), e.action_code()), (None, 12), "a number past the last action does nothing");
        e.mType = 7;
        assert_eq!((e.action(), e.action_code()), (None, 0));
    }
}
