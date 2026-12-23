-- The original Empire Earth's content: what The Art of Conquest added is left out, and what it changed is changed
-- back (docs/CLASSIC_MOD.md). Made by tools/eedata/classic.py: do not edit.

local function leave_out(kind, names)
    for _, name in ipairs(names) do kind(name):remove() end
end

-- A list of a fixed length: its entries, then empty places.
local function filled(list, count)
    for i = #list + 1, count do list[i] = 0xffffffff end
    return list
end

ee.epochs.space:remove()

local row

leave_out(ambient_sound, {
    "Space Loop 2",
    "Space Loop 1",
    "Space Noise 3",
    "Space Noise 2",
    "Space Noise 1",
})

animal "Res - Wolf" { mBreeds = 1 }
animal "Res - Shark" { mBreeds = 1 }

leave_out(area_effect, {
    "Hero Morale Small Ring",
    "Space Wonder Morale",
    "Space Dock Healing 2",
    "Cloaking from Capitol",
    "Space Dock Healing 1",
})

leave_out(button, {
    "Rice Paddy",
    "Bulldog Ramsey",
    "Hydroponics Lab",
    "Oil Drum",
    "Egyptian Warrior",
    "Gallic Warrior",
    "Call For Paratroopers",
    "Celtic Warrior",
    "Statue - Iwo Jima",
    "Iwo Jima Hilltop",
    "Ambients - Carbon",
    "xSP Marius",
    "xSP Titus",
    "xSP Sulla",
    "Female Citizen - Nano",
    "Citizen - Nano",
    "Field Medic - WWII",
    "Cargo Truck - Ruined",
    "M1 Tank - Ruined",
    "Mech Zeus - Ruined",
    "Mistubishi Zero - Ruined",
    "Transport LST - Ruined",
    "Space Hero Upgrade Hu",
    "Space Hero Upgrade Khan",
    "Battlecry - Kwan Sun Do",
    "Hero Hu Kwan Do",
    "Hero Khan Sun Do",
    "Planetary Fighter Upgrade",
    "Planetary Fighter",
    "Roman Centurion",
    "Ambient - Ruined House",
    "Ambient - Ruined Tank Factory",
    "Ambient - Ruined Mech Factory",
    "Ambient - Ruined Temple",
    "Ambient - Sandbag",
    "Ambient - Pyramid",
    "Ambient - Obelisk",
    "Ambient - Crate",
    "Meteor Storm",
    "Tower - Bamboo",
    "Wall - Bamboo",
    "Sell Iron",
    "Sell Stone",
    "Sell Wood",
    "Sell Food",
    "Buy Iron",
    "Buy Stone",
    "Buy Wood",
    "Buy Food",
    "Conquistador Spell - Reveal",
    "Robotic Farm Upgrade",
    "Market",
    "Standard Bearer",
    "Wonder-Orbital Space Station",
    "Watchman",
    "Tower - Palisades",
    "Teleporter",
    "Japanese Flattop",
    "Damage Control",
    "Zero-G Engineer",
    "Quantum Theology",
    "Faith Healing",
    "Dune Patrol",
    "Mistubishi Zero",
    "Mitsubishi Zero (Carrier)",
    "Dauntless Dive Bomber",
    "Cloak Area",
    "Capital Ship Weapon",
    "SAS Explosive Bomb",
    "Logic Bomb",
    "SAS Explosive Expert",
    "xSP Senator",
    "Conscription",
    "Space Turret",
    "Space Fighter",
    "ESS Upgrade",
    "Riot Police",
    "ESS Mind Control",
    "Space Corvette",
    "Space Transport",
    "Space Carrier",
    "ICBM (CP)",
    "Missile Base (CP)",
    "Radio Man",
    "Priest Tower",
    "Cyber Ninja",
    "Anti Missile Battery",
    "Transport LST(nav)",
    "Scorpion",
    "Paratrooper Plane",
    "Wall - Palisades",
    "Catalina",
    "Spy Satellite",
    "Mining Unit",
    "xSP Pilum Attack",
    "xSP Roman Legionnaire",
    "Capital Ship",
    "Space Dock",
    "Space Age - Epoch",
    "Flaming Arrows",
    "Bundeswehr",
    "JIT Manufacturing Off",
    "JIT Manufacturing On",
    "Fanaticism Spell",
    "Paratrooper Rally Point",
    "Upgrade Citizen - Nano",
})

button "Cancel" { mFileName = "textures\\act_stop" }
button "Hovercraft1" { mPosition = 4 }
button "Hovercraft2" { mPosition = 4 }
button("Transport Atomic (nav)").label = "Transport  Atomic (nav)"
button "Missile Base - Atomic" { mPosition = 38 }
button "Missile Base - Nano" { mPosition = 38 }
button "Barb Wire" { mHotKey = -1 }
button("Transport Nano (nav)").label = "Transport - Nano"
button "xSP Radar Instal." { mPosition = 47 }
button("xSP Royal Guard").label = "xSP Roman Legionnaire"
button "zTown Center" { mPosition = 3 }

leave_out(calamity, {
    "Special Location",
    "Battlecry - Centurion",
    "Line of Sight",
    "Meteor Storm",
    "Cloaking",
    "Capital Ship Special",
    "Planted Explosives",
    "Logic Bomb",
    "Conscription",
    "Mind Control",
    "Pilum Attack",
    "FA Fire",
    "Flaming Arrows",
})

leave_out(civ_attribute, {
    "Space Fighters",
    "Spaceships",
})

leave_out(effect, {
    "#1565",
    "#1564",
    "#1563",
    "#1562",
    "#1561",
    "#1560",
    "#1559",
    "#1558",
    "#1557",
    "#1556",
    "#1555",
    "#1554",
    "#1553",
    "#1552",
    "#1551",
    "#1550",
    "#1549",
    "#1548",
    "#1547",
    "#1546",
    "#1545",
    "#1544",
    "#1543",
    "#1542",
    "#1541",
    "#1540",
    "#1539",
    "#1528",
    "#1527",
    "#1526",
    "#1525",
    "#1524",
    "#1523",
    "#1522",
    "#1521",
    "#1520",
    "#1519",
    "#1518",
    "#1513",
    "#1512",
    "#1511",
    "#1510",
    "#1509",
    "#1508",
    "#1507",
    "#1506",
    "#1505",
    "#1503",
    "#1502",
    "#1497",
    "#1496",
    "#1495",
    "#1494",
    "#1493",
    "#1492",
    "#1491",
    "#1490",
    "#1489",
    "#1487",
    "#1486",
    "#1485",
    "#1484",
    "#1483",
    "#1482",
    "#1481",
    "#1480",
    "#1479",
    "#1478",
    "#1477",
    "#1476",
    "#1475",
    "#1474",
    "#1473",
    "#1472",
    "#1471",
    "#1469",
    "#1468",
    "#1467",
    "#1466",
    "#1465",
    "#1464",
    "#1463",
    "#1462",
    "#1461",
    "#1460",
    "#1459",
    "#1458",
    "#1457",
    "#1456",
    "#1455",
    "#1454",
    "#1453",
    "#1452",
    "#1451",
    "#1450",
    "#1449",
    "#1448",
    "#1447",
    "#1446",
    "#1445",
    "#1444",
    "#1443",
    "#1442",
    "#1441",
    "#1440",
    "#1439",
    "#1438",
    "#1437",
    "#1426",
    "#1425",
    "#1424",
    "#1423",
    "#1422",
    "#1421",
    "#1419",
    "#1418",
    "#1417",
    "#1416",
    "#1415",
    "#1414",
    "#1413",
    "#1412",
    "#1411",
    "#1410",
    "#1409",
    "#1408",
    "#1407",
    "#1406",
    "#1405",
    "#1404",
    "#1403",
    "#1402",
    "#1401",
    "#1400",
    "#1399",
    "#1398",
    "#1397",
    "#1396",
    "#1395",
    "#1394",
    "#1393",
    "#1392",
    "#1391",
    "#1390",
    "#1388",
    "#1387",
    "#1386",
    "#1385",
    "#1384",
    "#1383",
    "#1382",
})

leave_out(event, {
    "Nano Citizen Upgrade Research",
    "Robotic Farm Upgrade Research",
    "Space Hero Upgrade Researched - Warrior",
    "Space Hero Upgrade Researched - Strategist",
    "Planetary Fighter Upgrade Researched",
    "Meteor Storm",
    "Watchman Upgrade Researched",
    "Market Civ Power Researched",
    "Damage Control Researched",
    "Zero G Engineer Researched",
    "Quantum Theology Researched",
    "Faith Healing Researched",
    "Conquistadors Civ Power Researched",
    "Null Event",
    "Cloaking Civ Power Researched",
    "SAS Explosive Civ Power Researched",
    "Knight (Crusaders) Upgrade Research",
    "Cyber Ninja Civ Power Researched",
    "Camouflage Civ Power Researched",
    "Space Wall and Tower Upgrade Researched",
    "Conscription Triggered",
    "ESS Mind Control Researched",
    "Missile Base Civ Power Research",
    "Priest Tower Researched",
    "Long Bow (Flaming) Upgrade Researched",
    "Composite Bow (Flaming) Upgrade Researched",
    "Simple Bowman (Flaming) Upgrade Researched",
    "LongSword (Crusaders) Upgrade Researched",
    "ShortSword (Crusaders) Upgrade Researched",
    "Crusaders Civ Power Researched",
    "Paratrooper Researched",
    "Pathfinding Civ Power Researched",
    "Epoch Space",
    "Flaming Arrows Researched",
    "Bundeswer Researched",
    "Bundeswer Triggered",
    "Emissaries Researched",
})

