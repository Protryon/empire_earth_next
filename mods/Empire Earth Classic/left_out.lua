-- What The Art of Conquest added.
-- Made by tools/eedata/classic.py: do not edit.

ee.epochs.space:remove()

leave_out(ambient_sound, { "Space Loop 2", "Space Loop 1", "Space Noise 3", "Space Noise 2", "Space Noise 1" })

leave_out(area_effect, {
    "Hero Morale Small Ring", "Space Wonder Morale", "Space Dock Healing 2", "Cloaking from Capitol",
    "Space Dock Healing 1",
})

leave_out(button, {
    "Rice Paddy", "Bulldog Ramsey", "Hydroponics Lab", "Oil Drum", "Egyptian Warrior", "Gallic Warrior",
    "Call For Paratroopers", "Celtic Warrior", "Statue - Iwo Jima", "Iwo Jima Hilltop", "Ambients - Carbon",
    "xSP Marius", "xSP Titus", "xSP Sulla", "Female Citizen - Nano", "Citizen - Nano", "Field Medic - WWII",
    "Cargo Truck - Ruined", "M1 Tank - Ruined", "Mech Zeus - Ruined", "Mistubishi Zero - Ruined",
    "Transport LST - Ruined", "Space Hero Upgrade Hu", "Space Hero Upgrade Khan", "Battlecry - Kwan Sun Do",
    "Hero Hu Kwan Do", "Hero Khan Sun Do", "Planetary Fighter Upgrade", "Planetary Fighter", "Roman Centurion",
    "Ambient - Ruined House", "Ambient - Ruined Tank Factory", "Ambient - Ruined Mech Factory",
    "Ambient - Ruined Temple", "Ambient - Sandbag", "Ambient - Pyramid", "Ambient - Obelisk", "Ambient - Crate",
    "Meteor Storm", "Tower - Bamboo", "Wall - Bamboo", "Sell Iron", "Sell Stone", "Sell Wood", "Sell Food", "Buy Iron",
    "Buy Stone", "Buy Wood", "Buy Food", "Conquistador Spell - Reveal", "Robotic Farm Upgrade", "Market",
    "Standard Bearer", "Wonder-Orbital Space Station", "Watchman", "Tower - Palisades", "Teleporter",
    "Japanese Flattop", "Damage Control", "Zero-G Engineer", "Quantum Theology", "Faith Healing", "Dune Patrol",
    "Mistubishi Zero", "Mitsubishi Zero (Carrier)", "Dauntless Dive Bomber", "Cloak Area", "Capital Ship Weapon",
    "SAS Explosive Bomb", "Logic Bomb", "SAS Explosive Expert", "xSP Senator", "Conscription", "Space Turret",
    "Space Fighter", "ESS Upgrade", "Riot Police", "ESS Mind Control", "Space Corvette", "Space Transport",
    "Space Carrier", "ICBM (CP)", "Missile Base (CP)", "Radio Man", "Priest Tower", "Cyber Ninja",
    "Anti Missile Battery", "Transport LST(nav)", "Scorpion", "Paratrooper Plane", "Wall - Palisades", "Catalina",
    "Spy Satellite", "Mining Unit", "xSP Pilum Attack", "xSP Roman Legionnaire", "Capital Ship", "Space Dock",
    "Space Age - Epoch", "Flaming Arrows", "Bundeswehr", "JIT Manufacturing Off", "JIT Manufacturing On",
    "Fanaticism Spell", "Paratrooper Rally Point", "Upgrade Citizen - Nano",
})

leave_out(calamity, {
    "Special Location", "Battlecry - Centurion", "Line of Sight", "Meteor Storm", "Cloaking", "Capital Ship Special",
    "Planted Explosives", "Logic Bomb", "Conscription", "Mind Control", "Pilum Attack", "FA Fire", "Flaming Arrows",
})

leave_out(civ_attribute, { "Space Fighters", "Spaceships" })

