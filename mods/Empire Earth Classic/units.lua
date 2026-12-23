-- Units, animals and the sets of units.
-- Made by tools/eedata/classic.py: do not edit.

each(unit, { mAIScriptName = "Land Patrolling" }, {
    "Cav09 - Dragoon (gun)", "Cav07 - Royal Cuirassier (Sword)", "Cav07 - Carabineers (gun)",
    "Cav09 - Imperial Cuirassier Sword",
})

-- They leave no hole in the ground.
each(unit, { mShellHoleEffect = none }, {
    "a HelicopterXprt13 Pegasus", "a Fighter11 Spitfire", "a Helicopter Apache Longbow 12",
    "a HelicopterGunShip13 Reaper", "a Fighter12 F-15", "a Bomber 12 Stealth B-2", "a Helicopter Sea King II 13",
    "a BomberNuc11 B-29", "a Strafe Fighter10 Fokker DR.1", "a Fighter10 Sopwith Camel F.1", "a Strafe Fighter11 ME109",
    "a Fighter11 P51", "a Bomber 11 B-17", "a CarrierFighter12 F-14", "a AT Fighter11 Typhoon",
    "Cannon Ball Small - High Velocity", "a CarrierFighter11 Corsair1", "a Strafe Fighter11 ME262",
    "a BomberNuc13 Titan", "a Strafe Fighter13 Talon", "a Strafe Fighter14 Phoenix", "a Balloon10 Observation Balloon",
    "Missile - With trail ED2", "Missile - With trail ED1", "Artillery Shell", "Tiny Sized Pulse", "Shell - missile",
    "a Bomber 13 B-122 Wyvern", "a HelicopterAT13 Spectre", "Bomb - WW2", "a Fighter13 F-48 Jackal",
    "a BomberNuc12 B-52", "Cannon Ball - Flaming", "Missile - Nuclear Sub", "Artillery Shell - High Velocity",
    "a Helicopter Sea King 12", "Cannon Ball Large", "a AT Fighter12 A-10", "a HelicopterGunShip12 Gun Ship",
    "Cannon Ball Small", "a Strafe Fighter12 Stealth Fighter", "a Fighter14 F-96 Nebula", "Volcano - Projectile",
    "a HelicopterXprt12 Chinook Transport 12", "Cannon Ball Small - Area Effect", "a Bomber 10 Gotha",
    "a Bomber 11 Heinkel 111", "Artillery Shell - Tiny", "Nuclear Bomb", "a Balloon09 Hot Air Balloon",
    "Bomb for Explosive unit (Furies)", "a CarrierFighter13 Avenger", "Cannon Ball Tiny",
    "Artillery Shell - Area Effect", "Cannon Ball Large - Area Effect", "Cannon Ball Tiny - Area Effect",
    "Missile - Cyclops - With trail ED2",
})

-- The first command button of these aircraft and guns.
each(unit, { mCommand0 = button "Cancel" }, {
    "a Fighter11 Spitfire", "a Fighter12 F-15", "a BomberNuc11 B-29", "a Strafe Fighter10 Fokker DR.1",
    "a Fighter10 Sopwith Camel F.1", "x a10 Albatros D.V.", "x11 FW190", "a Strafe Fighter11 ME109", "a Fighter11 P51",
    "x11 P38", "a CarrierFighter12 F-14", "x11a Transport C-47", "a AT Fighter11 Typhoon", "x11 ME110",
    "a CarrierFighter11 Corsair1", "a Strafe Fighter11 ME262", "a BomberNuc13 Titan", "a Strafe Fighter13 Talon",
    "a Strafe Fighter14 Phoenix", "Gun AT14 Hercules AT Gun", "a Fighter13 F-48 Jackal", "a BomberNuc12 B-52",
    "a Strafe Fighter12 Stealth Fighter", "a Fighter14 F-96 Nebula", "x10a Red Baron +3", "x10a Sopwith Triplane",
    "x11a F-86 Sabre", "x11a MiG-15", "x11a F-80 Shooting Star", "a CarrierFighter13 Avenger",
})