event "Hydroponics Researched" { effects = { 1304 } }
event "Epoch Industrial" { effects = { 264, 290, 24, 130, 394, 1066, 172 } }
event "Epoch Digital" {
    effects = { 250, 262, 253, 270, 277, 281, 291, 296, 1125, 314, 22, 25, 131, 392, 107, 405, 406, 945, 108, 1067,
        1068, 1073, 1082, 1157, 1191, 175, 1365 },
}
event "Epoch Bronze" {
    effects = { 245, 259, 257, 271, 275, 279, 288, 293, 347, 311, 316, 367, 372, 375, 376, 377, 381, 50, 51, 8, 407,
        408, 793, 796, 799, 802, 805, 806, 387, 695, 1025, 1069, 1072, 1076, 1078, 1081, 1085, 1190, 1193, 1194, 1195,
        1196, 1197, 5, 6, 12, 13, 14, 15, 1363, 1376, 1377 },
}
event "Epoch Renaissance" { effects = { 260, 287, 1, 121, 403, 404, 413, 1074, 1083, 1183, 1184, 1185, 1186, 7, 9 } }
event "Epoch Nano" { effects = { 318, 70, 129, 414 } }
event "Excommunication Researched" { effects = { 860, 875 } }
event "Indulgencies Researched" { effects = { 171, 879 } }
event "Inquisition Researched" { effects = { 878, 1359 } }
event "Polytheism Researched" { effects = { 860, 869 } }
event "Missionaries Researched" { effects = { 935 } }
event "Religious Tolerance Researched" { effects = { 858, 881 } }
event "Printing Press Researched" { effects = { 934 } }
event "Maceman Upgrade Researched" { effects = { 417, 418, 422, 605 } }
event("Sentinel Upgrade Researched").label = "TrooperLaser Upgrade Researched"
event "Guardian Upgrade Researched" { effects = { 446, 447, 1361 } }
event("Guardian Upgrade Researched").label = "TrooperLaser12 Upgrade Researched"
event "Ceremonial Burial Researched" { effects = { 870, 1359 } }
event "Mythology Researched" { effects = { 171, 871 } }
event "Reformation Researched" { effects = { 860, 880 } }
event "Occultism Researched" { effects = { 855 } }
event "Radio Services Researched" { effects = { 171, 882 } }
event "Televangelism Researched" { effects = { 860 } }
event "Religious Resurgence Researched" { effects = { 858 } }
event "Virtual Services Researched" { effects = { 863 } }
event "Mind Control Researched" { effects = { 936 } }
event "Copper Wall and Tower Upgrade Researched" { effects = { 154, 152, 41, 42 } }
event "Bronze Wall and Tower Upgrade Researched" { effects = { 953, 954, 955, 956, 957, 958, 959, 1046, 1047, 1048 } }
event "Middle Wall and Tower Upgrade Researched" { effects = { 960, 961, 962, 963, 964, 965, 966, 1049, 1050, 1051 } }
event "Imperial Wall and Tower Upgrade Researched" { effects = { 967, 968, 969, 970, 971, 972, 973, 1052, 1053, 1054 } }
event "WW1 Wall and Tower Upgrade Researched" { effects = { 974, 975, 976, 977, 978, 979, 980, 1055, 1056, 1057 } }
event "Info Wall and Tower Upgrade Researched" {
    effects = { 581, 582, 656, 981, 982, 983, 984, 985, 986, 1058, 1059, 1060 },
}
event "Nano Hero 1 Upgrade Researched" { effects = { 1268, 1269, 1270 } }
event "Nano Hero 2 Upgrade Researched" { effects = { 1271, 1272, 1273 } }

leave_out(family, {
    "Tower - Space Turret",
    "Space Corvette",
    "Space Fighter",
    "Spaceship",
    "ICBM",
})

leave_out(graphic_effect, {
    "Space Wonder Big Screen Flash",
    "Space Wonder Explosion",
    "Explosion Combo with Flash Small",
    "Space Screen Flash Small",
    "Space Full Grand Explosion",
    "Space Shockwave & Screen Flash",
    "Space Screen Flash Explo",
    "Market Ticket Tape",
    "Sparks for Venting Spew",
    "Laser - DBOD",
    "Shockwave for Spaceships",
    "Explosion Combo with Shockwave",
    "Explosion - Underwater",
    "Space Damage Venting Spewer",
    "(Unused) Space Damage Venting Spew Plume",
    "Impact Sparks that Track Unit",
    "Space Wall Energy Wall",
    "Space Gate Energy Wall",
    "Space Citizen Logging Beam",
    "Impact Sparks for Mining Beam",
    "Space Citizen Mining Beam",
    "BattAmb - Shell Hole Nuclear",
    "BattAmb - Blood Stain 1",
    "BattAmb - Shell Hole 1",
    "BattAmb - Blood Stain 3",
    "BattAmb - Blood Stain 2",
    "BattAmb - Shell Hole 3",
    "BattAmb - Shell Hole 2",
    "BattAmb - Blood Stain 1 or 2 or 3",
    "BattAmb - Scorch Mark",
    "BattAmb - Shell Hole 1 or 2 or 3",
    "Logic Bomb Freezup Particle",
    "Logic Bomb Building Freezup",
    "Priest Tower Smoke Generator",
    "Priest Tower Smoke",
    "Cloaking Capitol Effect",
    "Fanaticism Effect",
    "Capital ship Pulse Ball",
    "Laser - Space Transports",
    "Spacefighter Pulse Ball",
    "Laser - Space Turrets",
    "Laser - Corvette",
    "Priest Tower Swirl Effect",
    "Laser - Capital ship",
    "Rally Flag - Paratrooper",
})

graphic_effect "Tracers (units)" { mLinkedEffectIndex1 = -1 }
graphic_effect "Laser Blue/Small" { mLinkedEffectIndex1 = -1 }
graphic_effect "Laser Red/Large" { mLinkedEffectIndex1 = -1 }
graphic_effect "Laser Green/Small" { mLinkedEffectIndex1 = -1 }
graphic_effect "Laser Blue/Large" { mLinkedEffectIndex1 = -1 }
graphic_effect "Laser Green/Large" { mLinkedEffectIndex1 = -1 }
graphic_effect "Laser Red/Small" { mLinkedEffectIndex1 = -1 }
graphic_effect "Smoke - effect" { mParam4 = 0.0, mParam5 = 0.0, mParam6 = 0.0 }
graphic_effect "Plama Pulse - quick" { mLinkedEffectIndex1 = -1 }
graphic_effect "Black Smoke" { mParam4 = 0.0, mParam5 = 0.0, mParam6 = 0.0 }
graphic_effect "Priest Conversion Indiator" { mParam9 = 0.0 }
graphic_effect "Waypoint Indicator" { mParam9 = 0.0 }
graphic_effect "Smoke (volcano)" { mParam4 = 0.0, mParam5 = 0.0, mParam6 = 0.0 }
graphic_effect "Dust - Effect" { mParam4 = 0.0, mParam5 = 0.0, mParam6 = 0.0 }
graphic_effect "Laser Red/Huge" { mLinkedEffectIndex1 = 0 }
graphic_effect "Disband Unit (particle)" { mStartSize = 0.150000006, mHeight = 0.150000006, mParam1 = 0.800000012 }
graphic_effect "Disband Unit (emitter)" { mIntParam1 = 20, mParam1 = 0.5, mParam2 = 0.5, mParam5 = 0.0299999993 }
graphic_effect "Flies (special)" { mLinkedEffectIndex1 = 0 }
graphic_effect "Rally Flag - Building" { mParam9 = 0.0 }
graphic_effect "Rally Flag - Fighter" { mParam9 = 0.0 }
graphic_effect "Rally Flag - Bomber" { mParam9 = 0.0 }
graphic_effect "Rally Flag - Atomic Bomber" { mParam9 = 0.0 }

leave_out(graphic, {
    "Oil Drum - 2",
    "Radio Man",
    "Hydroponics Lab",
    "Cloaking Plane Effect",
    "Oil Drum - 1",
    "Market Effect",
    "Carbon - Rock 12",
    "Carbon - Rock 11",
    "Carbon - Rock 10",
    "Laser - DBOD",
    "Carbon - Rock 7",
    "Carbon - Rock 9",
    "Carbon - Rock 8",
    "Carbon - Rock 6",
    "Carbon - Rock 5",
    "Carbon - Rock 4",
    "Shockwave for Spaceships",
    "Spaceship Damage Venting Spew",
    "x Colony Ship",
    "x Statue - Iwo Jima",
    "Hero Bulldog Ramsey",
    "x Senator",
    "x Sulla",
    "x Titus",
    "x Marius",
    "2D Spacefighter Plasma Pulse Ball",
    "Space Damage Venting Spew Sparks",
    "Rice Paddy",
    "Iwo Jima Hilltop",
    "Field Medic - WWII",
    "Yamato Capital Ship",
    "Space Energy Gate",
    "Fallow Farm - Space",
    "Farm - Space",
    "Granary Improved - Space",
    "Granary - Space",
    "Space Citizen Mining Beam Impact Sparks",
    "Cargo Truck Ruined",
    "M1 Tank - Ruined",
    "Mitsubishi Zero - Ruined 2",
    "Mitsubishi Zero - Ruined 1",
    "Mech Zeus - Ruined 2",
    "Mech Zeus - Ruined 1",
    "Transport LST - Ruined",
    "Laser - Space Citizen Mining Beam",
    "Hero 15  Hu Kwan Do - Warrior",
    "Hero 15 Khan Sun Do - Strategist",
    "Orbital Space Station",
    "Planetary Fighter",
    "Roman Centurion",
    "House - Ruined",
    "Tank Factory - Ruined",
    "Mech Factory - Ruined",
    "Temple - Ruined",
    "Ambient - Sandbag_02",
    "Ambient - Sandbag_01",
    "Ambient - Pyramid",
    "Ambient - Obelisk",
    "Ambient - Crate",
    "Wall Connector - Space",
    "Wall Connector - Bamboo",
    "Tower - Bamboo",
    "Gate - Bamboo",
    "Wall - Bamboo",
    "Market",
    "Battlefield Ambient - Blood Stain 3",
    "Battlefield Ambient - Shell Hole 3",
    "Battlefield Ambient - Blood Stain 2",
    "Standard Bearer",
    "Swamp Scum - Ambient",
    "Tall Grass 2 - Ambient",
    "Swamp Bush - Ambient",
    "Battlefield Ambient - Shell Hole 2",
    "Battlefield Ambient - Blood Stain 1",
    "Battlefield Ambient - Scorch Mark 1",
    "Tree - Mangrove",
    "Tree - Banyan",
    "Tree - Bamboo",
    "Watchman",
    "Gate - Space",
    "Wall - Space",
    "Tower - Space",
    "Battlefield Ambient - Shell Hole 1",
    "Tower - Palisade",
    "Gate - Palisades",
    "Logic Bomb Freezup Particle",
    "Japanese Flattop",
    "Smoke Puff - Priest Tower",
    "Pulse - Capital Ship Special Weapon",
    "Pulse - Space Fighter Weapon",
    "Laser - Space Turret",
    "Dune Patrol",
    "Space Turret",
    "Mitsubishi Zero - Ruined 3",
    "Mitsubishi Zero",
    "Dauntless Dive Bomber",
    "Laser - Space Transport",
    "Sherman Tank - Flamethrower",
    "Gov Center - Space",
    "Carbon - Rock 3",
    "Carbon - Rock 2",
    "Laser - Corvette",
    "Sas Explosive Expert",
    "Epoch Info UI Background with Carbon",
    "Priest Tower Swirl",
    "Short Sword",
    "Space Fighter",
    "Space Corvette",
    "Gallic Warrior",
    "Laser - Capital ship",
    "Riot Police",
    "Space Transport",
    "Carbon - Rock 1",
    "Missile Base (CP)",
    "Space Carrier",
    "Flaming Arrow",
    "Priest Tower",
    "Cyber Ninja",
    "Female Citizen - Nano",
    "Citizen - Nano",
    "Celtic Warrior",
    "Egyptian Warrior",
    "Anti Missile Battery",
    "Transport LST",
    "Scorpion",
    "Wall Connector - Palisades",
    "Wall - Palisades",
    "Spy Satellite",
    "Catalina",
    "Mining Unit",
    "Space Capital Ship",
    "Space Dock",
    "House - Space",
})

