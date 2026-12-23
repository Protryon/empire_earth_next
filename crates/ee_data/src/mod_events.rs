//! What the simulation tells the running mods' scripts and asks them (`ee.on`, docs/MODS.md "Events"), and the values
//! they keep in a game (`ee.properties`). `ee_sim::mods` announces the events, `ee_mods` calls the scripts' handlers;
//! this is what the two agree on. The names, the arguments and their order are OpenEE64's.

/// An event of the simulation's. The ones with an answer are questions: each handler gets the answer so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum SimEvent {
    /// (unit)
    UnitPlaced,
    /// (unit)
    UnitCompleted,
    /// (unit) before its player's counts change
    UnitRemoved,
    /// (unit, killer or nil)
    UnitKilled,
    /// (unit, attacker or nil, damage) before the hit points go
    UnitDamaged,
    /// (unit, the new unit)
    UnitConverted,
    /// (unit, the action or 0, the new action)
    UnitActionChanging,
    /// (unit, the action)
    UnitActionChanged,
    /// (unit, technology)
    ResearchQueued,
    /// (unit, technology)
    ResearchCancelled,
    /// (player, technology or epoch)
    ResearchCompleted,
    /// (player, epoch)
    EpochAdvanced,
    /// (unit, target or nil)
    ShotFired,
    /// (projectile)
    ProjectileHit,
    /// (container, cargo)
    CargoLoaded,
    /// (container, cargo)
    CargoUnloaded,
    /// ()
    PlayersCreated,
    /// (player)
    CivilizationApplied,
    /// (player) at each tick, before the units move
    PlayerTick,
    /// ()
    GameStarted,
    /// ()
    GameLoaded,
    /// ()
    GameSaving,
    /// ()
    TickEnd,
    /// (unit, target, damage) -> damage
    DamageDealt,
    /// (priest, target, chance) -> chance
    ConversionChance,
    /// (player, technology, resource, cost) -> cost
    TechCost,
    /// (player, technology, unit class, scale, paid) -> paid
    Payment,
    /// (player, technology, unit class, scale, count, one resource, affordable) -> affordable
    CanAfford,
    /// (priest, target, convertible) -> convertible
    CanConvert,
    /// (player, technology, gated) -> gated
    AgeGate,
    /// (unit, command, shown) -> shown
    CommandMarker,
    /// (player, the upgrade's category, true) -> whether the player may have it
    CanBuyCivAttribute,
    /// (limit, step) -> step: before any game, as the set-up screens' list of unit limits is made
    UnitLimitStep,
}

/// A value that crosses between the game and a script.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScriptValue {
    /// A unit that is not there.
    Nil,
    Whole(i64),
    Number(f64),
    YesNo(bool),
}