leave_out(effect, {
    "@conquistadors_civ_power_researched_8", "@epoch_nano_18", "@epoch_nano_17", "@epoch_nano_16", "@epoch_nano_15",
    "@epoch_nano_14", "@epoch_nano_13", "@epoch_nano_12", "@epoch_nano_11", "@epoch_nano_10", "@epoch_nano_9",
    "@priest_tower_researched_1", "@copper_wall_and_tower_upgrade_researched_7",
    "@copper_wall_and_tower_upgrade_researched_6", "@copper_wall_and_tower_upgrade_researched_5", "@epoch_nano_8",
    "@epoch_nano_7", "@conquistadors_civ_power_researched_7", "@conquistadors_civ_power_researched_6",
    "@conquistadors_civ_power_researched_5", "@conquistadors_civ_power_researched_4",
    "@conquistadors_civ_power_researched_3", "@conquistadors_civ_power_researched_2",
    "@conquistadors_civ_power_researched_1", "@occultism_researched_2", "@religious_resurgence_researched_3",
    "@robotic_farm_upgrade_research_3", "@robotic_farm_upgrade_research_2", "@robotic_farm_upgrade_research_1",
    "@hydroponics_researched_2", "@space_hero_upgrade_researched_warrior_3",
    "@space_hero_upgrade_researched_strategist_3", "@space_hero_upgrade_researched_warrior_2",
    "@nano_hero_2_upgrade_researched_4", "@space_hero_upgrade_researched_warrior_1",
    "@space_hero_upgrade_researched_strategist_2", "@nano_hero_1_upgrade_researched_4",
    "@space_hero_upgrade_researched_strategist_1", "@market_civ_power_researched_1", "@guardian_upgrade_researched_4",
    "@watchman_upgrade_researched_3", "@watchman_upgrade_researched_2", "@watchman_upgrade_researched_1",
    "@quantum_theology_researched_2", "@damage_control_researched_1", "@zero_g_engineer_researched_1",
    "@crusaders_civ_power_researched_18", "@paratrooper_researched_2", "@cloaking_civ_power_researched_3",
    "@missionaries_researched_3", "@printing_press_researched_3", "@cloaking_civ_power_researched_2",
    "@cloaking_civ_power_researched_1", "@epoch_space_2", "@sas_explosive_civ_power_researched_1",
    "@crusaders_civ_power_researched_17", "@knight_crusaders_upgrade_research_3", "@cyber_ninja_civ_power_researched_1",
    "@space_wall_and_tower_upgrade_researched_12", "@space_wall_and_tower_upgrade_researched_11",
    "@space_wall_and_tower_upgrade_researched_10", "@info_wall_and_tower_upgrade_researched_13",
    "@space_wall_and_tower_upgrade_researched_9", "@space_wall_and_tower_upgrade_researched_8",
    "@space_wall_and_tower_upgrade_researched_7", "@space_wall_and_tower_upgrade_researched_6",
    "@space_wall_and_tower_upgrade_researched_5", "@space_wall_and_tower_upgrade_researched_4",
    "@space_wall_and_tower_upgrade_researched_3", "@space_wall_and_tower_upgrade_researched_2",
    "@space_wall_and_tower_upgrade_researched_1", "@conscription_triggered_1", "@ess_mind_control_researched_1",
    "@missile_base_civ_power_research_2", "@missile_base_civ_power_research_1", "@flaming_arrows_researched_14",
    "@flaming_arrows_researched_13", "@flaming_arrows_researched_12", "@long_bow_flaming_upgrade_researched_3",
    "@composite_bow_flaming_upgrade_researched_4", "@composite_bow_flaming_upgrade_researched_3",
    "@simple_bowman_flaming_upgrade_researched_4", "@flaming_arrows_researched_11",
    "@simple_bowman_flaming_upgrade_researched_3", "@epoch_nano_6", "@epoch_nano_5",
    "@crusaders_civ_power_researched_4", "@crusaders_civ_power_researched_16", "@crusaders_civ_power_researched_15",
    "@longsword_crusaders_upgrade_researched_3", "@shortsword_crusaders_upgrade_researched_4",
    "@maceman_upgrade_researched_5", "@crusaders_civ_power_researched_13", "@knight_crusaders_upgrade_research_2",
    "@crusaders_civ_power_researched_12", "@crusaders_civ_power_researched_11", "@crusaders_civ_power_researched_10",
    "@crusaders_civ_power_researched_9", "@crusaders_civ_power_researched_8",
    "@longsword_crusaders_upgrade_researched_2", "@crusaders_civ_power_researched_7",
    "@crusaders_civ_power_researched_6", "@crusaders_civ_power_researched_5", "@crusaders_civ_power_researched_3",
    "@paratrooper_researched_1", "@pathfinding_civ_power_researched_2", "@pathfinding_civ_power_researched_1",
    "@flaming_arrows_researched_10", "@flaming_arrows_researched_9", "@flaming_arrows_researched_8",
    "@long_bow_flaming_upgrade_researched_1", "@composite_bow_flaming_upgrade_researched_2",
    "@flaming_arrows_researched_7", "@flaming_arrows_researched_6", "@printing_press_researched_2",
    "@missionaries_researched_2", "@indulgencies_researched_3", "@mind_control_researched_2",
    "@excommunication_researched_3", "@religious_tolerance_researched_3", "@inquisition_researched_3",
    "@epoch_renaissance_21", "@epoch_digital_33", "@epoch_bronze_59", "@epoch_renaissance_20", "@epoch_digital_32",
    "@epoch_bronze_58", "@epoch_bronze_57", "@epoch_digital_31", "@epoch_renaissance_19", "@epoch_bronze_56",
    "@epoch_digital_30", "@epoch_industrial_9", "@epoch_renaissance_18", "@epoch_bronze_55", "@epoch_renaissance_17",
    "@epoch_digital_29", "@epoch_industrial_8", "@epoch_bronze_54", "@epoch_digital_28", "@epoch_renaissance_16",
    "@epoch_bronze_53", "@flaming_arrows_researched_5", "@epoch_space_1", "@flaming_arrows_researched_4",
    "@flaming_arrows_researched_3", "@bundeswer_triggered_1", "@bundeswer_researched_1", "@emissaries_researched_3",
    "@emissaries_researched_2", "@emissaries_researched_1",
})

