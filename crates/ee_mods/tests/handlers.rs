//! The handlers of events, the properties and `ee.player`, over a game made up for the tests.

use ee_data::mod_commands::{CommandValue, ModCommand};
use ee_data::mod_events::{PropertyOf, ScriptValue, SimEvent, ViewEvent};
use ee_data::traits::{LayerChoice, LayerMode, TextureLayer};
use ee_mods::{load, strings, Change, Game, GameKind, Handlers, Loaded, Options, PlayerFacts, PlayerNumber};
use ee_mods::{Answered, Machine, Part, Resource, SoundCounts, Sounds, TechnologyFacts};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ScriptValue::{Nil, Number, Whole, YesNo};

/// Loads the mods: each one's folder, the lines of its mod.ini and its main.lua.
fn run(test: &str, mods: &[(&str, &str, &str)]) -> Loaded {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("handlers").join(test);
    let _ = fs::remove_dir_all(&root);
    for (folder, ini, lua) in mods {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join("mod.ini"), format!("[Mod]\nid={folder}\nversion=1\nDefaultOn=1\n{ini}\n"))
            .unwrap();
        fs::write(root.join(folder).join("main.lua"), lua).unwrap();
    }
    let db: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
    let base: ee_mods::Source =
        Arc::new(move |name| ["yaml", "csv"].iter().find_map(|ext| fs::read(db.join(format!("{name}.{ext}"))).ok()));
    let options = Options {
        mods: root,
        order: Vec::new(),
        language: strings::ENGLISH,
        game_text: Arc::new(|_| None),
        media: None,
        game_ai: None,
        skip_unsupported: false,
    };
    load(&base, &options).unwrap()
}

fn start(loaded: &Loaded) -> Handlers {
    assert!(loaded.left_out.is_empty(), "{:?}", loaded.log);
    loaded.scripts.as_ref().expect("a mod has handlers").start(Part::Simulation).unwrap()
}

/// Two players, 0 and 1. Its technology 77 calls the handlers when it is researched.
struct Fake<'a> {
    loaded: &'a Loaded,
    handlers: Option<&'a Handlers>,
    values: RefCell<BTreeMap<(usize, i64), ScriptValue>>,
    changes: RefCell<Vec<(u32, Change)>>,
    gold: Cell<i64>,
}

impl<'a> Fake<'a> {
    fn new(loaded: &'a Loaded, handlers: Option<&'a Handlers>) -> Self {
        let (values, changes) = Default::default();
        Fake { loaded, handlers, values, changes, gold: Cell::new(100) }
    }

    fn call(&self, event: SimEvent, args: &[ScriptValue], answer: Option<ScriptValue>) -> Option<ScriptValue> {
        self.handlers.unwrap().call(self, event, args, answer)
    }

    fn value(&self, name: &str, owner: i64) -> ScriptValue {
        let at = self.loaded.properties.iter().position(|p| p.name == name).unwrap();
        self.property(at, owner)
    }
}

impl Game for Fake<'_> {
    fn kind(&self) -> GameKind {
        GameKind::RandomMap
    }
    fn player(&self, player: PlayerNumber) -> Option<PlayerFacts> {
        (player.0 < 2).then(|| PlayerFacts { civilization: "Mine".into(), premade: None, computer: true, epoch: 3 })
    }
    fn tags(&self, _: PlayerNumber) -> Vec<String> {
        vec!["great_britain".into(), "Island Nation".into()]
    }
    fn technology(&self, _: PlayerNumber, technology: i32) -> Option<TechnologyFacts> {
        (technology < 100).then_some(TechnologyFacts { researched: false, shown: true, available: technology == 7 })
    }
    fn resource(&self, _: PlayerNumber, resource: Resource) -> i64 {
        if resource == Resource::Gold {
            self.gold.get()
        } else {
            0
        }
    }
    fn change(&self, player: PlayerNumber, change: Change) -> Result<bool, String> {
        self.changes.borrow_mut().push((player.0, change.clone()));
        match change {
            Change::Spend([0, 0, 0, gold, 0]) if i64::from(gold) <= self.gold.get() => {
                self.gold.set(self.gold.get() - i64::from(gold));
            }
            Change::Spend(_) => return Ok(false),
            Change::Research(77) => {
                self.call(SimEvent::ResearchCompleted, &[Whole(player.0.into()), Whole(77)], None);
            }
            Change::Research(78) => return Err("the technology is obsolete".into()),
            _ => {}
        }
        Ok(true)
    }
    fn watching(&self) -> Option<PlayerNumber> {
        Some(PlayerNumber(0))
    }
    fn panel_age(&self) -> Option<u32> {
        None
    }
    fn send(&self, _: &str, _: &str, _: Vec<CommandValue>) -> Result<bool, String> {
        Ok(false)
    }
    fn property(&self, property: usize, owner: i64) -> ScriptValue {
        let kept = self.values.borrow().get(&(property, owner)).copied();
        kept.unwrap_or(self.loaded.properties[property].default)
    }
    fn set_property(&self, property: usize, owner: i64, value: ScriptValue) -> Result<(), String> {
        self.values.borrow_mut().insert((property, owner), value);
        Ok(())
    }
}