graphic "Long Sword" { mSharesFrames0 = 0 }
graphic "Nuclear Missile" { mShadowTextureName = "textures\\sha_unitdefault_00T" }
row = graphic("ShortSword_unused?")
row.label = "ShortSword"
row.rowName = "ShortSword"
row = graphic("Centurion Tank")
row.label = "Centurion"
row.rowName = "Centurion"
graphic "Parachute" { mFileName = "models\\u_parachute_10", mTextureName = "textures\\u_parachute_10T" }
graphic "Explosion 2 DELETE rg" { mLastFrame0 = 23, mTextureName = "textures\\sfx_boom2" }
graphic "Explosion 1 DELETE rg" { mLastFrame0 = 25, mTextureName = "textures\\sfx_boom1" }
graphic "Explosion 3 DELETE rg" { mLastFrame0 = 25, mTextureName = "textures\\sfx_boom3" }
graphic "Laser Red" { mHasAlpha = 0, mOpacity = 9.99999975e-05, mMipMapBias = -1.0 }
graphic "x Statue, Moai" { mSharesFrames0 = 1 }
graphic "ShockWave" { mTextureName = "textures\\sfx_shockwave" }
graphic "x Roman Legionnaire" {
    mModelNames = { [1] = "", [5] = "", [6] = "", [8] = "", [9] = "", [12] = "", [14] = "" },
    mFirstFrame0 = 30,
    mLastFrame0 = 45,
    mFrameTime0 = 120,
    mSound1Frame0 = 35,
    mLastFrame13 = 14,
    mFrameTime13 = 48,
    mSharesFrames7 = 1,
    mFirstFrame7 = 15,
    mLastFrame7 = 29,
    mHoldTime7 = 12000,
    mSharesFrames8 = 1,
    mFirstFrame8 = 15,
    mLastFrame8 = 29,
    mHoldTime8 = 6000,
    mFirstFrame4 = 46,
    mLastFrame4 = 52,
    mFrameTime4 = 200,
    mFirstFrame5 = 52,
    mLastFrame5 = 52,
    mLastFrame11 = 0,
    mFrameTime11 = 0,
    mHoldTime11 = 0,
    mSound1Frame11 = 0,
    mSound1Index11 = 4294967295,
    mFileName = "models\\men_romanlegionnaire_04",
    mTextureName = "textures\\men_romanlegionnaire_04T",
}
graphic "Programmer  Farm" {
    mTextureNames = { [2] = "", [4] = "", [7] = "", [8] = "", [9] = "", [10] = "", [11] = "", [12] = "" },
    mLoops8 = 0,
}
graphic "Light Glow" { mOpacity = 9.99999975e-05 }
graphic "Mech Furies II" { mSharesFrames0 = 1 }
graphic "Rally Flag - Paratrooper" {
    mLoops0 = 1,
    mSound1Index0 = 105,
    mLastFrame13 = 0,
    mFrameTime13 = 0,
    mIsSpeedScaled13 = 1,
    mLoops7 = 1,
    mHoldTime7 = 5500,
    mLoops8 = 1,
    mHoldTime8 = 7000,
    mAlphaReference = 50,
    mFileName = "",
    mTextureName = "",
    mShadowTextureName = "textures\\sha_unitdefault_00T",
}
row = graphic("Rally Flag - Paratrooper")
row.label = "z Delete x Orc Javelin"
row.rowName = "z Delete x Orc Javelin"
graphic "AA Skywatcher" { mSound1Index13 = 4294967295 }

leave_out(unit, {
    "x Colony Ship",
    "b  FTL Research Center",
    "x Statue - Iwo Jima Memorial",
    "Hero Bulldog Ramsey (Morale)",
    "x Roman Senator",
    "x Titus Labenius",
    "x Sulla",
    "Carbon - Rock 10",
    "Artillery Shell - Underwater",
    "Carbon - Rock 9",
    "Carbon - Rock 8",
    "Carbon - Rock 7",
    "Carbon - Rock 6",
    "Carbon - Rock 5",
    "Carbon - Rock 4",
    "Res - Rice Paddy",
    "Iwo Jima Hilltop",
    "Field Medic WWII",
    "x Capital Ship Yamato",
    "Space Fallow Farm",
    "b  Robotic Farm",
    "Amb - Ruined M1 Tank",
    "Amb - Ruined Cargo Truck",
    "Amb - Ruined Zero 2",
    "Amb - Ruined Zero 1",
    "Amb - Ruined Mech Zeus 2",
    "Amb - Ruined Mech Zeus 1",
    "Amb - Ruined LST",
    "h2 - 15 Hu Kwan Do (Warrior)",
    "h1 - 15 Khan Sun Do (Strategist)",
    "a Fighter15 Planetary Fighter",
    "x Roman Centurion",
    "Amb - Ruined House",
    "Amb - Ruined Temple",
    "Amb - Ruined Cyber Factory",
    "Amb - Ruined Tank Factory",
    "Ambient - Sandbag_02",
    "Ambient - Sandbag_01",
    "b  Pyramid",
    "Ambient - Obelisk",
    "Ambient - Crate",
    "Meteor",
    "b  Gate - Bamboo",
    "b  Wall - Bamboo",
    "b  Guard Tower - Bamboo",
    "b  Market (CP)",
    "x Standard Bearer",
    "w  Orbital Space Station",
    "x BIG Mining Unit",
    "x Expensive University",
    "h Greek Captain",
    "h Lt. Stock",
    "Amb - Swamp Scum",
    "Amb - Tall Grass 2",
    "Amb - Swamp Bush",
    "Tree [Mangrove]",
    "Tree [Banyan]",
    "Tree [Bamboo]",
    "Inf15 - Watchman",
    "b  Teleporter",
    "b  Guard Tower - Palisades",
    "b  Gate - Palisades",
    "s11 Japanese Flattop Carrier",
    "Tank15 Dune Patrol",
    "a Strafe Fighter11 Zero",
    "a Carrier Fighter11 Zero",
    "a Carrier Fighter11 Dauntless",
    "Space Fighter Weapon",
    "Capital Ship Special Weapon",
    "Tank11 Sherman - Flamethrower",
    "Carbon - Rock 3",
    "Carbon - Rock 2",
    "Bomb for SAS Explosive Expert",
    "h2-5 Julius Caesar (Morale, Conscript)",
    "Inf10 - SAS Explosive Expert",
    "b  Space Turret",
    "x Gallic Warrior",
    "b  AA15 Missile Tower",
    "b  Gate - Space",
    "b  Wall - Space",
    "b  Guard Tower - Space",
    "w  Future Research Sentinel",
    "Carbon - Rock 1",
    "h Marius (heal, conscript)",
    "x Senator",
    "Sp15 - Space Fighter",
    "Sp15 - Space Corvette",
    "Sp15 - Space Transport",
    "Sp15 - Space Carrier",
    "x Riot Police",
    "b  Priest Tower",
    "Inf10 - Radio Man",
    "cp ICBM",
    "cp Missile Base",
    "Inf15 - Cyber Ninja",
    "x Celtic Warrior",
    "x Egyptian Warrior",
    "Cav06 - Knight(Crusader)",
    "Cav04 - Bronze Spear Cavalry(Crusader)",
    "Inf06 - LongSword(Crusader)",
    "Inf04 - Short Sword(Crusader)",
    "14 Anti Missile Battery",
    "Pilum",
    "s11 LST Transport",
    "Gun Spear04 Scorpion",
    "a Paratrooper Plane",
    "b  Wall - Palisades",
    "spc Spy Satellite",
    "Tank15 Mining Unit",
    "Arch06 - Long Bow(Flaming)",
    "x04 Roman Legionnaire",
    "a Catalina",
    "Sp15 - Capital Ship",
    "Arch05 - Composite Bow(Flaming)",
    "b  Space Dock",
    "x House - Space",
    "Arch03 - Simple Bowman(Flaming)",
    "Flaming Arrow",
    "Emissary",
    "Carbon - Rock 12",
    "Carbon - Rock 11",
    "Amb - Hydroponics Lab",
    "x General Buta Kwai",
    "Amb - Ruined Zero 3",
    "Amb - Oil Drum 2",
    "Amb - Oil Drum 1",
})