leave_out(event, {
    "Nano Citizen Upgrade Research", "Robotic Farm Upgrade Research", "Space Hero Upgrade Researched - Warrior",
    "Space Hero Upgrade Researched - Strategist", "Planetary Fighter Upgrade Researched", "Meteor Storm",
    "Watchman Upgrade Researched", "Market Civ Power Researched", "Damage Control Researched",
    "Zero G Engineer Researched", "Quantum Theology Researched", "Faith Healing Researched",
    "Conquistadors Civ Power Researched", "Null Event", "Cloaking Civ Power Researched",
    "SAS Explosive Civ Power Researched", "Knight (Crusaders) Upgrade Research", "Cyber Ninja Civ Power Researched",
    "Camouflage Civ Power Researched", "Space Wall and Tower Upgrade Researched", "Conscription Triggered",
    "ESS Mind Control Researched", "Missile Base Civ Power Research", "Priest Tower Researched",
    "Long Bow (Flaming) Upgrade Researched", "Composite Bow (Flaming) Upgrade Researched",
    "Simple Bowman (Flaming) Upgrade Researched", "LongSword (Crusaders) Upgrade Researched",
    "ShortSword (Crusaders) Upgrade Researched", "Crusaders Civ Power Researched", "Paratrooper Researched",
    "Pathfinding Civ Power Researched", "Epoch Space", "Flaming Arrows Researched", "Bundeswer Researched",
    "Bundeswer Triggered", "Emissaries Researched",
})

leave_out(family, { "Tower - Space Turret", "Space Corvette", "Space Fighter", "Spaceship", "ICBM" })

