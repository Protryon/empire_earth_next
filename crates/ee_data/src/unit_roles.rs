//! What the rules let a unit do that no column of dbobjects says: its roles. Most hold for one or two units, by their
//! unit types, some for whole categories ([`Role::is_given`]). A mod may give a unit type a list of its own
//! ([`Roles`]), which then says all of it.
//!
//! The names and their order are OpenEE64's (its `ee/EEUnitRoles.h`), whose mods use them.

use std::collections::BTreeMap;
use std::ffi::CStr;

use crate::ids::ClassId;
use crate::known::unit as known;

/// The numbers of dbobjects' categories (`EEUnitCategory`).
mod category {
    pub const AMBIENT: u32 = 0;
    pub const RESOURCE: u32 = 1;
    pub const BUILDING: u32 = 2;
    pub const AIRPLANE: u32 = 3;
    pub const NAVAL: u32 = 4;
    pub const PROJECTILE: u32 = 9;
    pub const SUBMERGED_NAVAL: u32 = 0xa;
    pub const BOMB: u32 = 0xb;
    pub const MISSILE: u32 = 0xc;
    pub const LAND_PRIEST: u32 = 0xd;
    pub const NAVAL_PRIEST: u32 = 0xe;
    pub const HELICOPTER_TRANSPORT: u32 = 0x11;
    pub const NAVAL_TRANSPORT: u32 = 0x12;
    pub const BUILDING19: u32 = 0x13;
    pub const TORPEDO: u32 = 0x14;
    pub const NAVAL_BUILDING: u32 = 0x15;
    pub const NAVAL_CITIZEN: u32 = 0x16;
    pub const MINING_BUILDING: u32 = 0x18;
    pub const GATE: u32 = 0x19;
    pub const HELICOPTER_PRIEST: u32 = 0x1a;
    pub const FORTRESS: u32 = 0x1d;
    pub const BUILDING_PRIEST: u32 = 0x1e;
    pub const SPACESHIP: u32 = 0x1f;
    pub const SPACE_BUILDING: u32 = 0x20;
    pub const SPACE_TRANSPORT: u32 = 0x21;
    pub const PLANET_SPACESHIP: u32 = 0x22;
}