impl SimEvent {
    pub const ALL: [SimEvent; 33] = [
        SimEvent::UnitPlaced,
        SimEvent::UnitCompleted,
        SimEvent::UnitRemoved,
        SimEvent::UnitKilled,
        SimEvent::UnitDamaged,
        SimEvent::UnitConverted,
        SimEvent::UnitActionChanging,
        SimEvent::UnitActionChanged,
        SimEvent::ResearchQueued,
        SimEvent::ResearchCancelled,
        SimEvent::ResearchCompleted,
        SimEvent::EpochAdvanced,
        SimEvent::ShotFired,
        SimEvent::ProjectileHit,
        SimEvent::CargoLoaded,
        SimEvent::CargoUnloaded,
        SimEvent::PlayersCreated,
        SimEvent::CivilizationApplied,
        SimEvent::PlayerTick,
        SimEvent::GameStarted,
        SimEvent::GameLoaded,
        SimEvent::GameSaving,
        SimEvent::TickEnd,
        SimEvent::DamageDealt,
        SimEvent::ConversionChance,
        SimEvent::TechCost,
        SimEvent::Payment,
        SimEvent::CanAfford,
        SimEvent::CanConvert,
        SimEvent::AgeGate,
        SimEvent::CommandMarker,
        SimEvent::CanBuyCivAttribute,
        SimEvent::UnitLimitStep,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SimEvent::UnitPlaced => "unit_placed",
            SimEvent::UnitCompleted => "unit_completed",
            SimEvent::UnitRemoved => "unit_removed",
            SimEvent::UnitKilled => "unit_killed",
            SimEvent::UnitDamaged => "unit_damaged",
            SimEvent::UnitConverted => "unit_converted",
            SimEvent::UnitActionChanging => "unit_action_changing",
            SimEvent::UnitActionChanged => "unit_action_changed",
            SimEvent::ResearchQueued => "research_queued",
            SimEvent::ResearchCancelled => "research_cancelled",
            SimEvent::ResearchCompleted => "research_completed",
            SimEvent::EpochAdvanced => "epoch_advanced",
            SimEvent::ShotFired => "shot_fired",
            SimEvent::ProjectileHit => "projectile_hit",
            SimEvent::CargoLoaded => "cargo_loaded",
            SimEvent::CargoUnloaded => "cargo_unloaded",
            SimEvent::PlayersCreated => "players_created",
            SimEvent::CivilizationApplied => "civilization_applied",
            SimEvent::PlayerTick => "player_tick",
            SimEvent::GameStarted => "game_started",
            SimEvent::GameLoaded => "game_loaded",
            SimEvent::GameSaving => "game_saving",
            SimEvent::TickEnd => "tick_end",
            SimEvent::DamageDealt => "damage_dealt",
            SimEvent::ConversionChance => "conversion_chance",
            SimEvent::TechCost => "tech_cost",
            SimEvent::Payment => "payment",
            SimEvent::CanAfford => "can_afford",
            SimEvent::CanConvert => "can_convert",
            SimEvent::AgeGate => "age_gate",
            SimEvent::CommandMarker => "command_marker",
            SimEvent::CanBuyCivAttribute => "can_buy_civ_attribute",
            SimEvent::UnitLimitStep => "unit_limit_step",
        }
    }

    pub fn find(name: &str) -> Option<SimEvent> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }

    /// Whether a handler's return is an answer.
    pub fn is_question(self) -> bool {
        self >= SimEvent::DamageDealt
    }

    /// The questions that the interface asks too, for its buttons and its pointer. Their handlers change nothing in
    /// any game: the players would differ by what each looks at.
    pub fn interface_asks(self) -> bool {
        matches!(self, SimEvent::TechCost | SimEvent::CanAfford | SimEvent::CanConvert | SimEvent::AgeGate)
    }
}

/// An event of what this machine shows. Each player's own: nothing of a game follows from it, so that a cosmetic mod
/// answers these too, and their handlers change nothing in a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ViewEvent {
    /// (unit) a unit's buttons are laid out
    CommandButtons,
    /// (milliseconds) since the frame before
    FrameShown,
    /// () a lobby of OpenEE64's asks for a key. This game's asks for none: it never comes
    LobbyKeyNeeded,
    /// (unit, opacity) -> opacity
    UnitOpacity,
    /// (player, target, resource, gatherable) -> gatherable
    CanGather,
    /// (unit, unit class, family, category, card) -> card
    SelectionCard,
    /// (the card's first unit, its units, number) -> number
    SelectionCardNumber,
    /// (unit, technology, queued, being made, number) -> number
    ProductionNumber,
    /// (unit, ends) -> ends
    CameraFollowEnds,
    /// (zoom, mode, pitch) -> pitch
    CameraPitch,
}