leave_out(graphic_effect, {
    "Space Wonder Big Screen Flash", "Space Wonder Explosion", "Explosion Combo with Flash Small",
    "Space Screen Flash Small", "Space Full Grand Explosion", "Space Shockwave & Screen Flash",
    "Space Screen Flash Explo", "Market Ticket Tape", "Sparks for Venting Spew", "Laser - DBOD",
    "Shockwave for Spaceships", "Explosion Combo with Shockwave", "Explosion - Underwater",
    "Space Damage Venting Spewer", "(Unused) Space Damage Venting Spew Plume", "Impact Sparks that Track Unit",
    "Space Wall Energy Wall", "Space Gate Energy Wall", "Space Citizen Logging Beam", "Impact Sparks for Mining Beam",
    "Space Citizen Mining Beam", "BattAmb - Shell Hole Nuclear", "BattAmb - Blood Stain 1", "BattAmb - Shell Hole 1",
    "BattAmb - Blood Stain 3", "BattAmb - Blood Stain 2", "BattAmb - Shell Hole 3", "BattAmb - Shell Hole 2",
    "BattAmb - Blood Stain 1 or 2 or 3", "BattAmb - Scorch Mark", "BattAmb - Shell Hole 1 or 2 or 3",
    "Logic Bomb Freezup Particle", "Logic Bomb Building Freezup", "Priest Tower Smoke Generator", "Priest Tower Smoke",
    "Cloaking Capitol Effect", "Fanaticism Effect", "Capital ship Pulse Ball", "Laser - Space Transports",
    "Spacefighter Pulse Ball", "Laser - Space Turrets", "Laser - Corvette", "Priest Tower Swirl Effect",
    "Laser - Capital ship", "Rally Flag - Paratrooper",
})

leave_out(graphic, {
    "Oil Drum - 2", "Radio Man", "Hydroponics Lab", "Cloaking Plane Effect", "Oil Drum - 1", "Market Effect",
    "Carbon - Rock 12", "Carbon - Rock 11", "Carbon - Rock 10", "Laser - DBOD", "Carbon - Rock 7", "Carbon - Rock 9",
    "Carbon - Rock 8", "Carbon - Rock 6", "Carbon - Rock 5", "Carbon - Rock 4", "Shockwave for Spaceships",
    "Spaceship Damage Venting Spew", "x Colony Ship", "x Statue - Iwo Jima", "Hero Bulldog Ramsey", "x Senator",
    "x Sulla", "x Titus", "x Marius", "2D Spacefighter Plasma Pulse Ball", "Space Damage Venting Spew Sparks",
    "Rice Paddy", "Iwo Jima Hilltop", "Field Medic - WWII", "Yamato Capital Ship", "Space Energy Gate",
    "Fallow Farm - Space", "Farm - Space", "Granary Improved - Space", "Granary - Space",
    "Space Citizen Mining Beam Impact Sparks", "Cargo Truck Ruined", "M1 Tank - Ruined", "Mitsubishi Zero - Ruined 2",
    "Mitsubishi Zero - Ruined 1", "Mech Zeus - Ruined 2", "Mech Zeus - Ruined 1", "Transport LST - Ruined",
    "Laser - Space Citizen Mining Beam", "Hero 15  Hu Kwan Do - Warrior", "Hero 15 Khan Sun Do - Strategist",
    "Orbital Space Station", "Planetary Fighter", "Roman Centurion", "House - Ruined", "Tank Factory - Ruined",
    "Mech Factory - Ruined", "Temple - Ruined", "Ambient - Sandbag_02", "Ambient - Sandbag_01", "Ambient - Pyramid",
    "Ambient - Obelisk", "Ambient - Crate", "Wall Connector - Space", "Wall Connector - Bamboo", "Tower - Bamboo",
    "Gate - Bamboo", "Wall - Bamboo", "Market", "Battlefield Ambient - Blood Stain 3",
    "Battlefield Ambient - Shell Hole 3", "Battlefield Ambient - Blood Stain 2", "Standard Bearer",
    "Swamp Scum - Ambient", "Tall Grass 2 - Ambient", "Swamp Bush - Ambient", "Battlefield Ambient - Shell Hole 2",
    "Battlefield Ambient - Blood Stain 1", "Battlefield Ambient - Scorch Mark 1", "Tree - Mangrove", "Tree - Banyan",
    "Tree - Bamboo", "Watchman", "Gate - Space", "Wall - Space", "Tower - Space", "Battlefield Ambient - Shell Hole 1",
    "Tower - Palisade", "Gate - Palisades", "Logic Bomb Freezup Particle", "Japanese Flattop",
    "Smoke Puff - Priest Tower", "Pulse - Capital Ship Special Weapon", "Pulse - Space Fighter Weapon",
    "Laser - Space Turret", "Dune Patrol", "Space Turret", "Mitsubishi Zero - Ruined 3", "Mitsubishi Zero",
    "Dauntless Dive Bomber", "Laser - Space Transport", "Sherman Tank - Flamethrower", "Gov Center - Space",
    "Carbon - Rock 3", "Carbon - Rock 2", "Laser - Corvette", "Sas Explosive Expert",
    "Epoch Info UI Background with Carbon", "Priest Tower Swirl", "Short Sword", "Space Fighter", "Space Corvette",
    "Gallic Warrior", "Laser - Capital ship", "Riot Police", "Space Transport", "Carbon - Rock 1", "Missile Base (CP)",
    "Space Carrier", "Flaming Arrow", "Priest Tower", "Cyber Ninja", "Female Citizen - Nano", "Citizen - Nano",
    "Celtic Warrior", "Egyptian Warrior", "Anti Missile Battery", "Transport LST", "Scorpion",
    "Wall Connector - Palisades", "Wall - Palisades", "Spy Satellite", "Catalina", "Mining Unit", "Space Capital Ship",
    "Space Dock", "House - Space",
})