unit "Cav09 - Dragoon (gun)" { mAIScriptName = "Land Patrolling", mNumAttributes = 0, mAttributes = filled({  }, 200) }
unit "a HelicopterXprt13 Pegasus" { mShellHoleEffect = -1 }
unit "a Fighter11 Spitfire" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Helicopter Apache Longbow 12" { mShellHoleEffect = -1 }
unit "a HelicopterGunShip13 Reaper" { mShellHoleEffect = -1 }
unit "a Fighter12 F-15" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Bomber 12 Stealth B-2" { mShellHoleEffect = -1 }
unit "Inf04 - Short Sword" { mGraphic = 555 }
unit "Citizen" {
    mShotEffect = -1,
    mNumAttributes = 53,
    mAttributes = filled({ 4033, 11017, 10008, 2054, 1071, 2023, 3016, 1053, 1028, 3101, 1069, 13029, 10007, 3014,
        10006, 1075, 1025, 3056, 3048, 10050, 13028, 1007, 3046, 3045, 3047, 14020, 3082, 3053, 3054, 4062, 4063, 6052,
        6053, 8071, 8072, 10054, 10055, 13052, 13053, 5201, 5200, 3200, 1135, 3083, 3104, 3072, 13097, 1055, 1054, 9002,
        8078, 11086, 3084 }, 200),
}
unit "b  Barracks" {
    mNumAttributes = 67,
    mAttributes = filled({ 7016, 5039, 9034, 10036, 11912, 10017, 8022, 10016, 11094, 11050, 10003, 12006, 13012, 14101,
        2024, 4029, 6022, 1073, 3011, 4023, 6016, 9018, 13008, 13030, 1005, 8034, 3080, 4081, 6081, 4082, 6082, 8080,
        8082, 9080, 11049, 13080, 14080, 12011, 7100, 4055, 6900, 4085, 13047, 8092, 10041, 10102, 6100, 10101, 4107,
        10074, 7102, 8074, 13093, 8087, 10062, 10063, 8076, 10002, 5090, 5091, 12112, 9092, 10014, 11051, 2004, 10092,
        13086 }, 200),
}
unit "b  Town Center" {
    mNumAttributes = 102,
    mAttributes = filled({ 5021, 6093, 3038, 3032, 4020, 4025, 5035, 5034, 6039, 6023, 8026, 9029, 10064, 10065, 1074,
        3062, 2050, 8075, 11032, 9030, 4091, 6050, 7021, 8011, 9019, 9001, 9000, 4001, 7064, 12058, 11033, 3061, 13025,
        14029, 14028, 1308, 12059, 10066, 4092, 5020, 4061, 6051, 8070, 10053, 13051, 1404, 10042, 8086, 9088, 1004,
        7084, 10201, 9011, 7085, 13058, 14043, 14042, 13059, 10021, 4071, 4072, 5107, 5108, 6040, 6041, 7030, 7031,
        8040, 8041, 9090, 9091, 10090, 10091, 13072, 13073, 14060, 14061, 11093, 11092, 12021, 12022, 11058, 11059,
        12030, 12031, 1451, 13102, 3051, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13 }, 200),
}
unit "b  Dock" {
    mNumAttributes = 81,
    mAttributes = filled({ 8016, 3007, 5008, 11040, 5015, 2001, 4035, 7004, 2000, 2002, 4005, 4108, 13095, 8020, 10028,
        11041, 4026, 6008, 6038, 6001, 7014, 8007, 9017, 9020, 10029, 5037, 3039, 13039, 3040, 4027, 13040, 11090,
        10012, 13034, 4009, 11091, 3081, 4109, 8081, 10027, 13096, 4083, 5083, 6084, 7080, 8083, 9081, 11043, 13041,
        4084, 5084, 7081, 8084, 9082, 11044, 13042, 6085, 6086, 13082, 10030, 3041, 3042, 10051, 10052, 4056, 4057,
        5050, 6062, 6063, 7062, 7063, 8062, 8063, 9063, 9064, 8088, 10001, 8090, 13098, 8091, 13099 }, 200),
}
unit "b  House" { mIsInactive = 1 }
unit "b  Temple" {
    mNumAttributes = 31,
    mAttributes = filled({ 1078, 2051, 2052, 2053, 4011, 3071, 5013, 6060, 5060, 5061, 7060, 7061, 10060, 8060, 9061,
        8061, 1079, 3070, 4060, 6018, 6061, 9060, 1076, 1077, 11061, 12060, 13060, 7083, 8085, 14050, 12057 }, 200),
}
unit "b  Capitol" {
    mAIScriptName = "Land Garrison",
    mCanEnterFortresses = 0,
    mNumAttributes = 104,
    mAttributes = filled({ 5021, 6093, 3038, 3032, 4020, 4025, 5035, 5034, 6039, 6023, 8026, 9029, 10064, 10065, 11014,
        1074, 3062, 2050, 8075, 11032, 9030, 4091, 6050, 7021, 8011, 9019, 9001, 9000, 4001, 7064, 12058, 11033, 3061,
        13025, 14029, 14028, 4090, 1308, 12059, 10066, 4092, 5020, 4061, 6051, 8070, 10053, 13051, 1404, 10042, 8086,
        9088, 1004, 7084, 10201, 9011, 7085, 13058, 14043, 14042, 13059, 10021, 4071, 4072, 5107, 5108, 6040, 6041,
        7030, 7031, 8040, 8041, 9090, 9091, 10090, 10091, 13072, 13073, 14060, 14061, 11093, 11092, 12021, 12022, 11058,
        11059, 12030, 12031, 1451, 13102, 3051, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13 }, 200),
}
unit "a Helicopter Sea King II 13" { mProjectileType = 100, mShellHoleEffect = -1 }
unit "b  Granary" { mNumAttributes = 6, mAttributes = filled({ 3052, 6070, 9022, 12012, 14002, 1309 }, 200) }
unit "b  Archery Range" {
    mNumAttributes = 16,
    mAttributes = filled({ 4052, 5036, 3018, 6036, 4024, 5031, 5038, 6020, 4002, 2009, 5080, 6080, 5082, 6083, 3060,
        3100 }, 200),
}
unit "b  University" {
    mNumAttributes = 15,
    mAttributes = filled({ 4006, 6003, 5051, 8012, 8013, 9012, 10000, 12005, 13005, 4059, 3055, 6002, 5088, 8077, 11045
        }, 200),
}
unit "b  Hospital" {
    mNumAttributes = 18,
    mAttributes = filled({ 3064, 4008, 5006, 5087, 11062, 12051, 7002, 8005, 8006, 9062, 10061, 9010, 11024, 14000,
        14001, 5086, 7086, 13071 }, 200),
}
unit "b  Siege Factory" {
    mNumAttributes = 34,
    mAttributes = filled({ 13050, 10022, 12053, 10009, 4038, 4039, 4022, 4028, 6029, 7024, 9021, 9013, 7000, 13090,
        6037, 6034, 8033, 6088, 12054, 6089, 6090, 6091, 6092, 9086, 10026, 13089, 13062, 10057, 10058, 13009, 13017,
        14089, 14090, 9087 }, 200),
}
unit "b  Stable" {
    mNumAttributes = 18,
    mAttributes = filled({ 3020, 4036, 5025, 6024, 5040, 4040, 7023, 9027, 7029, 9028, 5085, 7082, 9083, 6087, 9084,
        5094, 7101, 4093 }, 200),
}
unit "b  Navy Yard" {
    mRange = 0.0,
    mAIScriptName = "Simple Building",
    mCommand3 = -1,
    mTransportCapacity = 0,
    mHealingPoints = 0,
    mCarryAmount = 0.0,
    mAirTrafficType = 0,
    mNumAttributes = 14,
    mAttributes = filled({ 11046, 13054, 10049, 14040, 12009, 14007, 12017, 12016, 12052, 14084, 13055, 14041, 14011,
        14013 }, 200),
}
unit "b  Airport" {
    mNumAttributes = 60,
    mAttributes = filled({ 11001, 12061, 12001, 11004, 11006, 11007, 11008, 11009, 11000, 11010, 12111, 13085, 10010,
        10018, 10005, 13092, 14022, 12003, 13000, 13076, 13010, 12000, 12016, 12002, 14034, 12028, 12004, 10025, 11005,
        11054, 11055, 11056, 12026, 12027, 13091, 14086, 11057, 13094, 13075, 14011, 14013, 13061, 14051, 10059, 12062,
        12110, 13057, 11071, 11081, 11079, 11083, 13203, 11085, 13078, 13074, 13077, 10037, 11063, 11064, 12055 }, 200),
}
unit "x Missile Base" { mIsVital = 0, mDeathEffect = 64 }
unit "b  Tank Factory" {
    mNumAttributes = 19,
    mAttributes = filled({ 11030, 10100, 10031, 12010, 10020, 14005, 13007, 11031, 10004, 12018, 11047, 12019, 13044,
        11048, 12020, 14085, 14214, 13045, 13026 }, 200),
}
unit "a BomberNuc11 B-29" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Strafe Fighter10 Fokker DR.1" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Fighter10 Sopwith Camel F.1" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "x a10 Albatros D.V." { mCommand0 = 22 }
unit "x11 FW190" { mCommand0 = 22 }
unit "a Strafe Fighter11 ME109" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Fighter11 P51" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "x11 P38" { mCommand0 = 22 }
unit "a Bomber 11 B-17" { mShellHoleEffect = -1 }
unit "a CarrierFighter12 F-14" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "x11a Transport C-47" { mCommand0 = 22, mInfluence = 0 }
unit "a AT Fighter11 Typhoon" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "x11 ME110" { mCommand0 = 22 }
unit "Cannon Ball Small - High Velocity" { mShellHoleEffect = -1 }
unit "a CarrierFighter11 Corsair1" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Strafe Fighter11 ME262" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a BomberNuc13 Titan" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Strafe Fighter13 Talon" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Strafe Fighter14 Phoenix" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Balloon10 Observation Balloon" { mShellHoleEffect = -1 }
unit "Missile - With trail ED2" { mShellHoleEffect = -1 }
unit "Missile - With trail ED1" { mShellHoleEffect = -1 }
unit "Artillery Shell" { mShellHoleEffect = -1 }
unit "Gun Cannon07 - Culverin Cannon" { mFarmGatherTime = 0.0 }
unit "Tiny Sized Pulse" { mShellHoleEffect = -1 }
unit "Shell - missile" { mShellHoleEffect = -1 }
unit "s11 Enterprise Aircraft Carrier" {
    mIsDefenseUnit = 1,
    mNumAttributes = 5,
    mAttributes = filled({ 11035, 12015, 12025, 13015, 13016 }, 200),
}
unit "s13 Nexus Carrier" {
    mIsDefenseUnit = 1,
    mNumAttributes = 5,
    mAttributes = filled({ 11035, 12015, 12025, 13015, 13016 }, 200),
}
unit "a Bomber 13 B-122 Wyvern" { mShellHoleEffect = -1 }
unit "a HelicopterAT13 Spectre" { mShellHoleEffect = -1 }
unit "Gun AT14 Hercules AT Gun" { mCommand0 = 22 }
unit "b  Barbed  Wire" { mIsInactive = 1 }
unit "Bomb - WW2" { mShellHoleEffect = -1 }
unit "a Fighter13 F-48 Jackal" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "Parachute Bomb" {
    mReloadTime = 0.00999999978,
    mMaxVelocity = 0.25,
    mAcceleration = 0.25,
    mWeapon = 3,
    mAttack = 40,
    mAmmoType = 0,
    mScale = 0.159999996,
    mFacesCamera = 0,
    mTransportCapacity = 0,
    mCanUpgradeRange = 1,
}
unit("Parachute Bomb").mName = "Parachute Bomb Temp"
unit "Prophet" { mNumAttributes = 6, mAttributes = filled({ 1019, 1017, 1022, 1018, 1013, 1016 }, 200) }
unit "a BomberNuc12 B-52" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "x05 Pope" { mNumAttributes = 6, mAttributes = filled({ 1019, 1017, 1022, 1018, 1013, 1016 }, 200) }
unit "Cannon Ball - Flaming" { mShellHoleEffect = -1 }
unit "Missile - Nuclear Sub" { mShellHoleEffect = -1 }
unit "Cav07 - Royal Cuirassier (Sword)" {
    mAIScriptName = "Land Patrolling",
    mNumAttributes = 0,
    mAttributes = filled({  }, 200),
}
unit "Res - Deer" { mBloodStainEffect = -1 }
unit "Artillery Shell - High Velocity" { mShellHoleEffect = -1 }
unit "a Helicopter Sea King 12" { mProjectileType = 100, mShellHoleEffect = -1 }
unit "Res - Elephant" { mBloodStainEffect = -1 }
unit "Res - Giraffe" { mBloodStainEffect = -1 }
unit "Cannon Ball Large" { mShellHoleEffect = -1 }
unit "Res - Tiger" { mBloodStainEffect = -1 }
unit "Mech Poseidon" { mMinConversionTime = 4000 }
unit "Res - Hippopotamus" { mBloodStainEffect = -1 }
unit "a AT Fighter12 A-10" { mShellHoleEffect = -1 }
unit "a HelicopterGunShip12 Gun Ship" { mShellHoleEffect = -1 }
unit "Cav07 - Carabineers (gun)" {
    mAIScriptName = "Land Patrolling",
    mNumAttributes = 0,
    mAttributes = filled({  }, 200),
}
unit "Cav09 - Imperial Cuirassier Sword" {
    mAIScriptName = "Land Patrolling",
    mNumAttributes = 0,
    mAttributes = filled({  }, 200),
}
unit "Cannon Ball Small" { mShellHoleEffect = -1 }
unit "Res - Ostrich" { mBloodStainEffect = -1 }
unit "Res - Goat" { mBloodStainEffect = -1 }
unit "Res - Eagle" { mAirTrafficType = 1 }
unit "a Strafe Fighter12 Stealth Fighter" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "a Fighter14 F-96 Nebula" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "Tree 09 [Spruce]" { mFarmGatherTime = 0.0 }
unit "Res - Walrus" { mBloodStainEffect = -1 }
unit "Volcano - Projectile" { mProjectileType = 0, mShellHoleEffect = -1 }
unit "Res - Wolf" { mBloodStainEffect = -1 }
unit "Res - Horse" { mBloodStainEffect = -1 }
unit "a HelicopterXprt12 Chinook Transport 12" { mShellHoleEffect = -1 }
unit "Cannon Ball Small - Area Effect" { mShellHoleEffect = -1 }
unit "a Bomber 10 Gotha" { mShellHoleEffect = -1 }
unit "a Bomber 11 Heinkel 111" { mShellHoleEffect = -1 }
unit "x RADAR center" { mInfluence = 1 }
unit("s10 Naval Mine").mName = "s10  Naval Mine"
unit "x10a Red Baron +3" { mCommand0 = 22 }
unit "x Single Player Settlement" {
    mNumAttributes = 66,
    mAttributes = filled({ 10015, 14204, 5100, 4010, 2003, 1105, 1421, 1108, 1109, 1110, 1111, 1112, 1419, 1113, 1114,
        1416, 1415, 1115, 1119, 1120, 1121, 1122, 1123, 1124, 1125, 1126, 1127, 1128, 1129, 1130, 1116, 1118, 1131,
        1132, 1103, 1133, 1134, 1104, 1403, 1401, 1410, 1440, 1439, 1438, 1437, 10200, 1433, 1425, 1426, 1427, 14300,
        1443, 9035, 1445, 1446, 1447, 1449, 1026, 1081, 1603, 1082, 1200, 1201, 1202, 1083, 1084 }, 200),
}
unit "x Statue - Mounted" { mTechnology = 1132 }
unit "Artillery Shell - Tiny" { mShellHoleEffect = -1 }
unit "b  Wall - Copper" { mIsInactive = 1 }
unit "b  Wall - Bronze" { mIsInactive = 1 }
unit "b  Wall - Middle" { mIsInactive = 1 }
unit "b  Wall - Imperial" { mIsInactive = 1 }
unit "b  Wall - WW1" { mIsInactive = 1 }
unit "b  Wall - Digital" { mIsInactive = 1 }
unit "x11 Hauptmann Durer [Prophet]" {
    mNumAttributes = 6,
    mAttributes = filled({ 1019, 1017, 1022, 1018, 1013, 1016 }, 200),
}
unit "Female Citizen" {
    mShotEffect = -1,
    mNumAttributes = 52,
    mAttributes = filled({ 4033, 11017, 10008, 2054, 1071, 2023, 3016, 1053, 1028, 3101, 1069, 13029, 10007, 3014,
        10006, 1075, 1025, 3056, 3048, 10050, 13028, 1007, 3046, 3045, 3047, 14020, 3082, 3053, 3054, 4062, 4063, 6052,
        6053, 8071, 8072, 10054, 10055, 13052, 13053, 5201, 5200, 3200, 3083, 3104, 3072, 13097, 1055, 1054, 9002, 8078,
        11086, 3084 }, 200),
}
unit "Nuclear Bomb" { mShellHoleEffect = -1 }
unit "x Mosque" {
    mNumAttributes = 26,
    mAttributes = filled({ 1078, 2052, 2053, 4011, 3071, 5013, 6060, 5060, 5061, 7060, 7061, 10060, 8060, 9061, 8061,
        1079, 3070, 6018, 1076, 1077, 11061, 12060, 13060, 7083, 8085, 14050 }, 200),
}
unit "a Balloon09 Hot Air Balloon" { mShellHoleEffect = -1 }
unit "x Orthodox Church" {
    mNumAttributes = 26,
    mAttributes = filled({ 1078, 2052, 2053, 4011, 3071, 5013, 6060, 5060, 5061, 7060, 7061, 10060, 8060, 9061, 8061,
        1079, 3070, 6018, 1076, 1077, 11061, 12060, 13060, 7083, 8085, 14050 }, 200),
}
unit "x Pagoda" {
    mCommand0 = -1,
    mCanSetRallyPoint = 0,
    mNumAttributes = 66,
    mAttributes = filled({ 7016, 5039, 9034, 10036, 11912, 10017, 8022, 10016, 11094, 11050, 10003, 12006, 13012, 14101,
        2024, 4029, 6022, 1073, 3011, 4023, 6016, 9018, 13008, 13030, 1005, 8034, 3080, 4081, 6081, 4082, 6082, 8080,
        8082, 9080, 11049, 13080, 14080, 12011, 7100, 4055, 6900, 4085, 13047, 8092, 10041, 10102, 6100, 10101, 4107,
        10074, 7102, 8074, 13093, 8087, 10062, 10063, 8076, 10002, 5090, 5091, 12112, 9092, 10014, 2004, 10092, 13086 },
        200),
}
unit "x10a Sopwith Triplane" { mCommand0 = 22 }
unit "x06 Horseless William" { mNumAttributes = 1, mAttributes = filled({ 1604 }, 200) }
unit "Bomb for Explosive unit (Furies)" { mShellHoleEffect = -1 }
unit("Bomb for Explosive unit (Furies)").mName = " Bomb for Explosive unit (Furies)"
unit "x11a F-86 Sabre" { mCommand0 = 22 }
unit "x11a MiG-15" { mCommand0 = 22 }
unit "x11a F-80 Shooting Star" { mCommand0 = 22 }
unit "a CarrierFighter13 Avenger" { mCommand0 = 22, mShellHoleEffect = -1 }
unit "Cannon Ball Tiny" { mShellHoleEffect = -1 }
unit "b  Granary Improved" { mNumAttributes = 6, mAttributes = filled({ 3052, 6070, 9022, 12012, 14002, 1309 }, 200) }
unit "Artillery Shell - Area Effect" { mShellHoleEffect = -1 }
unit "Cannon Ball Large - Area Effect" { mShellHoleEffect = -1 }
unit "Cannon Ball Tiny - Area Effect" { mShellHoleEffect = -1 }
unit "Missile - Cyclops - With trail ED2" { mScale = 0.00999999978, mShellHoleEffect = -1 }