each(unit, { mIsInactive = true }, {
    "b  House", "b  Barbed  Wire", "b  Wall - Copper", "b  Wall - Bronze", "b  Wall - Middle", "b  Wall - Imperial",
    "b  Wall - WW1", "b  Wall - Digital",
})

-- They leave no blood.
each(unit, { mBloodStainEffect = none }, {
    "Res - Deer", "Res - Elephant", "Res - Giraffe", "Res - Tiger", "Res - Hippopotamus", "Res - Ostrich", "Res - Goat",
    "Res - Walrus", "Res - Wolf", "Res - Horse",
})

unit "Inf04 - Short Sword" { mGraphic = "x Roman Legionnaire" }
unit "Citizen" { mShotEffect = none }
unit "b  Capitol" { mAIScriptName = "Land Garrison", mCanEnterFortresses = false }
unit "a Helicopter Sea King II 13" { mProjectileType = "Artillery Shell" }
unit "b  Navy Yard" {
    mRange = 0.0,
    mAIScriptName = "Simple Building",
    mCommand3 = none,
    mTransportCapacity = 0,
    mHealingPoints = 0,
    mCarryAmount = 0.0,
    mAirTrafficType = 0,
}
unit "x Missile Base" { mIsVital = false, mDeathEffect = "Nuclear Explosion(Unit)" }
unit "x11a Transport C-47" { mInfluence = 0 }
unit "Gun Cannon07 - Culverin Cannon" { mFarmGatherTime = 0.0 }
unit "s11 Enterprise Aircraft Carrier" { mIsDefenseUnit = true }
unit "s13 Nexus Carrier" { mIsDefenseUnit = true }
unit "Parachute Bomb" {
    mReloadTime = 0.01,
    mMaxVelocity = 0.25,
    mAcceleration = 0.25,
    mWeapon = "Gun",
    mAttack = 40,
    mAmmoType = 0,
    mScale = 0.16,
    mFacesCamera = false,
    mTransportCapacity = 0,
    mCanUpgradeRange = true,
}
unit "a Helicopter Sea King 12" { mProjectileType = "Artillery Shell" }
unit "Mech Poseidon" { mMinConversionTime = 4000 }
unit "Res - Eagle" { mAirTrafficType = 1 }
unit "Tree 09 [Spruce]" { mFarmGatherTime = 0.0 }
unit "Volcano - Projectile" { mProjectileType = 0 --[[ no such unit ]] }
unit "x RADAR center" { mInfluence = 1 }
unit "x Statue - Mounted" { mTechnology = "(Pyramid)" }
unit "Female Citizen" { mShotEffect = none }
unit "x Pagoda" { mCommand0 = none, mCanSetRallyPoint = false }
unit "Missile - Cyclops - With trail ED2" { mScale = 0.01 }

offers_no_longer({
    "Cav09 - Dragoon (gun)", "Cav07 - Royal Cuirassier (Sword)", "Cav07 - Carabineers (gun)",
    "Cav09 - Imperial Cuirassier Sword",
}, { "Conquistadors Spell" })

offers_no_longer({ "Citizen", "Female Citizen" }, {
    "(Radar Center)", "Bundeswehr Upgrade", "b Space Dock", "b Wall - Palisades", "Priest Tower", "cp Missile Base",
    "b Space Turret", "w Future Research Sentinel", "b Tower - Space", "b Wall - Space", "AA15 - Missile Tower",
    "b  Teleporter", "b Tower - Palisades", "w Orbital Space Station", "xsp Expensive University",
    "Market (CP) Building", "b Wall - Bamboo", "b Tower - Bamboo", "b  Farm - Robotic", "b FTL Research Center",
})