leave_out(unit, {
    "x Colony Ship", "b  FTL Research Center", "x Statue - Iwo Jima Memorial", "Hero Bulldog Ramsey (Morale)",
    "x Roman Senator", "x Titus Labenius", "x Sulla", "Carbon - Rock 10", "Artillery Shell - Underwater",
    "Carbon - Rock 9", "Carbon - Rock 8", "Carbon - Rock 7", "Carbon - Rock 6", "Carbon - Rock 5", "Carbon - Rock 4",
    "Res - Rice Paddy", "Iwo Jima Hilltop", "Field Medic WWII", "x Capital Ship Yamato", "Space Fallow Farm",
    "b  Robotic Farm", "Amb - Ruined M1 Tank", "Amb - Ruined Cargo Truck", "Amb - Ruined Zero 2", "Amb - Ruined Zero 1",
    "Amb - Ruined Mech Zeus 2", "Amb - Ruined Mech Zeus 1", "Amb - Ruined LST", "h2 - 15 Hu Kwan Do (Warrior)",
    "h1 - 15 Khan Sun Do (Strategist)", "a Fighter15 Planetary Fighter", "x Roman Centurion", "Amb - Ruined House",
    "Amb - Ruined Temple", "Amb - Ruined Cyber Factory", "Amb - Ruined Tank Factory", "Ambient - Sandbag_02",
    "Ambient - Sandbag_01", "b  Pyramid", "Ambient - Obelisk", "Ambient - Crate", "Meteor", "b  Gate - Bamboo",
    "b  Wall - Bamboo", "b  Guard Tower - Bamboo", "b  Market (CP)", "x Standard Bearer", "w  Orbital Space Station",
    "x BIG Mining Unit", "x Expensive University", "h Greek Captain", "h Lt. Stock", "Amb - Swamp Scum",
    "Amb - Tall Grass 2", "Amb - Swamp Bush", "Tree [Mangrove]", "Tree [Banyan]", "Tree [Bamboo]", "Inf15 - Watchman",
    "b  Teleporter", "b  Guard Tower - Palisades", "b  Gate - Palisades", "s11 Japanese Flattop Carrier",
    "Tank15 Dune Patrol", "a Strafe Fighter11 Zero", "a Carrier Fighter11 Zero", "a Carrier Fighter11 Dauntless",
    "Space Fighter Weapon", "Capital Ship Special Weapon", "Tank11 Sherman - Flamethrower", "Carbon - Rock 3",
    "Carbon - Rock 2", "Bomb for SAS Explosive Expert", "h2-5 Julius Caesar (Morale, Conscript)",
    "Inf10 - SAS Explosive Expert", "b  Space Turret", "x Gallic Warrior", "b  AA15 Missile Tower", "b  Gate - Space",
    "b  Wall - Space", "b  Guard Tower - Space", "w  Future Research Sentinel", "Carbon - Rock 1",
    "h Marius (heal, conscript)", "x Senator", "Sp15 - Space Fighter", "Sp15 - Space Corvette",
    "Sp15 - Space Transport", "Sp15 - Space Carrier", "x Riot Police", "b  Priest Tower", "Inf10 - Radio Man",
    "cp ICBM", "cp Missile Base", "Inf15 - Cyber Ninja", "x Celtic Warrior", "x Egyptian Warrior",
    "Cav06 - Knight(Crusader)", "Cav04 - Bronze Spear Cavalry(Crusader)", "Inf06 - LongSword(Crusader)",
    "Inf04 - Short Sword(Crusader)", "14 Anti Missile Battery", "Pilum", "s11 LST Transport", "Gun Spear04 Scorpion",
    "a Paratrooper Plane", "b  Wall - Palisades", "spc Spy Satellite", "Tank15 Mining Unit",
    "Arch06 - Long Bow(Flaming)", "x04 Roman Legionnaire", "a Catalina", "Sp15 - Capital Ship",
    "Arch05 - Composite Bow(Flaming)", "b  Space Dock", "x House - Space", "Arch03 - Simple Bowman(Flaming)",
    "Flaming Arrow", "Emissary", "Carbon - Rock 12", "Carbon - Rock 11", "Amb - Hydroponics Lab", "x General Buta Kwai",
    "Amb - Ruined Zero 3", "Amb - Oil Drum 2", "Amb - Oil Drum 1",
})