leave_out(premade_civ, {
    "#22",
    "#21",
    "#20",
    "#19",
    "#18",
    "#17",
    "#16",
    "#15",
    "#14",
    "#13",
    "#12",
    "#11",
    "#10",
    "#9",
    "#8",
    "#7",
    "#6",
    "#5",
    "#4",
    "#3",
    "#2",
    "#1",
    "#0",
})

leave_out(sound, {
    "New Arrow Sound",
    "Space Citizen Chop",
    "Bv2 - I obey",
    "Bv2 - as you wish",
    "Bv1 - your will",
    "Bv1 - yes my khan",
    "Hv2 - dynasty",
    "Hv2 - it is done",
    "Hv1 - to the stars",
    "Hv1 - my future",
    "Kv2 - I cannot fail",
    "Kv2 - it shall be so",
    "Kv1 - my destiny",
    "Kv1 - ancestors",
    "Space Citizen Death",
    "EES Mind Control",
    "Space Ambient 5",
    "Space Ambient 4",
    "Space Noise 3",
    "Space Noise 2",
    "Space Noise 1",
    "Space Citizen Shooting Sound",
    "Space Citizen Mining Sound",
    "Space Citizen Burp 4",
    "Space Citizen Burp 3",
    "Space Citizen Burp 2",
    "Space Citizen Burp 1",
    "Slavery",
    "Watch - Your command",
    "Watch - Sir",
    "Watch - Sir yes sir",
    "Watch - Awaiting orders",
    "Logic Bomb",
    "Priest Tower Convert",
    "Meteor",
    "Cloaking Capitol",
    "Insurance collected",
    "Cnv2 - hai",
    "Cnv2 -  assassination software",
    "Cnv1 - elimination matrix",
    "Cnv1 - ghost machine",
    "space transport movement",
    "space corvette movement",
    "space capital movement",
    "space carrier movement",
    "space fighter movement",
    "Radv2 - I read you",
    "Radv2 - Over",
    "Radv1 - Roger",
    "Radv1 - Msg received",
    "Sasv2 - Just give the word",
    "Sasv1 - Affirmative",
    "Sasv1 - I'm on it",
    "Cv2 - veni, vidi, vici",
    "Cv1 - the legion obeys",
    "Cv1 - all glory",
    "Sbv2 - proconsul",
    "Sbv1 - protect the standard",
    "Sbv1 - cohort, forward",
    "Lev2 - at your service",
    "Lev1- forward, the frontier",
    "Lev1 - to Illysium",
    "Lv2 - ready to deploy",
    "Lv2 - all hands ready",
    "Lv1 - with all speed",
    "Lv1 - let's give 'em hell",
    "Pv2 - primed and prepped",
    "Pv2- on your word",
    "Pv1- here goes nothin'",
    "Pv1 - geronimo",
    "Sv2 - fueled and ready",
    "Sv2 - into the unkown",
    "Sv2 - all hands to stations",
    "#1012",
    "Sv2 - reporting in",
    "Sv2 - ready flight deck",
    "Sv2 - cargo bays locked",
    "Sv2 - give me a target",
    "Sv2 - general quarters",
    "#1006",
    "Sv2 - ready weapons",
    "Sv2 - captain to the bridge",
    "Sv1 - scanning area",
    "Sv1 - fire thrusters",
    "Sv1- got it",
    "Sv1- all systems green",
    "Sv1 - order received",
    "Sv1 - aye aye sir",
    "Sv1- ready to go",
    "Sv1- affirmative",
    "Sv1- lay in a course",
    "Sv1- Roger that",
    "Sv1- engines to full",
    "Sv1- engage",
    "space dock create",
    "space object explosion2",
    "space object explosion",
    "planetary defense turret",
    "orbital space station creation",
    "market select sound",
    "market command sound",
    "market creation sound",
    "priest tower selection sound",
    "priest tower creation sound",
    "spy satellite creation",
    "space vessel creation sound",
    "missile base create",
    "Mv1 - countdown",
    "Mv1 - codes received",
    "Zv2 - what'ja want this time",
    "Zv2 - ain't I done enough already",
    "Zv1 - moving to position",
    "Zv1 - you want me to go where?",
    "Ev2 - yes my khan?",
    "Ev1 - deliver your terms",
    "Ev1 - greetings",
    "Rv2 -  riot officer reporting",
    "Rv1 -  move along",
    "Rv1 - will of state",
})