offers_no_longer({ "b  Barracks" }, {
    "xSP04 Roman Legionnaire", "Inf04 - Short Sword(Crusader)", "Inf06 - LongSword(Crusader)",
    "ShortSword Upgrade(Crusaders)", "LongSword Upgrade (Crusaders)", "Cyber Ninja", "Inf10 - Radio Man",
    "sp Riot Police", "x  Celtic Warrior", "x Egyptian Warrior", "x Gallic Warrior", "Inf10 - SAS Explosive Expert",
    "Inf15 - Watchman", "Watchman Upgrade", "x Standard Bearer", "Roman Centurion", "Field Medic - WWII",
})

offers_no_longer({ "b  Town Center" }, {
    "sp Spy Satellite", "Senator", "Space Wall and Tower Upgrade", "Space Hero  Hu Kwan Do",
    "Space Hero Hu Kwan Do Upgrade", "Space Hero Khan Sun Do", "Space Hero Khan Sun Do Upgrade", "x Roman Senator",
    "h Bulldog Ramsey", "Epoch Space",
})

offers_no_longer({ "b  Dock" }, { "s11 Transport LST" })

offers_no_longer({ "b  Temple", "x Mosque", "x Orthodox Church" }, {
    "Emissary Upgrade", "Faith Healing", "Quantum Theology",
})

offers_no_longer({ "b  Capitol" }, {
    "sp Spy Satellite", "Senator", "Space Wall and Tower Upgrade", "Cloaking Effect", "Space Hero  Hu Kwan Do",
    "Space Hero Hu Kwan Do Upgrade", "Space Hero Khan Sun Do", "Space Hero Khan Sun Do Upgrade", "x Roman Senator",
    "h Bulldog Ramsey", "Epoch Space",
})

offers_no_longer({ "b  Granary", "b  Granary Improved" }, { "Robotic Farm Upgrade" })

offers_no_longer({ "b  Archery Range" }, {
    "Arch03 - Simple Bowman(Flaming)", "Arch05 - Composite Bow(Flaming)", "Arch06 - Long Bow(Flaming)",
    "Simple Bowman(Flaming)  Research", "Composite Bow (Flaming) Upgrade", "Long Bow (Flaming)  Upgrade",
})

offers_no_longer({ "b  University" }, { "ESS Mind Control Technology", "Zero G Engineer" })

offers_no_longer({ "b  Hospital" }, { "Damage Control" })

offers_no_longer({ "b  Siege Factory" }, { "fld Wpn04 -  Scorpion" })

offers_no_longer({ "b  Stable" }, {
    "Cav04 - Bronze Cavalry - Spear(Crusader)", "Cav06 - Knight(Crusader)", "Knight Upgrade (Crusaders)",
})

offers_no_longer({ "b  Navy Yard" }, { "a  Catalina", "x Japanese Flattop" })

offers_no_longer({ "b  Airport" }, {
    "Paratrooper Plane", "a strafefighter11 Zero", "Paratrooper Rally Point", "a  15 Planetary Fighter",
})

offers_no_longer({ "b  Tank Factory" }, {
    "sp Mining Unit", "Anti Missile Battery", "Tank10 Sherman Flamethrower", "Dune Patrol", "x Large Mining Unit",
})

offers_no_longer({ "s11 Enterprise Aircraft Carrier", "s13 Nexus Carrier" }, {
    "a carrierfighter11 Dauntless", "a carrierfighter11 Zero",
})

offers_no_longer({ "Prophet", "x05 Pope", "x11 Hauptmann Durer [Prophet]" }, { "Meteor Storm" })