leave_out(premade_civ, {
    "@korea", "@japan", "@rebel_forces", "@novaya_russia", "@china", "@united_states", "@russia", "@italy",
    "@great_britain", "@germany", "@france", "@spain", "@ottoman_empire", "@kingdom_of_italy", "@franks", "@england",
    "@austria", "@kingdom_of_israel", "@carthage", "@byzantine_rome", "@babylon", "@assyrian_empire",
    "@classical_greece",
})

leave_out(sound, {
    "New Arrow Sound", "Space Citizen Chop", "Bv2 - I obey", "Bv2 - as you wish", "Bv1 - your will",
    "Bv1 - yes my khan", "Hv2 - dynasty", "Hv2 - it is done", "Hv1 - to the stars", "Hv1 - my future",
    "Kv2 - I cannot fail", "Kv2 - it shall be so", "Kv1 - my destiny", "Kv1 - ancestors", "Space Citizen Death",
    "EES Mind Control", "Space Ambient 5", "Space Ambient 4", "Space Noise 3", "Space Noise 2", "Space Noise 1",
    "Space Citizen Shooting Sound", "Space Citizen Mining Sound", "Space Citizen Burp 4", "Space Citizen Burp 3",
    "Space Citizen Burp 2", "Space Citizen Burp 1", "Slavery", "Watch - Your command", "Watch - Sir",
    "Watch - Sir yes sir", "Watch - Awaiting orders", "Logic Bomb", "Priest Tower Convert", "Meteor",
    "Cloaking Capitol", "Insurance collected", "Cnv2 - hai", "Cnv2 -  assassination software",
    "Cnv1 - elimination matrix", "Cnv1 - ghost machine", "space transport movement", "space corvette movement",
    "space capital movement", "space carrier movement", "space fighter movement", "Radv2 - I read you", "Radv2 - Over",
    "Radv1 - Roger", "Radv1 - Msg received", "Sasv2 - Just give the word", "Sasv1 - Affirmative", "Sasv1 - I'm on it",
    "Cv2 - veni, vidi, vici", "Cv1 - the legion obeys", "Cv1 - all glory", "Sbv2 - proconsul",
    "Sbv1 - protect the standard", "Sbv1 - cohort, forward", "Lev2 - at your service", "Lev1- forward, the frontier",
    "Lev1 - to Illysium", "Lv2 - ready to deploy", "Lv2 - all hands ready", "Lv1 - with all speed",
    "Lv1 - let's give 'em hell", "Pv2 - primed and prepped", "Pv2- on your word", "Pv1- here goes nothin'",
    "Pv1 - geronimo", "Sv2 - fueled and ready", "Sv2 - into the unkown", "Sv2 - all hands to stations",
    "@sv2_standing_by_2", "Sv2 - reporting in", "Sv2 - ready flight deck", "Sv2 - cargo bays locked",
    "Sv2 - give me a target", "Sv2 - general quarters", "@sv2_standing_by", "Sv2 - ready weapons",
    "Sv2 - captain to the bridge", "Sv1 - scanning area", "Sv1 - fire thrusters", "Sv1- got it",
    "Sv1- all systems green", "Sv1 - order received", "Sv1 - aye aye sir", "Sv1- ready to go", "Sv1- affirmative",
    "Sv1- lay in a course", "Sv1- Roger that", "Sv1- engines to full", "Sv1- engage", "space dock create",
    "space object explosion2", "space object explosion", "planetary defense turret", "orbital space station creation",
    "market select sound", "market command sound", "market creation sound", "priest tower selection sound",
    "priest tower creation sound", "spy satellite creation", "space vessel creation sound", "missile base create",
    "Mv1 - countdown", "Mv1 - codes received", "Zv2 - what'ja want this time", "Zv2 - ain't I done enough already",
    "Zv1 - moving to position", "Zv1 - you want me to go where?", "Ev2 - yes my khan?", "Ev1 - deliver your terms",
    "Ev1 - greetings", "Rv2 -  riot officer reporting", "Rv1 -  move along", "Rv1 - will of state",
})

