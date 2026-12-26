//! Database command numbers and the resources shown by both HUDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Food = 2,
    Wood = 3,
    Stone = 4,
    Gold = 5,
    Iron = 6,
}

impl Resource {
    /// In the order of the HUD's labels and of a player's amounts.
    pub const ALL: [Self; 5] = [Self::Food, Self::Wood, Self::Stone, Self::Gold, Self::Iron];

    /// Its place in [`Self::ALL`].
    pub const fn index(self) -> usize {
        self as usize - Self::Food as usize
    }
}

/// A market trade: 100 of a resource bought or sold for gold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    pub resource: Resource,
    pub sell: bool,
}

/// The market's trades in the order of its buttons: food, wood, stone and iron bought, then sold.
pub const TRADES: [Trade; 8] = {
    const fn trade(resource: Resource, sell: bool) -> Trade {
        Trade { resource, sell }
    }
    [
        trade(Resource::Food, false),
        trade(Resource::Wood, false),
        trade(Resource::Stone, false),
        trade(Resource::Iron, false),
        trade(Resource::Food, true),
        trade(Resource::Wood, true),
        trade(Resource::Stone, true),
        trade(Resource::Iron, true),
    ]
};

impl Trade {
    /// The resource and the amount it takes: 100 of the resource to sell, or a purchase's price in gold.
    pub fn needs(self, price: i64) -> (Resource, i64) {
        if self.sell {
            (self.resource, 100)
        } else {
            (Resource::Gold, price)
        }
    }
}

/// What a command button does. The database gives a unit's commands as button numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    SecondPage,
    FirstPage,
    Unload,
    Stop,
    TimedAtomicBomberRally,
    AttackGround,
    Rally,
    FighterRally,
    BomberRally,
    AtomicBomberRally,
    TimedRally,
    TimedFighterRally,
    TimedBomberRally,
    Patrol,
    ReplantFarms,
    /// A priest's conversion.
    Convert,
    ClearAirport,
    Explore,
    Garrison,
    Lock,
    Unlock,
    Repair,
    SelfDestruct,
    /// The panel of unit behaviors, and that of formations.
    Behaviors,
    Formations,
    Disband,
    Heal,
    /// A cyber's conversion.
    Assimilate,
    Pack,
    Unpack,
    ParatrooperRally,
    Fanaticism,
    DisableJustInTime,
    EnableJustInTime,
    Trade(Trade),
    /// A button without an action: it shows its icon and its help.
    Other(u32),
}

/// Each command's button, but for the trades'.
const BUTTONS: [(u32, Command); 34] = [
    (0, Command::SecondPage),
    (1, Command::FirstPage),
    (2, Command::Unload),
    (3, Command::Stop),
    (5, Command::TimedAtomicBomberRally),
    (6, Command::AttackGround),
    (7, Command::Rally),
    (9, Command::FighterRally),
    (10, Command::BomberRally),
    (12, Command::AtomicBomberRally),
    (13, Command::TimedRally),
    (14, Command::TimedFighterRally),
    (15, Command::TimedBomberRally),
    (18, Command::Patrol),
    (19, Command::ReplantFarms),
    (20, Command::Convert),
    (22, Command::ClearAirport),
    (23, Command::Explore),
    (24, Command::Garrison),
    (25, Command::Lock),
    (26, Command::Unlock),
    (27, Command::Repair),
    (28, Command::SelfDestruct),
    (29, Command::Behaviors),
    (30, Command::Formations),
    (31, Command::Disband),
    (34, Command::Heal),
    (35, Command::Assimilate),
    (36, Command::Pack),
    (37, Command::Unpack),
    (38, Command::ParatrooperRally),
    (40, Command::Fanaticism),
    (41, Command::DisableJustInTime),
    (42, Command::EnableJustInTime),
];
/// The first market trade's button; the others follow in the order of [`TRADES`].
const FIRST_TRADE: u32 = 1500;

/// The airport queue stores these command numbers. The attack preview
/// derives its damage column from the same command as the eventual send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirportCommand {
    Fighter = 8,
    Bomber = 9,
    AtomicBomber = 10,
    TimedAtomicBomber = 12,
    TimedBomber = 13,
    TimedFighter = 14,
    TimedRally = 15,
    Paratrooper = 20,
}

impl AirportCommand {
    pub fn damage_column(self) -> Option<i64> {
        match self {
            Self::TimedRally => None,
            Self::Fighter | Self::TimedFighter => Some(0xc),
            Self::Bomber | Self::AtomicBomber | Self::TimedAtomicBomber | Self::TimedBomber | Self::Paratrooper => {
                Some(0)
            }
        }
    }
}

impl AirportCommand {
    pub fn from_button(command: Command) -> Option<Self> {
        Some(match command {
            Command::FighterRally => Self::Fighter,
            Command::BomberRally => Self::Bomber,
            Command::AtomicBomberRally => Self::AtomicBomber,
            Command::TimedAtomicBomberRally => Self::TimedAtomicBomber,
            Command::TimedBomberRally => Self::TimedBomber,
            Command::TimedFighterRally => Self::TimedFighter,
            Command::TimedRally => Self::TimedRally,
            Command::ParatrooperRally => Self::Paratrooper,
            _ => return None,
        })
    }
}

impl Command {
    /// The command of the database's button `number`.
    pub fn from_button(number: u32) -> Self {
        let trade = number.checked_sub(FIRST_TRADE).and_then(|k| TRADES.get(k as usize));
        if let Some(&trade) = trade {
            return Self::Trade(trade);
        }
        BUTTONS.iter().find(|(button, _)| *button == number).map_or(Self::Other(number), |&(_, command)| command)
    }

    /// The command of a unit class's slot holding `number`; `None` for a free slot.
    pub fn in_slot(number: u32) -> Option<Self> {
        (2..0x32).contains(&number).then(|| Self::from_button(number))
    }

    /// The command's button: its row in the database, its help and its icon.
    pub fn button(self) -> u32 {
        match self {
            Self::Other(number) => number,
            Self::Trade(trade) => FIRST_TRADE + TRADES.iter().position(|t| *t == trade).unwrap_or(0) as u32,
            _ => BUTTONS.iter().find(|(_, command)| *command == self).map_or(0, |&(button, _)| button),
        }
    }
}