macro_rules! roles {
    ($($(#[$doc:meta])* $role:ident = $name:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Role {
            $($(#[$doc])* $role,)*
        }

        impl Role {
            pub const ALL: &[Role] = &[$(Role::$role),*];

            /// What a script calls it.
            pub fn name(self) -> &'static str {
                match self { $(Role::$role => $name,)* }
            }

            /// [`Role::name`] for Lua.
            pub fn c_name(self) -> &'static CStr {
                const NAMES: &[&CStr] =
                    &[$(match CStr::from_bytes_with_nul(concat!($name, "\0").as_bytes()) {
                        Ok(name) => name,
                        Err(_) => panic!("a role's name"),
                    }),*];
                NAMES[self as usize]
            }
        }
    };
}

roles! {
    /// Citizens work in it, one farm each, and units stand on it.
    Farm = "farm";
    /// It circles where it has nothing to do, and lands at a base.
    Airplane = "airplane";
    Priest = "priest";
    /// A missile that the player sends and may select.
    PlayerMissile = "player_missile";
    /// Its cargo is missiles, with which it attacks.
    StoresMissiles = "stores_missiles";
    /// Its cargo comes out at any place it is sent to.
    UnloadsAnywhere = "unloads_anywhere";
    /// It aims its special attack at its healing's range.
    ActsAtHealRange = "acts_at_heal_range";
    /// A computer player builds it at a shore, where its builder may stand on another area.
    ShoreSite = "shore_site";
    /// Its builders bring food to it, then work on the next farm.
    FoodDropSite = "food_drop_site";
    /// A scenario's favourite land units leave it out.
    NotLandFavorite = "not_land_favorite";
    /// As a projectile, it flies at its top speed, without gravity.
    FliesStraight = "flies_straight";
    /// Units of its player do not move it out of their way.
    NotPushedAside = "not_pushed_aside";
    TravelsBetweenPlanets = "travels_between_planets";
    /// A computer player builds it away from others of its type.
    SpacedFromOwnKind = "spaced_from_own_kind";
    EntersNavyYards = "enters_navy_yards";
    /// It is made with all of its power.
    StartsFullPower = "starts_full_power";
    /// As a destroyed building, it sinks into the ground before it is gone.
    SinksOnDeath = "sinks_on_death";
    /// As a resource, it grows back.
    Regrows = "regrows";
    /// As a bomb, it makes its target blink.
    TintsTarget = "tints_target";
    /// It stays in a group that is sent to attack, though it has no attack.
    CountsAsAttacker = "counts_as_attacker";
    ShowsRangeCircle = "shows_range_circle";
    /// It may convert whom it hits.
    ConvertsByAttack = "converts_by_attack";
    DiesWithoutEffects = "dies_without_effects";
    /// Units on its site stay there as it is built.
    LeavesUnitsInFootprint = "leaves_units_in_footprint";
    /// It makes its special attack only once it faces its target almost exactly.
    SpecialAttackMainGun = "special_attack_main_gun";
    /// It belongs to a planet, as flying units do, from when it is made.
    OrbitsPlanet = "orbits_planet";
    /// A computer player that can build it sends its groups to other planets.
    EnablesSpaceTravel = "enables_space_travel";
    HidesIconUntilBuilt = "hides_icon_until_built";
    /// It explores other continents than its own.
    ExploresAnyContinent = "explores_any_continent";
    /// A computer player makes three where it makes one of others.
    ChosenInThrees = "chosen_in_threes";
}

impl Role {
    pub fn find(name: &str) -> Option<Role> {
        Self::ALL.iter().copied().find(|role| role.name() == name)
    }

    /// Whether a unit type has the role: by the list a mod gave it, else as the game gives it.
    pub fn is_of(self, set: Option<Roles>, unit_type: ClassId, category: u32) -> bool {
        set.map_or_else(|| self.is_given(unit_type, category), |roles| roles.has(self))
    }

    /// Whether the game gives units of the type and category the role.
    pub fn is_given(self, unit_type: ClassId, category: u32) -> bool {
        use self::category as c;
        match self {
            Role::Farm => matches!(unit_type, known::B_FARM | known::B_ROBOTIC_FARM),
            Role::Airplane => matches!(category, c::AIRPLANE | c::PLANET_SPACESHIP),
            Role::Priest => {
                matches!(category, c::LAND_PRIEST | c::NAVAL_PRIEST | c::HELICOPTER_PRIEST | c::BUILDING_PRIEST)
            }
            Role::PlayerMissile | Role::DiesWithoutEffects => unit_type == known::CP_ICBM,
            Role::StoresMissiles => unit_type == known::CP_MISSILE_BASE,
            Role::UnloadsAnywhere => unit_type == known::B_TELEPORTER,
            Role::ActsAtHealRange => unit_type == known::X04_ROMAN_LEGIONNAIRE,
            Role::ShoreSite => {
                matches!(unit_type, known::B_DOCK | known::B_NAVY_YARD) || Role::OrbitsPlanet.is_given(unit_type, 0)
            }
            Role::FoodDropSite => {
                matches!(unit_type, known::B_GRANARY_IMPROVED | known::B_GRANARY | known::B_ROBOTIC_FARM)
            }
            Role::NotLandFavorite => matches!(
                category,
                c::AMBIENT
                    | c::RESOURCE
                    | c::BUILDING
                    | c::AIRPLANE
                    | c::NAVAL
                    | c::PROJECTILE
                    | c::SUBMERGED_NAVAL
                    | c::BOMB
                    | c::MISSILE
                    | c::NAVAL_PRIEST
                    | c::HELICOPTER_TRANSPORT
                    | c::NAVAL_TRANSPORT
                    | c::BUILDING19
                    | c::TORPEDO
                    | c::NAVAL_BUILDING
                    | c::NAVAL_CITIZEN
                    | c::MINING_BUILDING
                    | c::GATE
                    | c::SPACESHIP
                    | c::SPACE_BUILDING
                    | c::SPACE_TRANSPORT
                    | c::PLANET_SPACESHIP
            ),
            Role::FliesStraight => unit_type == known::METEOR,
            Role::NotPushedAside => matches!(
                category,
                c::AMBIENT
                    | c::BUILDING
                    | c::AIRPLANE
                    | c::PROJECTILE
                    | c::SUBMERGED_NAVAL
                    | c::BOMB
                    | c::MISSILE
                    | c::BUILDING19
                    | c::TORPEDO
                    | c::MINING_BUILDING
                    | c::GATE
                    | c::FORTRESS
                    | c::BUILDING_PRIEST
                    | c::PLANET_SPACESHIP
            ),
            Role::TravelsBetweenPlanets => category == c::PLANET_SPACESHIP,
            Role::SpacedFromOwnKind | Role::ShowsRangeCircle => unit_type == known::B_PRIEST_TOWER,
            Role::EntersNavyYards => unit_type == known::A_CATALINA,
            Role::StartsFullPower => unit_type == known::INF10_RADIO_MAN,
            Role::SinksOnDeath => !Role::OrbitsPlanet.is_given(unit_type, category),
            // (the carbon rocks do not)
            Role::Regrows => !matches!(unit_type.raw(), 0x24b | 0x24c | 0x2fb | 0x306 | 0x307 | 0x340..=0x345 | 0x348),
            Role::TintsTarget => unit_type == known::BOMB_FOR_SAS_EXPLOSIVE_EXPERT,
            Role::CountsAsAttacker => matches!(
                unit_type,
                known::HURRICANE
                    | known::ANTI_MATTER_STORM
                    | known::A_BALLOON09_HOT_AIR_BALLOON
                    | known::A_BALLOON10_OBSERVATION_BALLOON
                    | known::CP_MISSILE_BASE
            ),
            Role::ConvertsByAttack => matches!(
                unit_type,
                known::INF04_SHORT_SWORD_CRUSADER
                    | known::INF06_LONGSWORD_CRUSADER
                    | known::CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER
                    | known::CAV06_KNIGHT_CRUSADER
            ),
            Role::LeavesUnitsInFootprint => unit_type == known::B_ROBOTIC_FARM,
            Role::SpecialAttackMainGun => {
                matches!(unit_type, known::SP15_CAPITAL_SHIP | known::X_CAPITAL_SHIP_YAMATO)
            }
            Role::OrbitsPlanet => {
                matches!(unit_type, known::B_SPACE_DOCK | known::B_SPACE_TURRET | known::W_ORBITAL_SPACE_STATION)
            }
            Role::EnablesSpaceTravel => unit_type == known::B_SPACE_DOCK,
            Role::HidesIconUntilBuilt => unit_type == known::B_MARKET_CP,
            Role::ExploresAnyContinent | Role::ChosenInThrees => unit_type == known::SP15_SPACE_FIGHTER,
        }
    }
}

/// A list of roles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Roles(u32);

impl Roles {
    /// The game's for a unit type.
    pub fn given(unit_type: ClassId, category: u32) -> Self {
        Role::ALL.iter().copied().filter(|role| role.is_given(unit_type, category)).collect()
    }

    pub fn has(self, role: Role) -> bool {
        self.0 & 1 << role as u32 != 0
    }

    pub fn iter(self) -> impl Iterator<Item = Role> {
        Role::ALL.iter().copied().filter(move |role| self.has(*role))
    }
}

impl FromIterator<Role> for Roles {
    fn from_iter<T: IntoIterator<Item = Role>>(roles: T) -> Self {
        Self(roles.into_iter().fold(0, |bits, role| bits | 1 << role as u32))
    }
}

/// The unit types that mods gave a list of roles.
pub type SetRoles = BTreeMap<ClassId, Roles>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_role_has_a_name_and_a_place_in_a_list() {
        assert_eq!(Role::ALL.len(), 30);
        for (at, role) in Role::ALL.iter().copied().enumerate() {
            assert_eq!((role as usize, Role::find(role.name())), (at, Some(role)));
        }
        let some: Roles = [Role::ShoreSite, Role::Farm].into_iter().collect();
        assert!(some.has(Role::Farm) && !some.has(Role::Airplane));
        assert_eq!(some.iter().map(Role::name).collect::<Vec<_>>(), ["farm", "shore_site"]);
    }

    #[test]
    fn the_games_roles_go_by_type_and_category() {
        let names = |t, c| Roles::given(t, c).iter().map(Role::name).collect::<Vec<_>>();
        let always = ["sinks_on_death", "regrows"];
        let farm = ["farm", "food_drop_site", "leaves_units_in_footprint"];
        let robotic = names(known::B_ROBOTIC_FARM, 6);
        assert!(farm.iter().chain(&always).all(|r| robotic.contains(r)) && robotic.len() == 5, "{robotic:?}");
        assert_eq!(names(known::CITIZEN, 6), always);
        assert!(!names(known::B_SPACE_DOCK, 0x20).contains(&"sinks_on_death"));
        assert_eq!(names(ClassId::new(0x342), 1), ["not_land_favorite", "sinks_on_death"]);
    }
}