leave_out(technology, {
    "sp Capital Ship Yamato", "b  Farm - Robotic", "Robotic Farm Upgrade", "Space Hero Khan Sun Do Upgrade",
    "Space Hero Khan Sun Do", "Space Hero Hu Kwan Do Upgrade", "Space Hero  Hu Kwan Do", "a  15 Planetary Fighter",
    "w Orbital Space Station", "Watchman Upgrade", "Inf15 - Watchman", "b  Teleporter", "Damage Control",
    "Zero G Engineer", "Quantum Theology", "Faith Healing", "Dune Patrol", "w Future Research Sentinel",
    "Capital Ship Weapon", "Logic Bomb (Cyber Ninja Ability)", "AA15 - Missile Tower", "b Gate - Space",
    "b Wall - Space", "b Tower - Space", "Space Wall and Tower Upgrade", "sp Space Fighter", "b Space Turret",
    "sp Space Corvette", "sp Space Transport", "sp Space Carrier", "Cyber Ninja", "x Large Mining Unit",
    "sp Mining Unit", "sp Capital Ship", "b Space Dock", "x Colony Ship", "b FTL Research Center",
    "Upgrade to Nano Citizen", "ESS Mind Control Technology", "Mind Control (Riot Police Ability)", "sp Riot Police",
    "Anti Missile Battery", "xsp Expensive University", "cp ICBM", "cp Missile Base", "sp Spy Satellite",
    "h Bulldog Ramsey", "Field Medic - WWII", "x Japanese Flattop", "a carrierfighter11 Zero",
    "a carrierfighter11 Dauntless", "a strafefighter11 Zero", "Tank10 Sherman Flamethrower", "s11 Transport LST",
    "Paratrooper Rally Point", "Paratrooper Plane", "b Tower - Bamboo", "b Wall - Bamboo", "Call For Paratroopers",
    "SAS Explosive Bomb", "Inf10 - SAS Explosive Expert", "Inf10 - Radio Man", "Market (CP) Building", "x Lt. Stock",
    "Bundeswehr Upgrade", "a  Catalina", "Conquistadors Spell", "Knight Upgrade (Crusaders)",
    "LongSword Upgrade (Crusaders)", "Long Bow (Flaming)  Upgrade", "Cav06 - Knight(Crusader)",
    "Arch06 - Long Bow(Flaming)", "Inf06 - LongSword(Crusader)", "Composite Bow (Flaming) Upgrade",
    "h Julius Caesar (Conscript)", "Arch05 - Composite Bow(Flaming)", "Conscription Upgrade", "b Gate - Bamboo",
    "x Pilum Attack", "fld Wpn04 -  Scorpion", "ShortSword Upgrade(Crusaders)", "xSP04 Roman Legionnaire",
    "Cav04 - Bronze Cavalry - Spear(Crusader)", "Inf04 - Short Sword(Crusader)", "Roman Centurion", "x Gallic Warrior",
    "x Egyptian Warrior", "x  Celtic Warrior", "b Gate - Palisades", "b Tower - Palisades", "b Wall - Palisades",
    "Simple Bowman(Flaming)  Research", "Arch03 - Simple Bowman(Flaming)", "x Standard Bearer", "x Quintus - Battlecry",
    "x Gaius Marius - Battlecry", "x Centurion - Battlecry", "x Titus Labenius - Battlecry", "x Roman Senator",
    "h Titus", "h Sulla", "Khan Sun Do  - Battlecry", "Conscription Spell", "(Marius)", "Senator", "x Greek Captain",
    "(SP House - Space)", "Meteor Storm", "Market Civ Power", "Cloaking Effect Civ Power", "Cloaking Effect",
    "SAS Explosive Civ Power", "Expansionism Civ Power", "Cyber Ninja Civ Power", "Camouflage Civ Power",
    "Missile Base Civ Power", "Priest Tower", "Priest Tower Civ Power", "Crusaders Civ Power", "Paratrooper Civ Power",
    "Pathfinding Civ Power", "Flaming Arrows", "Flaming Arrows Civ Power", "Bundeswehr Civ Power", "Emissary Civ Power",
    "Emissary Upgrade", "Conquistadors Civ Power",
})