leave_out(technology, {
    "sp Capital Ship Yamato",
    "b  Farm - Robotic",
    "Robotic Farm Upgrade",
    "Space Hero Khan Sun Do Upgrade",
    "Space Hero Khan Sun Do",
    "Space Hero Hu Kwan Do Upgrade",
    "Space Hero  Hu Kwan Do",
    "a  15 Planetary Fighter",
    "w Orbital Space Station",
    "Watchman Upgrade",
    "Inf15 - Watchman",
    "b  Teleporter",
    "Damage Control",
    "Zero G Engineer",
    "Quantum Theology",
    "Faith Healing",
    "Dune Patrol",
    "w Future Research Sentinel",
    "Capital Ship Weapon",
    "Logic Bomb (Cyber Ninja Ability)",
    "AA15 - Missile Tower",
    "b Gate - Space",
    "b Wall - Space",
    "b Tower - Space",
    "Space Wall and Tower Upgrade",
    "sp Space Fighter",
    "b Space Turret",
    "sp Space Corvette",
    "sp Space Transport",
    "sp Space Carrier",
    "Cyber Ninja",
    "x Large Mining Unit",
    "sp Mining Unit",
    "sp Capital Ship",
    "b Space Dock",
    "x Colony Ship",
    "b FTL Research Center",
    "Upgrade to Nano Citizen",
    "ESS Mind Control Technology",
    "Mind Control (Riot Police Ability)",
    "sp Riot Police",
    "Anti Missile Battery",
    "xsp Expensive University",
    "cp ICBM",
    "cp Missile Base",
    "sp Spy Satellite",
    "h Bulldog Ramsey",
    "Field Medic - WWII",
    "x Japanese Flattop",
    "a carrierfighter11 Zero",
    "a carrierfighter11 Dauntless",
    "a strafefighter11 Zero",
    "Tank10 Sherman Flamethrower",
    "s11 Transport LST",
    "Paratrooper Rally Point",
    "Paratrooper Plane",
    "b Tower - Bamboo",
    "b Wall - Bamboo",
    "Call For Paratroopers",
    "SAS Explosive Bomb",
    "Inf10 - SAS Explosive Expert",
    "Inf10 - Radio Man",
    "Market (CP) Building",
    "x Lt. Stock",
    "Bundeswehr Upgrade",
    "a  Catalina",
    "Conquistadors Spell",
    "Knight Upgrade (Crusaders)",
    "LongSword Upgrade (Crusaders)",
    "Long Bow (Flaming)  Upgrade",
    "Cav06 - Knight(Crusader)",
    "Arch06 - Long Bow(Flaming)",
    "Inf06 - LongSword(Crusader)",
    "Composite Bow (Flaming) Upgrade",
    "h Julius Caesar (Conscript)",
    "Arch05 - Composite Bow(Flaming)",
    "Conscription Upgrade",
    "b Gate - Bamboo",
    "x Pilum Attack",
    "fld Wpn04 -  Scorpion",
    "ShortSword Upgrade(Crusaders)",
    "xSP04 Roman Legionnaire",
    "Cav04 - Bronze Cavalry - Spear(Crusader)",
    "Inf04 - Short Sword(Crusader)",
    "Roman Centurion",
    "x Gallic Warrior",
    "x Egyptian Warrior",
    "x  Celtic Warrior",
    "b Gate - Palisades",
    "b Tower - Palisades",
    "b Wall - Palisades",
    "Simple Bowman(Flaming)  Research",
    "Arch03 - Simple Bowman(Flaming)",
    "x Standard Bearer",
    "x Quintus - Battlecry",
    "x Gaius Marius - Battlecry",
    "x Centurion - Battlecry",
    "x Titus Labenius - Battlecry",
    "x Roman Senator",
    "h Titus",
    "h Sulla",
    "Khan Sun Do  - Battlecry",
    "Conscription Spell",
    "(Marius)",
    "Senator",
    "x Greek Captain",
    "(SP House - Space)",
    "Meteor Storm",
    "Market Civ Power",
    "Cloaking Effect Civ Power",
    "Cloaking Effect",
    "SAS Explosive Civ Power",
    "Expansionism Civ Power",
    "Cyber Ninja Civ Power",
    "Camouflage Civ Power",
    "Missile Base Civ Power",
    "Priest Tower",
    "Priest Tower Civ Power",
    "Crusaders Civ Power",
    "Paratrooper Civ Power",
    "Pathfinding Civ Power",
    "Flaming Arrows",
    "Flaming Arrows Civ Power",
    "Bundeswehr Civ Power",
    "Emissary Civ Power",
    "Emissary Upgrade",
    "Conquistadors Civ Power",
})

technology "b  Town Center" { mButton = 11, mNameID = 0 }
technology "(Radar Center)" { mCost3 = 1, mCost6 = 0, mBuildTime = 5000, mDefaultUnitClass = 395, parents = { 395 } }
technology "(Pyramid)" { mUnitClass = 401, mButton = 836 }
technology("(Pyramid)").label = "(Statue, mounted)"
technology "Alexander - Battlecry" { mDefaultUnitClass = 173, parents = { 173 } }
technology "b  Farm" { mFactor4 = 0.0 }
technology "h Gilgamesh" { mFirstNodeID = 0 }
technology("xSP04 Royal Guard").label = "xSP04 Roman Legionnaire"
technology "Pharmacy" { mFirstNodeID = 0 }
technology("Cav07 - Carabineers (gun)").label = "Cav07 - Lancer"
technology "xsp C-47" { mCost5 = 0, mCost6 = 0 }
technology "a   10ww2  Corsair" { mDefaultUnitClass = 127, parents = { 126, 127 } }
technology("Inf11 - Marine Upgrade").label = "Marine Upgrade"
technology("Inf13 - Sentinel").label = "Inf13 - Trooper Laser 13"
technology("Inf13 - Sentinel Upgrade").label = "TrooperLaser11 Upgrade"
technology("Guardian Upgrade").label = "TrooperLaser12 Upgrade"
technology("Inf14 - Guardian").label = "Inf14 - Trooper Laser 14 (elite)"

leave_out(terrain, {
    "Mars - Water",
    "Mars - Striations",
    "Mars - Snow Glacier",
    "Mars - Red Volcanic",
    "Mars - Red Rocky",
    "Mars - Orange Rocky",
    "Mars - Lava Flow",
    "Mars - Glacier",
    "Mars - Brown Craters",
    "Mars - Sand Dunes",
    "Mars - Red Craters",
    "Mars - Polar Cap",
    "Mars - Ice Cliff",
    "Space",
})

terrain "Ocean Water" { mTextureName = "textures\\Water_Ocean" }

leave_out(terrain_type, {
    "Space",
    "Mars - Water",
    "Mars - Striations",
    "Mars - Snow Glacier",
    "Mars - Red Volcanic",
    "Mars - Red Rocky",
    "Mars - Orange Rocky",
    "Mars - Lava Flow",
    "Mars - Glacier",
    "Mars - Brown Craters",
    "Mars - Sand Dunes",
    "Mars - Red Craters",
    "Mars - Polar Cap",
    "Mars - Ice Cliff",
})

leave_out(unit_set, {
    "Civ - Space Fighters",
    "Civ - Spaceships",
    "Resources",
    "Civ - Infantry Spear/Melee 2",
    "Archers - Fire",
    "Gates - Stone",
    "Towers - Stone",
    "Walls Towers Gates  Stone",
    "Camouflage Units 3",
    "Camouflage Units 2",
    "Camouflage Units",
    "Pathfinding Units 3",
    "Pathfinding Units 2",
    "Fanaticism Units 3",
    "Fanaticism Units 2",
    "Pathfinding Units 1",
    "Conquistadors",
    "Space Fighters",
    "Spaceships",
    "Medics4",
    "AI - Undesirable Units -Space",
    "Booby Traps",
    "Paratrooper Bombers",
    "Booby Trap Detectors",
    "Valid Dead Citizen",
    "Fanaticism Units",
    "Space Dock Repair",
})

unit_set "Walls 1" { mUnitTypes = { [8] = -1 } }
unit_set "Walls 2" { mUnitTypes = { [2] = -1, [3] = -1, [4] = -1, [5] = -1 } }
unit_set "Civ - Buildings Walls & Towers" { mFamilies = { [5] = 0 } }
unit_set "Civ - Archer Foot" { mIncludedSet = -1 }
unit_set "Civ - Infantry Spear/Melee" { mIncludedSet = -1 }
unit_set "Civ - Infantry Ranged 3" { mUnitTypes = { [5] = -1 } }
unit_set "Civ - Cavalry Spear" { mUnitTypes = { [4] = -1, [5] = -1 } }
unit_set "Civ - Priest" { mUnitTypes = { [5] = -1, [6] = -1 } }
unit_set "Walls & Towers 1" { mUnitTypes = { [1] = -1, [7] = -1 } }
unit_set "Walls & Towers 2" { mUnitTypes = { [6] = -1, [7] = -1 } }
unit_set "Walls & Towers 3" { mUnitTypes = { [7] = -1 } }
unit_set "Walls & Towers 4" { mUnitTypes = { [5] = -1, [6] = -1 } }
unit_set "All Units but Resources" { mExcludedSet = -1 }
unit_set("All Units but Resources").mName = "x unused1"
unit_set "Walls 4" { mUnitTypes = { [8] = -1 } }
unit_set "Walls 3" { mUnitTypes = { [8] = -1 } }
unit_set "Calamity - Fire" { mFamilies = { [6] = 0, [7] = 0 }, mExcludedSet = 9 }
unit_set "Calamity - Anti Matter Storm" { mFamilies = { [6] = 0 } }
unit_set "All buildings" { mFamilies = { [5] = 0 } }
unit_set "Civ - Ship Battle/Carrier 2" { mUnitTypes = { [7] = -1 } }
unit_set "Medics3" { mIncludedSet = -1 }
unit_set "Wonder" { mUnitTypes = { [8] = -1 } }
unit_set "Calamity - TimeWarp 2" { mFamilies = { [7] = 0 } }