#[test]
fn a_question_goes_from_handler_to_handler() {
    let loaded = run(
        "questions",
        &[
            (
                "one",
                "",
                r#"
                ee.on("damage_dealt", function(unit, target, damage) return damage * 2 end)
                ee.on("damage_dealt", function(unit, target, damage) if target == 9 then return "5" end end)
                ee.on("damage_dealt", function(unit, target, damage) if target == 8 then return damage / 4 end end)
                ee.on("conversion_chance", function(priest, target, chance) return chance / 0 end)
                ee.on("command_marker", function(unit, command, shown) return not shown end)"#,
            ),
            (
                "two",
                "",
                r#"
                ee.on("damage_dealt", function(unit, target, damage) if unit == 5 then return damage + 1 end end)
                ee.on("damage_dealt", function(unit, target, damage) if unit == 6 then return 1 << 40 end end)"#,
            ),
        ],
    );
    let handlers = start(&loaded);
    let game = Fake::new(&loaded, Some(&handlers));
    let damage = |unit, target, damage| {
        game.call(SimEvent::DamageDealt, &[Whole(unit), Whole(target)], Some(Whole(damage))).unwrap()
    };
    assert_eq!(damage(5, 1, 10), Whole(21));
    assert_eq!(damage(6, 1, 10), Whole(20));
    assert_eq!(handlers.take_log().len(), 1);
    // a text of digits and a fraction are no whole numbers, and the answer stays
    assert_eq!(damage(1, 9, 10), Whole(20));
    assert_eq!(damage(1, 8, 5), Whole(10));
    assert_eq!(damage(1, 8, 8), Whole(4));
    // (the two failed the same way: told once)
    let log = handlers.take_log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("one: its handler of damage_dealt failed: it answered something that is not a whole"));
    assert_eq!((damage(1, 9, 10), handlers.take_log().len()), (Whole(20), 0));
    let chance = game.call(SimEvent::ConversionChance, &[Whole(1), Whole(2)], Some(Number(0.5)));
    assert_eq!((chance, handlers.take_log().len()), (Some(Number(0.5)), 1));
    let shown = game.call(SimEvent::CommandMarker, &[Whole(1), Whole(0)], Some(YesNo(true)));
    assert_eq!(shown, Some(YesNo(false)));
}

#[test]
fn the_unit_limits_follow_the_steps_that_mods_answer() {
    let lua = r#"
        ee.on("unit_limit_step", function(limit, step)
            if limit >= 200 then return step * 4 end
            if limit == 150 then return 0 end
            if limit == 100 then return ee.player(0).epoch end
        end)
        ee.on("can_buy_civ_attribute", function(player, category, allowed) return allowed and category ~= 3 end)
    "#;
    let loaded = run("unit_limits", &[("one", "", lua)]);
    let handlers = start(&loaded);
    // (no game runs yet, so there is no player to read, and a step of 0 would never end)
    assert_eq!(handlers.unit_limits(50..=700, 50), [50, 100, 150, 200, 400, 600]);
    let log = handlers.take_log();
    assert!(log.len() == 2 && log[1].contains("the step 0"), "{log:?}");
    let game = Fake::new(&loaded, Some(&handlers));
    let may = |category, so_far| {
        game.call(SimEvent::CanBuyCivAttribute, &[Whole(1), Whole(category)], Some(YesNo(so_far))).unwrap()
    };
    assert_eq!([may(2, true), may(3, true), may(2, false)], [YesNo(true), YesNo(false), YesNo(false)]);
}

