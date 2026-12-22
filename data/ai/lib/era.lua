-- The epochs the scripts know by name. An epoch's number is its place in the game's epochs, and a mod may add epochs
-- anywhere, so a rule about an epoch compares the era: view.era is the last epoch up to the player's own that this
-- list knows (an epoch a mod adds plays as the one before it). The same list as the game's (crates/ee_data/src/era.rs;
-- a test compares them). require("lib.era")
return {
    prehistoric = 0,
    stone = 1,
    copper = 2,
    bronze = 3,
    dark = 4,
    middle = 5,
    renaissance = 6,
    imperial = 7,
    industrial = 8,
    atomic_ww1 = 9,
    atomic_ww2 = 10,
    atomic_modern = 11,
    digital = 12,
    nano = 13,
    space = 14,
}