leave_out(upgrade, {
    "Anti Missile Battery",
    "Cyber Ninja",
    "Space Planet Fighter",
    "Spaceship Transport",
    "Spaceship Carrier",
    "Spaceship Corvette",
    "Spaceship Capital",
})

ee.leave_out_maps { "Earth", "Large Planets", "Mars", "Small Planets", "Tournament Planets" }

leave_out(civ_power, {
    "Flaming Arrows",
    "Slavery",
    "Priest Tower",
    "Crusaders",
    "Fanaticism",
    "Emissaries",
    "Exploration",
    "Insurance",
    "Metallurgy",
    "Advanced Mining",
    "Pathfinding",
    "Camouflage",
    "Bundeswehr",
    "SAS",
    "Paratroopers",
    "Market",
    "Cyber Ninja",
    "Missile Base",
    "Cloaking",
    "Adaptation",
    "Expansionism",
    "Conquistadors",
    "Just In Time Manufacturing",
})

-- The premade civilizations with the upgrades they had: Art of Conquest gave each a special power.
ee.add_civilization("Classical Greece", {
    name = "ancient_greece", era = "prehistoric_to_dark_ages",
    upgrades = {
        { "Civ - General", "conversion_resistance" },
        { "Civ - Economy", "hunting_and_foraging" },
        { "Civ - Economy", "gold_mining" },
        { "Cavalry - Spear (Melee)", "civ_bonus_attack" },
        { "Cavalry - Spear (Melee)", "civ_bonus_hit_points" },
        { "Siege Weapons", "rate_of_fire" },
        { "Siege Weapons", "civ_bonus_attack" },
        { "Ships - Frigates, Cruisers", "civ_bonus_attack" },
        { "Ships - Frigates, Cruisers", "civ_bonus_range" },
        { "Infantry - Spear (Melee)", "civ_bonus_attack" },
        { "Infantry - Spear (Melee)", "civ_bonus_hit_points" },
        { "Infantry - Spear (Melee)", "civ_bonus_speed" },
        { "Cavalry - Spear (Melee)", "build_time_decrease" },
        { "Siege Weapons", "cost_reduction" },
        { "Civ - Citizens", "civ_bonus_speed" },
    },
})
ee.add_civilization("Assyrian Empire", {
    name = "assyrian_empire", era = "prehistoric_to_dark_ages",
    upgrades = {
        { "Civ - General", "civ_bonus_pop_cap" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_hit_points" },
        { "Civ - Economy", "hunting_and_foraging" },
        { "Civ - Economy", "farming" },
        { "Archers - Foot", "civ_bonus_attack" },
        { "Cavalry - Sword", "civ_bonus_attack" },
        { "Cavalry - Sword", "civ_bonus_hit_points" },
        { "Cavalry - Ranged", "civ_bonus_range" },
        { "Cavalry - Ranged", "civ_bonus_speed" },
        { "Archers - Foot", "civ_bonus_speed" },
        { "Cavalry - Ranged", "civ_bonus_hit_points" },
        { "Civ - Bldgs, Walls, Towers", "build_time_decrease" },
        { "Civ - Citizens", "civ_bonus_range" },
    },
})
ee.add_civilization("Babylon", {
    name = "babylon", era = "prehistoric_to_dark_ages",
    upgrades = {
        { "Religion - Prophets", "civ_bonus_range" },
        { "Religion - Prophets", "civ_bonus_speed" },
        { "Civ - Economy", "wood_cutting" },
        { "Civ - Economy", "stone_mining" },
        { "Infantry - Spear (Melee)", "civ_bonus_hit_points" },
        { "Infantry - Spear (Melee)", "build_time_decrease" },
        { "Archers - Foot", "civ_bonus_hit_points" },
        { "Archers - Foot", "civ_bonus_speed" },
        { "Civ - Citizens", "civ_bonus_hit_points" },
        { "Cavalry - Spear (Melee)", "civ_bonus_armor" },
        { "Cavalry - Spear (Melee)", "civ_bonus_hit_points" },
        { "Cavalry - Spear (Melee)", "civ_bonus_speed" },
        { "Archers - Foot", "civ_bonus_range" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_range" },
        { "Infantry - Spear (Melee)", "civ_bonus_speed" },
    },
})
ee.add_civilization("Byzantine Rome", {
    name = "byzantine_rome", era = "prehistoric_to_dark_ages",
    upgrades = {
        { "Civ - General", "civ_bonus_pop_cap" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_hit_points" },
        { "Civ - Economy", "farming" },
        { "Infantry - Sword", "civ_bonus_attack" },
        { "Infantry - Sword", "civ_bonus_hit_points" },
        { "Infantry - Ranged", "civ_bonus_range" },
        { "Infantry - Ranged", "civ_bonus_speed" },
        { "Ships - Battleships, Carriers", "civ_bonus_attack" },
        { "Ships - Battleships, Carriers", "build_time_decrease" },
        { "Civ - Bldgs, Walls, Towers", "cost_reduction" },
        { "Civ - Citizens", "build_time_decrease" },
        { "Infantry - Sword", "civ_bonus_speed" },
    },
})
ee.add_civilization("Carthage", {
    name = "carthage", era = "prehistoric_to_dark_ages",
    upgrades = {
        { "Civ - General", "mountain_combat_bonus" },
        { "Civ - Economy", "fishing" },
        { "Civ - Economy", "stone_mining" },
        { "Civ - Citizens", "cost_reduction" },
        { "Infantry - Ranged", "cost_reduction" },
        { "Infantry - Ranged", "civ_bonus_armor" },
        { "Cavalry - Sword", "civ_bonus_hit_points" },
        { "Cavalry - Spear (Melee)", "civ_bonus_attack" },
        { "Cavalry - Spear (Melee)", "civ_bonus_speed" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_range" },
        { "Ships - Galleys, Transports, Subs", "cost_reduction" },
        { "Cavalry - Spear (Melee)", "build_time_decrease" },
        { "Cavalry - Sword", "civ_bonus_armor" },
    },
})
ee.add_civilization("Kingdom of Israel", {
    name = "kingdom_of_israel", era = "prehistoric_to_dark_ages",
    upgrades = {
        { "Religion - Priests", "civ_bonus_hit_points" },
        { "Religion - Priests", "build_time_decrease" },
        { "Religion - Prophets", "civ_bonus_hit_points" },
        { "Religion - Prophets", "civ_bonus_range" },
        { "Civ - Economy", "fishing" },
        { "Infantry - Sword", "civ_bonus_hit_points" },
        { "Infantry - Sword", "civ_bonus_speed" },
        { "Archers - Foot", "civ_bonus_hit_points" },
        { "Archers - Foot", "civ_bonus_armor" },
        { "Archers - Foot", "civ_bonus_range" },
        { "Ships - Battleships, Carriers", "civ_bonus_attack" },
        { "Ships - Frigates, Cruisers", "civ_bonus_attack" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_attack" },
        { "Religion - Priests", "cost_reduction" },
        { "Civ - Citizens", "build_time_decrease" },
        { "Civ - Economy", "iron_mining" },
    },
})
ee.add_civilization("Austria", {
    name = "austria", era = "middle_ages_to_industrial_age",
    upgrades = {
        { "Civ - General", "conversion_resistance" },
        { "Civ - Economy", "hunting_and_foraging" },
        { "Civ - Citizens", "cost_reduction" },
        { "Infantry - Spear (Melee)", "civ_bonus_attack" },
        { "Infantry - Spear (Melee)", "civ_bonus_hit_points" },
        { "Infantry - Spear (Melee)", "civ_bonus_speed" },
        { "Cavalry - Sword", "civ_bonus_speed" },
        { "Field Cannon & AT Guns", "civ_bonus_hit_points" },
        { "Field Cannon & AT Guns", "civ_bonus_armor" },
        { "Cavalry - Sword", "civ_bonus_attack" },
        { "Cavalry - Sword", "civ_bonus_armor" },
        { "Civ - Citizens", "civ_bonus_attack" },
        { "Field Cannon & AT Guns", "build_time_decrease" },
    },
})
ee.add_civilization("England", {
    name = "england", era = "middle_ages_to_industrial_age",
    upgrades = {
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_range" },
        { "Civ - Bldgs, Walls, Towers", "cost_reduction" },
        { "Civ - Economy", "fishing" },
        { "Civ - Economy", "gold_mining" },
        { "Infantry - Ranged", "civ_bonus_hit_points" },
        { "Infantry - Ranged", "civ_bonus_range" },
        { "Archers - Foot", "civ_bonus_range" },
        { "Siege Weapons", "rate_of_fire" },
        { "Siege Weapons", "civ_bonus_hit_points" },
        { "Ships - Battleships, Carriers", "civ_bonus_attack" },
        { "Ships - Battleships, Carriers", "build_time_decrease" },
        { "Civ - Citizens", "build_time_decrease" },
        { "Cavalry - Ranged", "cost_reduction" },
    },
})
ee.add_civilization("Franks", {
    name = "franks", era = "middle_ages_to_industrial_age",
    upgrades = {
        { "Religion - Prophets", "civ_bonus_range" },
        { "Religion - Prophets", "cost_reduction" },
        { "Civ - Economy", "wood_cutting" },
        { "Cavalry - Sword", "civ_bonus_hit_points" },
        { "Cavalry - Sword", "civ_bonus_speed" },
        { "Cavalry - Spear (Melee)", "civ_bonus_hit_points" },
        { "Siege Weapons", "civ_bonus_attack" },
        { "Siege Weapons", "civ_bonus_hit_points" },
        { "Cavalry - Sword", "cost_reduction" },
        { "Civ - Bldgs, Walls, Towers", "cost_reduction" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_attack" },
        { "Civ - General", "conversion_resistance" },
        { "Civ - Economy", "gold_mining" },
        { "Cavalry - Sword", "civ_bonus_armor" },
    },
})
ee.add_civilization("Kingdom of Italy", {
    name = "kingdom_of_italy", era = "middle_ages_to_industrial_age",
    upgrades = {
        { "Civ - General", "mountain_combat_bonus" },
        { "Religion - Priests", "civ_bonus_hit_points" },
        { "Religion - Priests", "civ_bonus_range" },
        { "Religion - Priests", "civ_bonus_speed" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_hit_points" },
        { "Civ - Citizens", "cost_reduction" },
        { "Cavalry - Ranged", "civ_bonus_attack" },
        { "Infantry - Ranged", "civ_bonus_hit_points" },
        { "Infantry - Ranged", "cost_reduction" },
        { "Ships - Frigates, Cruisers", "civ_bonus_attack" },
        { "Civ - Bldgs, Walls, Towers", "build_time_decrease" },
        { "Civ - Economy", "stone_mining" },
        { "Cavalry - Sword", "build_time_decrease" },
        { "Cavalry - Ranged", "build_time_decrease" },
    },
})
ee.add_civilization("Ottoman Empire", {
    name = "ottoman_empire", era = "middle_ages_to_industrial_age",
    upgrades = {
        { "Civ - General", "civ_bonus_pop_cap" },
        { "Religion - Priests", "civ_bonus_hit_points" },
        { "Religion - Priests", "cost_reduction" },
        { "Civ - Economy", "stone_mining" },
        { "Civ - Citizens", "build_time_decrease" },
        { "Civ - Citizens", "civ_bonus_speed" },
        { "Cavalry - Ranged", "civ_bonus_attack" },
        { "Cavalry - Ranged", "civ_bonus_hit_points" },
        { "Cavalry - Ranged", "civ_bonus_range" },
        { "Field Cannon & AT Guns", "cost_reduction" },
        { "Field Cannon & AT Guns", "build_time_decrease" },
        { "Civ - Economy", "farming" },
    },
})
ee.add_civilization("Spain", {
    name = "spain", era = "middle_ages_to_industrial_age",
    upgrades = {
        { "Civ - General", "mountain_combat_bonus" },
        { "Civ - Economy", "farming" },
        { "Civ - Citizens", "civ_bonus_speed" },
        { "Infantry - Spear (Melee)", "civ_bonus_attack" },
        { "Infantry - Ranged", "civ_bonus_attack" },
        { "Infantry - Ranged", "civ_bonus_hit_points" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_attack" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_hit_points" },
        { "Infantry - Ranged", "build_time_decrease" },
        { "Infantry - Spear (Melee)", "civ_bonus_hit_points" },
        { "Ships - Galleys, Transports, Subs", "cost_reduction" },
        { "Infantry - Spear (Melee)", "civ_bonus_armor" },
        { "Civ - Economy", "iron_mining" },
    },
})
ee.add_civilization("France", {
    name = "france", era = "atomic_age_to_nano_age",
    upgrades = {
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_attack" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_hit_points" },
        { "Civ - Economy", "wood_cutting" },
        { "Civ - Citizens", "civ_bonus_hit_points" },
        { "Civ - Citizens", "civ_bonus_range" },
        { "Infantry - Ranged", "civ_bonus_attack" },
        { "Infantry - Ranged", "civ_bonus_range" },
        { "Field Cannon & AT Guns", "civ_bonus_range" },
        { "Field Cannon & AT Guns", "build_time_decrease" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_range" },
        { "Civ - Economy", "gold_mining" },
    },
})
ee.add_civilization("Germany", {
    name = "germany", era = "atomic_age_to_nano_age",
    upgrades = {
        { "Civ - Economy", "stone_mining" },
        { "Tanks", "civ_bonus_attack" },
        { "Tanks", "civ_bonus_hit_points" },
        { "Aircraft - Fighters", "civ_bonus_attack" },
        { "Aircraft - Fighters", "civ_bonus_hit_points" },
        { "Aircraft - Bombers", "civ_bonus_flight_time" },
        { "Aircraft - Bombers", "cost_reduction" },
        { "Tanks", "civ_bonus_armor" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_attack" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_hit_points" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_range" },
        { "Civ - Citizens", "civ_bonus_hit_points" },
        { "Aircraft - Fighters", "build_time_decrease" },
        { "Civ - Citizens", "cost_reduction" },
    },
})
ee.add_civilization("Great Britain", {
    name = "great_britain", era = "atomic_age_to_nano_age",
    upgrades = {
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_range" },
        { "Civ - Bldgs, Walls, Towers", "build_time_decrease" },
        { "Civ - Economy", "hunting_and_foraging" },
        { "Civ - Economy", "gold_mining" },
        { "Ships - Frigates, Cruisers", "civ_bonus_hit_points" },
        { "Ships - Frigates, Cruisers", "build_time_decrease" },
        { "Field Cannon & AT Guns", "civ_bonus_hit_points" },
        { "Field Cannon & AT Guns", "civ_bonus_speed" },
        { "Aircraft - Fighters", "civ_bonus_range" },
        { "Aircraft - Fighters", "build_time_decrease" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_attack" },
        { "Field Cannon & AT Guns", "civ_bonus_attack" },
        { "Ships - Frigates, Cruisers", "civ_bonus_speed" },
        { "Civ - Citizens", "civ_bonus_speed" },
        { "Aircraft - Fighters", "cost_reduction" },
    },
})
ee.add_civilization("Italy", {
    name = "italy", era = "atomic_age_to_nano_age",
    upgrades = {
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_range" },
        { "Civ - Bldgs, Walls, Towers", "build_time_decrease" },
        { "Civ - Economy", "stone_mining" },
        { "Infantry - Ranged", "cost_reduction" },
        { "Infantry - Ranged", "build_time_decrease" },
        { "Siege Weapons", "rate_of_fire" },
        { "Siege Weapons", "civ_bonus_attack" },
        { "Siege Weapons", "civ_bonus_hit_points" },
        { "Aircraft - Helicopters", "civ_bonus_range" },
        { "Aircraft - Helicopters", "civ_bonus_speed" },
        { "Aircraft - Helicopters", "build_time_decrease" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_attack" },
        { "Field Cannon & AT Guns", "civ_bonus_range" },
        { "Civ - General", "conversion_resistance" },
        { "Civ - Economy", "farming" },
    },
})
ee.add_civilization("Russia", {
    name = "russia", era = "atomic_age_to_nano_age",
    upgrades = {
        { "Civ - General", "civ_bonus_pop_cap" },
        { "Civ - Citizens", "build_time_decrease" },
        { "Infantry - Ranged", "civ_bonus_hit_points" },
        { "Infantry - Ranged", "build_time_decrease" },
        { "Siege Weapons", "area_damage" },
        { "Siege Weapons", "civ_bonus_range" },
        { "Tanks", "civ_bonus_range" },
        { "Tanks", "civ_bonus_armor" },
        { "Ships - Frigates, Cruisers", "cost_reduction" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_attack" },
        { "Civ - Economy", "fishing" },
        { "Civ - Economy", "iron_mining" },
    },
})
ee.add_civilization("United States", {
    name = "united_states", era = "atomic_age_to_nano_age",
    upgrades = {
        { "Civ - General", "civ_bonus_pop_cap" },
        { "Civ - Economy", "iron_mining" },
        { "Civ - Economy", "gold_mining" },
        { "Civ - Citizens", "civ_bonus_attack" },
        { "Ships - Battleships, Carriers", "civ_bonus_hit_points" },
        { "Aircraft - Fighters", "civ_bonus_range" },
        { "Aircraft - Fighters", "civ_bonus_flight_time" },
        { "Aircraft - Bombers", "civ_bonus_speed" },
        { "Aircraft - Bombers", "civ_bonus_flight_time" },
        { "Aircraft - Helicopters", "civ_bonus_hit_points" },
        { "Civ - Citizens", "civ_bonus_speed" },
        { "Ships - Battleships, Carriers", "civ_bonus_range" },
        { "Aircraft - Bombers", "civ_bonus_attack" },
        { "Tanks", "cost_reduction" },
        { "Civ - Bldgs, Walls, Towers", "cost_reduction" },
        { "Civ - Bldgs, Walls, Towers", "build_time_decrease" },
    },
})
ee.add_civilization("China", {
    name = "china", era = "digital_age_to_space_age",
    upgrades = {
        { "Civ - General", "civ_bonus_pop_cap" },
        { "Civ - Economy", "farming" },
        { "Civ - Citizens", "cost_reduction" },
        { "Field Cannon & AT Guns", "civ_bonus_hit_points" },
        { "Field Cannon & AT Guns", "civ_bonus_armor" },
        { "Field Cannon & AT Guns", "cost_reduction" },
        { "Aircraft - Helicopters", "civ_bonus_attack" },
        { "Aircraft - Helicopters", "civ_bonus_hit_points" },
        { "Mechs - Ultra", "civ_bonus_hit_points" },
        { "Mechs - Ultra", "civ_bonus_armor" },
        { "Mechs - Ultra", "build_time_decrease" },
        { "Aircraft - Helicopters", "build_time_decrease" },
        { "Aircraft - Fighters", "cost_reduction" },
        { "Tanks", "civ_bonus_attack" },
        { "Ships - Galleys, Transports, Subs", "civ_bonus_attack" },
    },
})
ee.add_civilization("Novaya Russia", {
    name = "novaya_russia", era = "digital_age_to_space_age",
    upgrades = {
        { "Civ - Economy", "wood_cutting" },
        { "Civ - Citizens", "civ_bonus_hit_points" },
        { "Civ - Citizens", "cost_reduction" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_hit_points" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_range" },
        { "Siege Weapons", "rate_of_fire" },
        { "Siege Weapons", "civ_bonus_hit_points" },
        { "Siege Weapons", "civ_bonus_range" },
        { "Mechs - Ultra", "civ_bonus_hit_points" },
        { "Mechs - Ultra", "cost_reduction" },
        { "Mechs - Ultra", "civ_bonus_speed" },
        { "Mechs - Combat", "civ_bonus_attack" },
        { "Mechs - Combat", "civ_bonus_range" },
        { "Mechs - Combat", "civ_bonus_speed" },
    },
})
ee.add_civilization("Rebel Forces", {
    name = "rebel_forces", era = "digital_age_to_space_age",
    upgrades = {
        { "Infantry - Ranged", "civ_bonus_attack" },
        { "Infantry - Ranged", "civ_bonus_range" },
        { "Aircraft - Bombers", "civ_bonus_hit_points" },
        { "Aircraft - Bombers", "civ_bonus_speed" },
        { "Tanks", "civ_bonus_attack" },
        { "Tanks", "civ_bonus_range" },
        { "Mechs - Combat", "civ_bonus_range" },
        { "Civ - Citizens", "build_time_decrease" },
        { "Civ - Economy", "iron_mining" },
        { "Civ - Bldgs, Walls, Towers", "civ_bonus_hit_points" },
        { "Civ - Citizens", "civ_bonus_range" },
        { "Mechs - Combat", "civ_bonus_hit_points" },
        { "Civ - General", "mountain_combat_bonus" },
    },
})