impl ViewEvent {
    pub const ALL: [ViewEvent; 10] = [
        ViewEvent::CommandButtons,
        ViewEvent::FrameShown,
        ViewEvent::LobbyKeyNeeded,
        ViewEvent::UnitOpacity,
        ViewEvent::CanGather,
        ViewEvent::SelectionCard,
        ViewEvent::SelectionCardNumber,
        ViewEvent::ProductionNumber,
        ViewEvent::CameraFollowEnds,
        ViewEvent::CameraPitch,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ViewEvent::CommandButtons => "command_buttons",
            ViewEvent::FrameShown => "frame_shown",
            ViewEvent::LobbyKeyNeeded => "lobby_key_needed",
            ViewEvent::UnitOpacity => "unit_opacity",
            ViewEvent::CanGather => "can_gather",
            ViewEvent::SelectionCard => "selection_card",
            ViewEvent::SelectionCardNumber => "selection_card_number",
            ViewEvent::ProductionNumber => "production_number",
            ViewEvent::CameraFollowEnds => "camera_follow_ends",
            ViewEvent::CameraPitch => "camera_pitch",
        }
    }

    pub fn find(name: &str) -> Option<ViewEvent> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }
}

/// The events of [`ViewEvent`] that some handler hears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewSet(u16);

impl ViewSet {
    pub fn insert(&mut self, event: ViewEvent) {
        self.0 |= 1 << event as u8;
    }

    #[inline]
    pub fn has(self, event: ViewEvent) -> bool {
        self.0 & 1 << event as u8 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// The events that some handler hears: one test at each place that announces one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventSet(u64);

impl EventSet {
    pub fn insert(&mut self, event: SimEvent) {
        self.0 |= 1 << event as u32;
    }

    #[inline]
    pub fn has(self, event: SimEvent) -> bool {
        self.0 & 1 << event as u32 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub fn and(self, other: EventSet) -> EventSet {
        EventSet(self.0 | other.0)
    }
}

/// What a property's values belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum PropertyOf {
    /// Each unit, by its id.
    Unit,
    /// Each player, by its number.
    Player,
    Game,
}

impl PropertyOf {
    pub const ALL: [PropertyOf; 3] = [PropertyOf::Unit, PropertyOf::Player, PropertyOf::Game];

    pub fn word(self) -> &'static str {
        match self {
            PropertyOf::Unit => "unit",
            PropertyOf::Player => "player",
            PropertyOf::Game => "game",
        }
    }
}

/// A value that a mod keeps for each unit, for each player or for the game (`ee.properties.unit { charge = 0 }`).
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    /// The mod's id: each mod has its own properties.
    pub owner: String,
    pub of: PropertyOf,
    pub name: String,
    /// The value of what no handler has set. Its type is the property's: never `Nil`.
    pub default: ScriptValue,
}

impl Property {
    /// Whether the property takes a value like this one.
    pub fn takes(&self, value: ScriptValue) -> bool {
        match (self.default, value) {
            (ScriptValue::Whole(_), ScriptValue::Whole(n)) => i32::try_from(n).is_ok(),
            (ScriptValue::Number(_), ScriptValue::Number(n)) => n.is_finite(),
            (ScriptValue::YesNo(_), ScriptValue::YesNo(_)) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_event_has_its_place_and_its_name() {
        let mut set = EventSet::default();
        for (at, event) in SimEvent::ALL.into_iter().enumerate() {
            assert_eq!(event as usize, at);
            assert_eq!(SimEvent::find(event.name()), Some(event));
            assert!(!set.has(event));
            set.insert(event);
            assert!(set.has(event) && (!event.interface_asks() || event.is_question()));
        }
        assert_eq!(SimEvent::ALL.iter().filter(|e| e.is_question()).count(), 10);
        assert_eq!(SimEvent::find("can_gather"), None);
    }

    #[test]
    fn the_events_of_the_screen_have_places_and_names_of_their_own() {
        let mut set = ViewSet::default();
        for (at, event) in ViewEvent::ALL.into_iter().enumerate() {
            assert_eq!(event as usize, at);
            assert_eq!(ViewEvent::find(event.name()), Some(event));
            assert_eq!(SimEvent::find(event.name()), None);
            assert!(!set.has(event));
            set.insert(event);
            assert!(set.has(event));
        }
    }
}