leave_out(terrain, {
    "Mars - Water", "Mars - Striations", "Mars - Snow Glacier", "Mars - Red Volcanic", "Mars - Red Rocky",
    "Mars - Orange Rocky", "Mars - Lava Flow", "Mars - Glacier", "Mars - Brown Craters", "Mars - Sand Dunes",
    "Mars - Red Craters", "Mars - Polar Cap", "Mars - Ice Cliff", "Space",
})

leave_out(terrain_type, {
    "Space", "Mars - Water", "Mars - Striations", "Mars - Snow Glacier", "Mars - Red Volcanic", "Mars - Red Rocky",
    "Mars - Orange Rocky", "Mars - Lava Flow", "Mars - Glacier", "Mars - Brown Craters", "Mars - Sand Dunes",
    "Mars - Red Craters", "Mars - Polar Cap", "Mars - Ice Cliff",
})

leave_out(unit_set, {
    "Civ - Space Fighters", "Civ - Spaceships", "Resources", "Civ - Infantry Spear/Melee 2", "Archers - Fire",
    "Gates - Stone", "Towers - Stone", "Walls Towers Gates  Stone", "Camouflage Units 3", "Camouflage Units 2",
    "Camouflage Units", "Pathfinding Units 3", "Pathfinding Units 2", "Fanaticism Units 3", "Fanaticism Units 2",
    "Pathfinding Units 1", "Conquistadors", "Space Fighters", "Spaceships", "Medics4", "AI - Undesirable Units -Space",
    "Booby Traps", "Paratrooper Bombers", "Booby Trap Detectors", "Valid Dead Citizen", "Fanaticism Units",
    "Space Dock Repair",
})

leave_out(upgrade, {
    "Anti Missile Battery", "Cyber Ninja", "Space Planet Fighter", "Spaceship Transport", "Spaceship Carrier",
    "Spaceship Corvette", "Spaceship Capital",
})

ee.leave_out_maps { "Earth", "Large Planets", "Mars", "Small Planets", "Tournament Planets" }

leave_out(civ_power, {
    "Flaming Arrows", "Slavery", "Priest Tower", "Crusaders", "Fanaticism", "Emissaries", "Exploration", "Insurance",
    "Metallurgy", "Advanced Mining", "Pathfinding", "Camouflage", "Bundeswehr", "SAS", "Paratroopers", "Market",
    "Cyber Ninja", "Missile Base", "Cloaking", "Adaptation", "Expansionism", "Conquistadors",
    "Just In Time Manufacturing",
})
