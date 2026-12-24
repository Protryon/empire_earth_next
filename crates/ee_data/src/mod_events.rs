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
    /// () the scenario editor's map tab is made
    EditorMapMade,
    /// () the scenario editor's map tab goes. The mods hear the closed events in the reverse order
    EditorMapClosed,
    /// ()
    EditorElevationMade,
    /// ()
    EditorElevationClosed,
    /// ()
    EditorTerrainMade,
    /// ()
    EditorTerrainClosed,
    /// ()
    EditorUnitsMade,
    /// ()
    EditorUnitsClosed,
    /// () after all its tabs
    EditorMade,
    /// (placing) at each pass of the units tab
    EditorUnitsUpdate,
    /// () the page of the scenario's options
    EditorGamePageMade,
    /// ()
    EditorGamePageLoaded,
    /// ()
    EditorGamePageSaved,
    /// ()
    EditorGamePageClosed,
    /// (x, y, facing)
    EditorRightDrag,
    /// (kind, done) before and after an action of the editor's: [`EditorAction`]
    EditorAction,
    /// (unit class, palette, owner, listed) -> listed
    EditorUnitListed,
    /// (kind, size, create) -> create
    EditorCreateMap,
    /// (unit class, player, x, y, can place) -> can place
    EditorCanPlace,
    /// (x, y, height, slope, cliff, paint) -> paint
    EditorPaintTile,
}

impl ViewEvent {
    pub const ALL: [ViewEvent; 30] = [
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
        ViewEvent::EditorMapMade,
        ViewEvent::EditorMapClosed,
        ViewEvent::EditorElevationMade,
        ViewEvent::EditorElevationClosed,
        ViewEvent::EditorTerrainMade,
        ViewEvent::EditorTerrainClosed,
        ViewEvent::EditorUnitsMade,
        ViewEvent::EditorUnitsClosed,
        ViewEvent::EditorMade,
        ViewEvent::EditorUnitsUpdate,
        ViewEvent::EditorGamePageMade,
        ViewEvent::EditorGamePageLoaded,
        ViewEvent::EditorGamePageSaved,
        ViewEvent::EditorGamePageClosed,
        ViewEvent::EditorRightDrag,
        ViewEvent::EditorAction,
        ViewEvent::EditorUnitListed,
        ViewEvent::EditorCreateMap,
        ViewEvent::EditorCanPlace,
        ViewEvent::EditorPaintTile,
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
            ViewEvent::EditorMapMade => "editor_map_made",
            ViewEvent::EditorMapClosed => "editor_map_closed",
            ViewEvent::EditorElevationMade => "editor_elevation_made",
            ViewEvent::EditorElevationClosed => "editor_elevation_closed",
            ViewEvent::EditorTerrainMade => "editor_terrain_made",
            ViewEvent::EditorTerrainClosed => "editor_terrain_closed",
            ViewEvent::EditorUnitsMade => "editor_units_made",
            ViewEvent::EditorUnitsClosed => "editor_units_closed",
            ViewEvent::EditorMade => "editor_made",
            ViewEvent::EditorUnitsUpdate => "editor_units_update",
            ViewEvent::EditorGamePageMade => "editor_game_page_made",
            ViewEvent::EditorGamePageLoaded => "editor_game_page_loaded",
            ViewEvent::EditorGamePageSaved => "editor_game_page_saved",
            ViewEvent::EditorGamePageClosed => "editor_game_page_closed",
            ViewEvent::EditorRightDrag => "editor_right_drag",
            ViewEvent::EditorAction => "editor_action",
            ViewEvent::EditorUnitListed => "editor_unit_listed",
            ViewEvent::EditorCreateMap => "editor_create_map",
            ViewEvent::EditorCanPlace => "editor_can_place",
            ViewEvent::EditorPaintTile => "editor_paint_tile",
        }
    }

    pub fn find(name: &str) -> Option<ViewEvent> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }
}

/// The kinds of the scenario editor's actions (`editor_action`), by the numbers that `ee.editor_actions` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EditorAction {
    /// Any other: the players' options, a text, the technologies
    Other,
    PlaceUnit,
    PlaceWall,
    PlaceGate,
    DeleteUnits,
    MoveUnits,
    RotateUnits,
    PaintArea,
    PaintElevation,
    PaintMountains,
    PaintTerrain,
    CreateBlankMap,
    CreateRandomMap,
    /// This game's editor undoes nothing: it never comes
    Undo,
    /// As `Undo`
    Redo,
    /// A save or a load by a quick key
    QuickSaveLoad,
    QuickSave,
    Save,
    Test,
    Exit,
    /// `ee.ui.editor_place`
    PlaceUnitsAt,
}

impl EditorAction {
    pub const ALL: [EditorAction; 21] = [
        EditorAction::Other,
        EditorAction::PlaceUnit,
        EditorAction::PlaceWall,
        EditorAction::PlaceGate,
        EditorAction::DeleteUnits,
        EditorAction::MoveUnits,
        EditorAction::RotateUnits,
        EditorAction::PaintArea,
        EditorAction::PaintElevation,
        EditorAction::PaintMountains,
        EditorAction::PaintTerrain,
        EditorAction::CreateBlankMap,
        EditorAction::CreateRandomMap,
        EditorAction::Undo,
        EditorAction::Redo,
        EditorAction::QuickSaveLoad,
        EditorAction::QuickSave,
        EditorAction::Save,
        EditorAction::Test,
        EditorAction::Exit,
        EditorAction::PlaceUnitsAt,
    ];

    pub fn name(self) -> &'static str {
        match self {
            EditorAction::Other => "other",
            EditorAction::PlaceUnit => "place_unit",
            EditorAction::PlaceWall => "place_wall",
            EditorAction::PlaceGate => "place_gate",
            EditorAction::DeleteUnits => "delete_units",
            EditorAction::MoveUnits => "move_units",
            EditorAction::RotateUnits => "rotate_units",
            EditorAction::PaintArea => "paint_area",
            EditorAction::PaintElevation => "paint_elevation",
            EditorAction::PaintMountains => "paint_mountains",
            EditorAction::PaintTerrain => "paint_terrain",
            EditorAction::CreateBlankMap => "create_blank_map",
            EditorAction::CreateRandomMap => "create_random_map",
            EditorAction::Undo => "undo",
            EditorAction::Redo => "redo",
            EditorAction::QuickSaveLoad => "quick_save_load",
            EditorAction::QuickSave => "quick_save",
            EditorAction::Save => "save",
            EditorAction::Test => "test",
            EditorAction::Exit => "exit",
            EditorAction::PlaceUnitsAt => "place_units_at",
        }
    }
}

/// The events of [`ViewEvent`] that some handler hears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewSet(u32);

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
        for (number, action) in EditorAction::ALL.into_iter().enumerate() {
            assert_eq!(action as usize, number);
        }
    }
}