#[test]
fn properties_keep_their_type_and_only_the_simulation_writes_them() {
    let loaded = run(
        "properties",
        &[
            (
                "one",
                "",
                r#"
                ee.properties.unit { charge = 0, blessed = false }
                ee.properties.player { score = 0 }
                ee.properties.game { speed = 1.0, wave = 1 }
                ee.on("unit_placed", function(unit)
                    local u = ee.properties.unit[unit]
                    u.charge = u.charge + 3
                    u.blessed = true
                    ee.properties.game.speed = 2
                    assert(math.type(ee.properties.game.speed) == "float" and ee.properties.game.wave == 1)
                end)
                ee.on("unit_removed", function(unit) ee.properties.unit[unit].charge = 1.5 end)
                ee.on("unit_killed", function(unit, killer)
                    assert(killer == nil)
                    ee.properties.player[1].score = true
                end)
                ee.on("tick_end", function() ee.properties.game.wave = 1 << 31 end)
                ee.on("game_started", function() ee.properties.unit[1].range = 1 end)
                ee.on("tech_cost", function(player, tech, resource, cost)
                    ee.properties.game.wave = 9
                    return 1
                end)"#,
            ),
            ("two", "", r#"ee.properties.unit { charge = 7 } ee.on("tick_end", function() end)"#),
        ],
    );
    let names: Vec<_> = loaded.properties.iter().map(|p| (p.owner.as_str(), p.of, p.name.as_str())).collect();
    let [unit, player, whole_game] = PropertyOf::ALL;
    let of_one = [(unit, "blessed"), (unit, "charge"), (player, "score"), (whole_game, "speed"), (whole_game, "wave")];
    let want: Vec<_> = of_one.iter().map(|(of, name)| ("one", *of, *name)).chain([("two", unit, "charge")]).collect();
    assert_eq!(names, want);
    let handlers = start(&loaded);
    let game = Fake::new(&loaded, Some(&handlers));
    game.call(SimEvent::UnitPlaced, &[Whole(4)], None);
    game.call(SimEvent::UnitPlaced, &[Whole(4)], None);
    assert!(handlers.take_log().is_empty());
    assert_eq!((game.value("charge", 4), game.value("charge", 5)), (Whole(6), Whole(0)));
    assert_eq!((game.value("blessed", 4), game.value("speed", 0)), (YesNo(true), Number(2.0)));
    let refused = [
        (SimEvent::UnitRemoved, vec![Whole(4)], "charge is given something that is not a whole number"),
        (SimEvent::UnitKilled, vec![Whole(4), Nil], "score is given something that is not a whole number"),
        (SimEvent::TickEnd, vec![], "wave is given a whole number outside"),
        (SimEvent::GameStarted, vec![], "no property \"range\" of a unit (it has: blessed, charge)"),
    ];
    for (event, args, why) in refused {
        game.call(event, &args, None);
        let log = handlers.take_log();
        assert!(log.len() == 1 && log[0].contains(why), "{log:?}");
    }
    let cost = game.call(SimEvent::TechCost, &[Whole(1), Whole(7), Whole(2), Whole(50)], Some(Whole(50)));
    assert_eq!((cost, game.value("wave", 0)), (Some(Whole(50)), Whole(1)));
    assert!(handlers.take_log()[0].contains("the interface asks that question too"));
    assert_eq!((game.value("charge", 4), game.value("score", 1)), (Whole(6), Whole(0)));
}

#[test]
fn a_player_is_read_and_changed() {
    let loaded = run(
        "player",
        &[(
            "one",
            "",
            r##"
            ee.trait("riders", { tags = { "nomads" }, replace_unit = { "h1-4 Alexander the Great (heal)", "s08 Imperial Battleship" } })
            ee.on("player_tick", function(n)
                local p = ee.player(n)
                assert(ee.player(2) == nil and ee.game.kind == "random_map")
                assert(p.civilization == "Mine" and p.premade == nil and p.computer and p.epoch == 3)
                assert(#p.tags == 2 and p.tags[1] == "great_britain" and p:has_tag("Great Britain"))
                assert(p:has_tag("island_nation") and not p:has_tag("nomads"))
                assert(p:available(7) and not p:available(8) and p:tech_shown(8) and not p:researched(7))
                assert(p:resource("gold") == 100 and p:resource("food") == 0)
                assert(p:spend { gold = 60 } == true and p:spend { gold = 60 } == false)
                p:hide_tech(5)
                p:show_tech(5)
                p:research(77)
                p:research(ee.epochs.bronze)
                p:convert_units("h1-4 Alexander the Great (heal)", unit "s08 Imperial Battleship")
                p:convert_units(3, 4)
                p:add_tag("Nomads")
                p:give_trait("Riders")
                p:replace_unit("h1-4 Alexander the Great (heal)", 9)
                p:texture_layer("Skin", { color = "#8d5524", units = { "s08 Imperial Battleship" },
                    from = ee.epochs.bronze, to = ee.epochs.dark })
                p:texture_layer("cloth", { color = { 1, 2, 3 }, mode = "paint" })
                p:texture_layer("skin", false)
                p:texture_layer("skin")
            end)
            ee.on("research_completed", function(n, id) ee.log(n, id) end)
            ee.on("unit_placed", function() ee.player(1):research(78) end)
            ee.on("unit_removed", function() ee.player(1):researched(500) end)
            ee.on("unit_completed", function() ee.player(1):spend { silver = 1 } end)
            ee.on("tick_end", function() ee.player(1):texture_layer("skin", 5) end)
            ee.on("game_saving", function() ee.player(1):give_trait("walkers") end)
            ee.on("age_gate", function(player) ee.player(player):research(5) end)"##,
        )],
    );
    let handlers = start(&loaded);
    let game = Fake::new(&loaded, Some(&handlers));
    game.call(SimEvent::PlayerTick, &[Whole(1)], None);
    assert_eq!(handlers.take_log(), ["one: 1\t77"]);
    let changes: Vec<_> = game
        .changes
        .take()
        .into_iter()
        .map(|(player, change)| {
            assert_eq!(player, 1);
            change
        })
        .collect();
    let (from, to) = match changes[6] {
        Change::ConvertUnits { from, to } => (from, to),
        _ => panic!("{changes:?}"),
    };
    assert!(from > 0 && to > 0 && from != to);
    let want = [
        Change::Spend([0, 0, 0, 60, 0]),
        Change::Spend([0, 0, 0, 60, 0]),
        Change::ShowTechnology { technology: 5, shown: false },
        Change::ShowTechnology { technology: 5, shown: true },
        Change::Research(77),
        Change::Research(3),
        Change::ConvertUnits { from, to },
        Change::ConvertUnits { from: 3, to: 4 },
        Change::AddTag("Nomads".into()),
        Change::GiveTrait("one/riders".into()),
        Change::ReplaceUnit { from, to: 9 },
    ];
    assert_eq!(changes[..want.len()], want);
    let layer = |name: &str, mode, color, units, epochs| {
        let laid = LayerChoice::Laid(TextureLayer { name: name.into(), mode, color: Some(color), units, epochs });
        Change::TextureLayer { name: name.into(), choice: laid }
    };
    let want = [
        layer("skin", LayerMode::Recolor, [0x8d, 0x55, 0x24], vec![to], vec![3, 4]),
        layer("cloth", LayerMode::Paint, [1, 2, 3], Vec::new(), (0..=14).collect()),
        Change::TextureLayer { name: "skin".into(), choice: LayerChoice::Hidden },
        Change::TextureLayer { name: "skin".into(), choice: LayerChoice::Declared },
    ];
    assert_eq!(changes[11..], want);
    let refused = [
        (SimEvent::UnitPlaced, "player:research(): the technology is obsolete (the handler of unit_placed)"),
        (SimEvent::UnitRemoved, "player:researched(500): the player has no technology of that id"),
        (SimEvent::UnitCompleted, "no resource \"silver\""),
        (SimEvent::TickEnd, "takes a table, false (none) or nil"),
        (SimEvent::GameSaving, "no trait \"walkers\""),
    ];
    for (event, why) in refused {
        game.call(event, &[Whole(1)], None);
        let log = handlers.take_log();
        assert!(log.len() == 1 && log[0].contains(why), "{log:?}");
    }
    game.changes.take();
    assert_eq!(game.call(SimEvent::AgeGate, &[Whole(1), Whole(5)], Some(YesNo(true))), Some(YesNo(true)));
    assert!(game.changes.take().is_empty() && handlers.take_log().len() == 1);
}

#[test]
fn a_handler_reads_the_data_and_changes_none_of_it() {
    let loaded = run(
        "data",
        &[(
            "one",
            "",
            r#"
            unit "h1-4 Alexander the Great (heal)".mHitPoints = 777
            seen = 0
            local calls = 0
            local tries = {
                function() unit "h1-4 Alexander the Great (heal)".mHitPoints = 1 end,
                function() unit "h1-4 Alexander the Great (heal)" { mHitPoints = 1 } end,
                function() unit "New Hero" { based_on = "h1-4 Alexander the Great (heal)" } end,
                function() ee.text("a", "b") end,
                function() ee.include("main.lua") end,
                function() ee.on("tick_end", print) end,
                function() ee.properties.game { x = 1 } end,
                function() ee.trait("x", {}) end,
                function() ee.epochs.bronze:remove() end,
                function() seen = 1 end,
                function() other = 1 end,
            }
            ee.rules.combat.damage.minimum = 4
            ee.on("tick_end", function()
                calls = calls + 1
                assert(unit "h1-4 Alexander the Great (heal)".mHitPoints == 777 and seen == 0 and unit:count() > 100)
                assert(ee.rules.combat.damage.minimum == 4)
                assert(not pcall(function() ee.rules.combat.damage.minimum = 1 end))
                assert(ee.epochs.bronze:name() and pcall(function() return other end) == false)
                for i, try in ipairs(tries) do
                    local done, why = pcall(try)
                    if done then ee.log("done", i) end
                    if i >= 10 then assert(why:find("ee.properties", 1, true)) end
                end
                ee.log("calls", calls)
            end)
            ee.on("game_started", function() while true do end end)
            assert(not pcall(function() return ee.player(1) end) and not pcall(function() return ee.game.kind end))
            assert(not pcall(function() return ee.properties.unit[1] end))"#,
        )],
    );
    let first = start(&loaded);
    for (game, calls) in [(&first, 1), (&first, 2), (&start(&loaded), 1)] {
        Fake::new(&loaded, Some(game)).call(SimEvent::TickEnd, &[], None);
        // (a new game's scripts have run anew)
        assert_eq!(game.take_log(), [format!("one: calls\t{calls}")]);
    }
    Fake::new(&loaded, Some(&first)).call(SimEvent::GameStarted, &[], None);
    assert!(first.take_log()[0].contains("the mod's script does not end"));
    Fake::new(&loaded, Some(&first)).call(SimEvent::TickEnd, &[], None);
    assert_eq!(first.take_log(), ["one: calls\t3"]);
}

#[test]
fn handlers_that_cause_each_other_are_stopped() {
    let loaded = run(
        "endless",
        &[(
            "one",
            "",
            r#"
            ee.properties.game { count = 0 }
            ee.on("research_completed", function(n)
                ee.properties.game.count = ee.properties.game.count + 1
                ee.player(n):research(77)
            end)"#,
        )],
    );
    let handlers = start(&loaded);
    let game = Fake::new(&loaded, Some(&handlers));
    for count in [10, 20] {
        game.call(SimEvent::ResearchCompleted, &[Whole(1), Whole(1)], None);
        assert_eq!(game.value("count", 0), Whole(count));
    }
    let log = handlers.take_log();
    assert!(log.len() == 1 && log[0].contains("research_completed is not heard"), "{log:?}");
}

#[test]
fn wrong_declarations_leave_the_mod_out() {
    for (test, ini, lua, why) in [
        ("unknown", "", r#"ee.on("unit_moved", print)"#, "no event \"unit_moved\" (the events: unit_placed"),
        ("not_yet", "", r#"ee.on("editor_made", print)"#, "does not have the event yet"),
        ("ui", "", "ee.camera_shape { fog_start = 1 }", "fog_start is above 0 and below 1"),
        ("camera", "", "ee.camera_shape { zoom = 1 }", "no zoom (field_of_view, view_distance, fog_start)"),
        ("store", "", r#"ee.store.set("settings", "a", "1")"#, "is not a script's to write"),
        ("store_line", "", r#"ee.store.set("Own", "a", "1\n2")"#, "are one line each"),
        ("no_function", "", r#"ee.on("tick_end")"#, "the handler is a function"),
        ("cosmetic", "Kind=cosmetic", r#"ee.on("tech_cost", print)"#, "a cosmetic mod answers no question"),
        ("cosmetic_keeps", "Kind=cosmetic", "ee.properties.unit { a = 1 }", "a cosmetic mod keeps nothing"),
        ("twice", "", "ee.properties.unit { a = 1 } ee.properties.unit { a = 2 }", "a is declared twice"),
        ("text", "", "ee.properties.unit { a = 'x' }", "a is a number, true or false"),
        ("large", "", "ee.properties.unit { a = 1 << 40 }", "out of range"),
        (
            "late",
            "",
            "ee.properties.game { a = 1 } local x = ee.properties.game.a",
            "while the mod's scripts first run",
        ),
    ] {
        let loaded = run(test, &[("one", ini, lua)]);
        assert!(loaded.scripts.is_none() && loaded.properties.is_empty());
        assert!(loaded.left_out.len() == 1 && loaded.left_out[0].1.contains(why), "{:?}", loaded.left_out);
    }
    // a mod that listens and then fails takes nothing with it
    let good = r#"ee.on("tick_end", function() ee.log("heard") end)"#;
    let bad = r#"ee.on("tick_end", print) ee.properties.unit { a = 1 } error("no")"#;
    let loaded = run("one_fails", &[("bad", "", bad), ("good", "", good)]);
    assert!(loaded.running.len() == 1 && loaded.properties.is_empty());
    let handlers = loaded.scripts.as_ref().unwrap().start(Part::Simulation).unwrap();
    Fake::new(&loaded, Some(&handlers)).call(SimEvent::TickEnd, &[], None);
    assert_eq!(handlers.take_log(), ["good: heard"]);
}

#[test]
fn the_scripts_identity_tells_their_files_apart() {
    let of = |lua: &str, ini: &str| run("identity", &[("one", ini, lua)]).scripts.unwrap().identity();
    let one = of("ee.on('tick_end', print)", "");
    assert_eq!(one, of("ee.on('tick_end', print)", ""));
    assert_ne!(one, of("ee.on('tick_end', print) ", ""));
    assert!(of("ee.on('tick_end', print)", "Kind=cosmetic").is_empty());
}

struct Speaker;

impl Machine for Speaker {
    fn sounds(&self) -> Option<Sounds> {
        let of = |asked, played| SoundCounts { asked, played, replaced: 1, paused: 0, dropped: asked - played };
        Some(Sounds { channels: 32, in_use: 3, samples: vec![(7, of(5, 4)), (900, of(2, 2))] })
    }
}

fn present(loaded: &Loaded) -> Handlers {
    assert!(loaded.left_out.is_empty(), "{:?}", loaded.log);
    loaded.scripts.as_ref().unwrap().start(Part::Presentation(Arc::new(Speaker))).unwrap()
}

#[test]
fn what_the_screen_shows_is_asked_in_a_state_of_its_own() {
    let rules = r#"
        local seen = 0
        ee.on("unit_opacity", function(unit, opacity) seen = seen + 1 return opacity / 2 end)
        ee.on("tick_end", function() ee.log("tick " .. seen) end)
        ee.on("selection_card", function(unit, class, family, category, card) return class end)
        ee.on("frame_shown", function(ms) ee.log("frame " .. ms .. " gold " .. ee.player(1):resource("gold")) end)
        ee.on("camera_follow_ends", function(unit, ends) ee.player(1):spend { gold = 1 } return false end)"#;
    let looks = r#"
        ee.on("selection_card", function(unit, class) if unit == 2 then return 5 end end)
        ee.on("tick_end", function() ee.log("ticks here") end)
        ee.on("player_tick", function(player) ee.player(player):add_tag("x") end)"#;
    let loaded = run("presentation", &[("rules", "", rules), ("views", "Kind=cosmetic", looks)]);
    let scripts = loaded.scripts.as_ref().unwrap();
    assert!(scripts.events().has(SimEvent::TickEnd) && !scripts.events().has(SimEvent::PlayerTick));
    assert!(scripts.watched().has(SimEvent::TickEnd) && scripts.watched().has(SimEvent::PlayerTick));
    assert!(scripts.views().has(ViewEvent::UnitOpacity) && !scripts.views().has(ViewEvent::CanGather));
    let (simulation, shown) = (start(&loaded), present(&loaded));
    let game = Fake::new(&loaded, Some(&simulation));

    let half = shown.ask(&game, ViewEvent::UnitOpacity, &[Whole(1)], Number(0.5));
    assert_eq!(half, Answered { value: Number(0.25), by: Some(0) });
    // the simulation's state has counted nothing, and hears nothing of the screen
    game.call(SimEvent::TickEnd, &[], None);
    assert_eq!(simulation.take_log(), ["rules: tick 0"]);
    assert_eq!(simulation.ask(&game, ViewEvent::UnitOpacity, &[Whole(1)], Number(0.5)).by, None);

    // whose answer it is: the last that changed it
    let card = |unit| shown.ask(&game, ViewEvent::SelectionCard, &[unit, Whole(9), Whole(1), Whole(1)], Whole(-1));
    let (one, two) = (card(Whole(1)), card(Whole(2)));
    assert_eq!((one.value, two.value), (Whole(9), Whole(5)));
    assert_ne!(one.by, two.by);

    // the cosmetic mod hears the simulation's events here, the other mod in the simulation only
    shown.call(&game, SimEvent::TickEnd, &[], None);
    assert_eq!(shown.take_log(), ["views: ticks here"]);
    shown.show(Some(&game), ViewEvent::FrameShown, &[Number(16.5)]);
    assert_eq!(shown.take_log(), ["rules: frame 16.5 gold 100"]);

    // nothing of the game changes here
    let ends = shown.ask(&game, ViewEvent::CameraFollowEnds, &[Whole(1)], YesNo(true));
    assert_eq!(ends.value, YesNo(true));
    shown.call(&game, SimEvent::PlayerTick, &[Whole(1)], None);
    let log = shown.take_log();
    assert!(log.len() == 2 && log[0].contains("camera_follow_ends failed"), "{log:?}");
    assert!(game.changes.borrow().is_empty());
}

#[test]
fn a_machine_keeps_values_and_counts_sounds_where_no_game_follows_from_them() {
    let lua = r#"
        ee.log(tostring(ee.store.set("Seen", "Times", "3")) .. " " .. tostring(ee.store.get("Seen", "Times")))
        ee.log(tostring(ee.sound.statistics()))
        ee.on("frame_shown", function()
            ee.store.set("Seen", "Times", tostring(math.tointeger(ee.store.get("Seen", "Times") or 0) + 1))
            local s = ee.sound.statistics()
            ee.log(ee.store.get("Seen", "Times"), s.channels, s.in_use, s.samples[7].dropped, s.samples[900].played)
        end)"#;
    let ini = "[Settings]\nhard = 1\n";
    let loaded = run("machine_looks", &[("looks", "Kind=cosmetic", lua)]);
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("handlers/machine_looks/looks.ini");
    assert!(loaded.log.iter().any(|l| l == "looks: true 3") && loaded.log.iter().any(|l| l == "looks: nil"));
    assert!(fs::read_to_string(&file).unwrap().contains("Times = 3"));
    fs::write(&file, ini.to_string() + &fs::read_to_string(&file).unwrap()).unwrap();
    let shown = present(&loaded);
    shown.take_log();
    shown.show(None, ViewEvent::FrameShown, &[Number(1.0)]);
    shown.show(None, ViewEvent::FrameShown, &[Number(1.0)]);
    let log = shown.take_log();
    assert!(log.len() == 2 && log[0].contains('4') && log[1].contains('5'), "{log:?}");
    assert!(log[0].contains("32") && log[0].contains('3') && log[0].contains('1') && log[0].contains('2'));
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("Times = 5") && text.contains("hard = 1"), "{text}");

    // a mod of the simulation: nothing while its scripts make the tables, an error in a handler of the simulation
    let lua = r#"
        ee.log(tostring(ee.store.set("Seen", "Times", "3")) .. " " .. tostring(ee.store.get("Seen", "Times")))
        ee.on("tick_end", function() ee.store.get("Seen", "Times") end)
        ee.on("tech_cost", function() return ee.sound.statistics().channels end)
        ee.on("frame_shown", function() ee.log(tostring(ee.store.set("Seen", "Times", "1"))) end)"#;
    let loaded = run("machine_rules", &[("rules", "", lua)]);
    assert!(loaded.log.iter().any(|l| l == "rules: false nil"), "{:?}", loaded.log);
    assert!(!Path::new(env!("CARGO_TARGET_TMPDIR")).join("handlers/machine_rules/rules.ini").exists());
    let handlers = start(&loaded);
    let game = Fake::new(&loaded, Some(&handlers));
    game.call(SimEvent::TickEnd, &[], None);
    assert_eq!(game.call(SimEvent::TechCost, &[Whole(1), Whole(7), Whole(5)], Some(Whole(90))), Some(Whole(90)));
    let log = handlers.take_log();
    assert!(log.len() == 2 && log.iter().all(|l| l.contains("this machine's own")), "{log:?}");
    let shown = present(&loaded);
    shown.show(Some(&game), ViewEvent::FrameShown, &[Number(1.0)]);
    assert_eq!(shown.take_log().last().unwrap(), "rules: true");
}

#[test]
fn the_camera_and_the_textures_are_declared() {
    let one = r#"
        ee.camera_shape { field_of_view = 40, fog_start = 0.5 }
        ee.retexture("Inf04 - Phalanx", "textures/red_phalanx.png")
        ee.on("lobby_key_needed", function() end)"#;
    let two = "ee.camera_shape { field_of_view = 45, view_distance = 60 }";
    let loaded = run("declared", &[("one", "", one), ("two", "Kind=cosmetic", two)]);
    assert!(loaded.left_out.is_empty(), "{:?}", loaded.log);
    let camera = loaded.camera;
    assert_eq!((camera.field_of_view, camera.view_distance, camera.fog_start), (Some(45.0), Some(60.0), Some(0.5)));
    let [painted] = &loaded.retextures[..] else { panic!("{:?}", loaded.retextures) };
    assert!(painted.texture == "textures\\red_phalanx" && painted.epochs.len() > 10, "{painted:?}");
}

fn command(owner: &str, name: &str, values: Vec<CommandValue>) -> Vec<u8> {
    ModCommand { owner: owner.into(), name: name.into(), values }.encode().unwrap()
}

#[test]
fn a_command_runs_for_the_player_that_sent_it() {
    let lua = r#"
        ee.properties.player { bought = 0 }
        ee.command("buy", function(player, gold, share, sure, note, more)
            local ok = ee.player(player):spend { gold = gold }
            if ok then ee.properties.player[player].bought = gold end
            ee.log(string.format("%d %s %s %s %s %s %s", player, ok, math.type(gold), share, sure, note, more))
        end)
        ee.command("break", function(player) error("broken") end)"#;
    // (no event and no property: a command alone keeps a mod's scripts)
    let loaded = run("commands", &[("one", "", lua), ("two", "", r#"ee.command("buy", function() end)"#)]);
    assert!(loaded.log.iter().any(|l| l == "one: has the command buy"), "{:?}", loaded.log);
    let scripts = loaded.scripts.as_ref().unwrap();
    assert!(scripts.has_command("ONE", "buy") && scripts.has_command("two", "buy"));
    assert!(!scripts.has_command("two", "break") && !scripts.has_command("one", "Buy"));
    let handlers = start(&loaded);
    let game = Fake::new(&loaded, Some(&handlers));
    let values = |gold| {
        vec![
            CommandValue::Whole(gold),
            CommandValue::Number(2.0),
            CommandValue::YesNo(false),
            CommandValue::Text("a \u{e9}".into()),
        ]
    };
    handlers.command(&game, Some(PlayerNumber(1)), &command("one", "buy", values(60)));
    handlers.command(&game, Some(PlayerNumber(0)), &command("One", "buy", values(60)));
    assert_eq!(
        handlers.take_log(),
        ["one: 1 true integer 2.0 false a \u{e9} nil", "one: 0 false integer 2.0 false a \u{e9} nil"]
    );
    assert_eq!((game.gold.get(), game.value("bought", 1), game.value("bought", 0)), (40, Whole(60), Whole(0)));

    // what comes from the network and is no command of a mod that runs does nothing, and is told once
    let good = command("one", "buy", values(1));
    for _ in 0..2 {
        handlers.command(&game, None, &good);
        handlers.command(&game, Some(PlayerNumber(1)), &good[..good.len() - 1]);
        handlers.command(&game, Some(PlayerNumber(1)), &command("one", "sell\n", vec![]));
        handlers.command(&game, Some(PlayerNumber(1)), &command("one", "break", vec![]));
    }
    let log = handlers.take_log();
    assert_eq!(log.len(), 4, "{log:?}");
    assert_eq!(log[0], "a mod's command dropped: no player of the game sent it");
    assert_eq!(log[1], "a mod's command of player 1 dropped: it is not whole");
    assert!(log[2].starts_with(r#"player 1's command "sell\n" of the mod "one" dropped"#), "{log:?}");
    assert!(log[3].starts_with("one: its handler of the command break failed:"), "{log:?}");
    assert_eq!(game.gold.get(), 40);
}

#[test]
fn a_command_that_cannot_be_is_refused() {
    let long = format!(r#"ee.command("{}", function() end)"#, "n".repeat(65));
    let late = r#"ee.on("tick_end", function() ee.command("x", function() end) end)"#;
    let twice = r#"ee.command("x", function() end) ee.command("x", function() end)"#;
    for (ini, lua, why) in [
        ("Kind=cosmetic", r#"ee.command("x", function() end)"#, "a cosmetic mod has no commands"),
        ("", r#"ee.command("x")"#, "the handler is a function"),
        ("", r#"ee.command("", function() end)"#, "1 to 64 bytes"),
        ("", &long, "1 to 64 bytes"),
        ("", twice, "the mod has that command already"),
    ] {
        let loaded = run("commands_refused", &[("one", ini, lua)]);
        assert!(loaded.left_out[0].1.contains(why), "{lua}: {:?}", loaded.left_out);
        assert!(loaded.scripts.is_none());
    }
    let loaded = run("commands_late", &[("one", "", late)]);
    let handlers = start(&loaded);
    Fake::new(&loaded, Some(&handlers)).call(SimEvent::TickEnd, &[], None);
    assert!(handlers.take_log()[0].contains("while its scripts first run"));
}