offers({ "x Single Player Settlement" }, {
    "Naval Mine", "Mech Zeus II", "xSP05 Pope", "xSP04 Trojan Horse", "x Statue - Moai", "(Arc Lamp)", "(Artifact)",
    "(Buckingham Palace)", "(Castle Keep)", "(Castle Tower)", "(Castle Wall Left)", "(Castle Wall Right)",
    "(Child Citizen)", "(Flag 1)", "(Flag 2)", "(Flare 1)", "(Flare 2)", "(Gas Light)", "(SP House - Atomic)",
    "(SP House - Bronze)", "(SP House - Copper)", "(SP House - Dark)", "(SP House - Imperial)",
    "(SP House - Industrial)", "(SP House - Info)", "(SP House - Middle)", "(SP House - Nano)", "(SP House - Paleo)",
    "(SP House - Ren.)", "(SP House - Stone)", "(Minaret)", "(Radar Center)", "(Statue of Nike)", "(Pyramid)",
    "(Statue, olmec)", "(Street Lamp)", "(Tent)", "(Tower of London)", "(Achilles)", "(Hector)", "(Pericles)",
    "(Black Prince)", "(Court Jester)", "(el cid)", "(Wellington)", "(Red Baron)", "(German Staff Car)",
    "(Hauptmann Durer)", "(Grigor)", "(Grigor II)", "(UFO)", "(Tariq)", "(Agincourt)", "(Asian House)", "(Golden Hind)",
    "(Eiffel Tower)", "(Buddha)", "x Camera Object", 1081 --[[ no such technology ]], "x06 Horseless William",
    "(church)", "x IMPASSABLE TILE OBJECT", "x INVISIBLE CAPITAL", "xsp Greek Ruins", "xsp Computer Panel",
    "xsp Portable Computer",
})

offers_no_longer({ "x Pagoda" }, {
    "ShortSword Upgrade(Crusaders)", "LongSword Upgrade (Crusaders)", "Inf10 - Radio Man",
    "Inf10 - SAS Explosive Expert",
})

offers_no_longer({ "x06 Horseless William" }, { "x Quintus - Battlecry" })

animal "Res - Wolf" { mBreeds = true }
animal "Res - Shark" { mBreeds = true }

each(unit_set, { mIncludedSet = none }, { "Civ - Archer Foot", "Civ - Infantry Spear/Melee", "Medics3" })

unit_set "All Units but Resources" { mExcludedSet = none }
unit_set "Calamity - Fire" { mExcludedSet = "Walls 1" }

holds_no_longer("Walls 1", "mUnitTypes", { "b  Wall - Space" })
holds_no_longer("Walls 2", "mUnitTypes", {
    "b  Wall - Palisades", "b  Wall - Bamboo", "b  Gate - Bamboo", "b  Gate - Space",
})
holds_no_longer("Civ - Buildings Walls & Towers", "mFamilies", { "Tower - Space Turret" })
holds_no_longer("Civ - Infantry Ranged 3", "mUnitTypes", { "Inf15 - Watchman" })
holds_no_longer("Civ - Cavalry Spear", "mUnitTypes", {
    "Cav04 - Bronze Spear Cavalry(Crusader)", "Cav06 - Knight(Crusader)",
})
holds_no_longer("Civ - Priest", "mUnitTypes", { "Field Medic WWII", "Emissary" })
holds_no_longer("Walls & Towers 1", "mUnitTypes", { "b  Wall - Bamboo", "b  Wall - Space" })
holds_no_longer("Walls & Towers 2", "mUnitTypes", { "b  Wall - Palisades", "b  Gate - Palisades" })
holds_no_longer("Walls & Towers 3", "mUnitTypes", { "b  Guard Tower - Palisades" })
holds_no_longer("Walls & Towers 4", "mUnitTypes", { "b  Gate - Bamboo", "b  Guard Tower - Bamboo" })
holds_no_longer("Walls 4", "mUnitTypes", { "b  Guard Tower - Palisades" })
holds_no_longer("Walls 3", "mUnitTypes", { "b  Gate - Palisades" })
holds_no_longer("Calamity - Fire", "mFamilies", { "Walls", "Towers" })
holds_no_longer("Calamity - Anti Matter Storm", "mFamilies", { "Space Fighter" })
holds_no_longer("All buildings", "mFamilies", { "Tower - Space Turret" })
holds_no_longer("Civ - Ship Battle/Carrier 2", "mUnitTypes", { "s11 Japanese Flattop Carrier" })
holds_no_longer("Wonder", "mUnitTypes", { "w  Orbital Space Station" })
holds_no_longer("Calamity - TimeWarp 2", "mFamilies", { "ICBM" })
