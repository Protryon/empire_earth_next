//! The mods' own screens (`ee.ui`): the forms and controls that the scripts make, and the handlers of what the player
//! does on them.

use ee_data::mod_commands::{CommandValue, ModCommand};
use ee_data::mod_events::{ScriptValue, ViewEvent};
use ee_mods::ui::art::Shape;
use ee_mods::ui::hud::Line;
use ee_mods::ui::screens::{Did, Now, Shown};
use ee_mods::ui::{BackgroundKind, ControlKind, Window};
use ee_mods::{load, strings, Change, Game, GameKind, Handlers, Loaded, Machine, Options, Part, PlayerFacts};
use ee_mods::{PlayerNumber, Resource, Sounds, TechnologyFacts};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Loads one mod with this main.lua and these English strings.
fn run(test: &str, ini: &str, lua: &str) -> Loaded {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("screens").join(test);
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("one");
    fs::create_dir_all(folder.join("Strings")).unwrap();
    fs::write(folder.join("mod.ini"), format!("[Mod]\nid=one\nversion=1\nDefaultOn=1\n{ini}\n")).unwrap();
    fs::write(folder.join("main.lua"), lua).unwrap();
    let texts = "one.title = Market of {1}\none.buy = Buy\none.tip = Costs {1} gold\n";
    fs::write(folder.join("Strings/0409.txt"), texts).unwrap();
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

struct Quiet;

impl Machine for Quiet {
    fn sounds(&self) -> Option<Sounds> {
        None
    }
}

fn present(loaded: &Loaded) -> Handlers {
    assert!(loaded.left_out.is_empty(), "{:?}", loaded.log);
    let handlers =
        loaded.scripts.as_ref().expect("a mod has a screen").start(Part::Presentation(Arc::new(Quiet))).unwrap();
    handlers.take_log();
    handlers
}

/// What the scripts sent: the mod, the command and its values.
type Sent = (String, String, Vec<CommandValue>);

/// A game that this machine's player 3 plays.
#[derive(Default)]
struct Played(RefCell<Vec<Sent>>);

impl Game for Played {
    fn kind(&self) -> GameKind {
        GameKind::RandomMap
    }
    fn player(&self, _: PlayerNumber) -> Option<PlayerFacts> {
        Some(PlayerFacts { civilization: "Mine".into(), premade: None, computer: false, epoch: 3 })
    }
    fn tags(&self, _: PlayerNumber) -> Vec<String> {
        Vec::new()
    }
    fn technology(&self, _: PlayerNumber, _: i32) -> Option<TechnologyFacts> {
        None
    }
    fn resource(&self, _: PlayerNumber, _: Resource) -> i64 {
        70
    }
    fn change(&self, _: PlayerNumber, _: Change) -> Result<bool, String> {
        Err("a screen changes no game".into())
    }
    fn watching(&self) -> Option<PlayerNumber> {
        Some(PlayerNumber(3))
    }
    fn panel_age(&self) -> Option<u32> {
        Some(2)
    }
    fn send(&self, owner: &str, name: &str, values: Vec<CommandValue>) -> Result<bool, String> {
        self.0.borrow_mut().push((owner.into(), name.into(), values));
        Ok(true)
    }
    fn property(&self, _: usize, _: i64) -> ScriptValue {
        ScriptValue::Nil
    }
    fn set_property(&self, _: usize, _: i64, _: ScriptValue) -> Result<(), String> {
        Err("a screen changes no game".into())
    }
}

/// The control of an open form that shows.
fn now(loaded: &Loaded, handlers: &Handlers, name: &str) -> Option<Now> {
    let (_, shown) = handlers.shown_forms(None).unwrap();
    let at = place(loaded, name);
    shown.into_iter().flat_map(|s: Shown| s.controls).find(|(c, _)| *c == at).map(|(_, now)| now)
}

fn place(loaded: &Loaded, name: &str) -> usize {
    loaded.screens.controls.iter().position(|c| c.name == name).unwrap_or_else(|| panic!("no control {name}"))
}

const MARKET: &str = r#"
    ee.ui.form("Market", { based_on = "Diplomacy Screen", control_group_count = 2 })
    ee.ui.control("Market Title", { based_on = "D OK Button", form = "Market", control_type = 15 })
    ee.ui.control("Market Buy", { based_on = "D OK Button", form = "Market" })
    ee.ui.control("Market Other", { based_on = "Market Buy", group = 1 })
    ee.ui.control("Market Amount", { based_on = "GS Music Volume Slider", form = "Market", group = 0 })
    ee.ui.control("Market Fair", { based_on = "D OK Button", form = "Market", control_type = 2 })
"#;

#[test]
fn a_form_is_a_copy_with_controls_of_the_mods() {
    let loaded = run("made", "Kind=cosmetic", MARKET);
    assert!(loaded.left_out.is_empty(), "{:?}", loaded.log);
    let made = &loaded.screens;
    let [form] = &made.forms[..] else { panic!("{:?}", made.forms) };
    assert_eq!((form.name.as_str(), form.designed, form.groups), ("Market", (1024.0, 768.0), 2));
    assert!(form.backgrounds.iter().any(|b| matches!(b.kind, BackgroundKind::Panel { .. })), "{:?}", form.backgrounds);
    let names: Vec<_> = made.controls.iter().map(|c| (c.name.as_str(), c.form, c.group)).collect();
    let of_form = |name, group| (name, 0, group);
    assert_eq!(
        names,
        [
            of_form("Market Title", 0),
            of_form("Market Buy", 0),
            of_form("Market Other", 1),
            of_form("Market Amount", 0),
            of_form("Market Fair", 0)
        ]
    );
    let buy = &made.controls[1];
    assert_eq!(buy.kind, ControlKind::Button { blinks: false, stretches: false });
    assert_eq!((buy.sound.as_str(), buy.color, buy.font.size), ("sounds\\button3.wav", [255; 3], 14));
    // the design lies in the middle of a wider window
    let at = |width, height| buy.layout(Window { width, height, designed: form.designed });
    let ([left, top, right, bottom], unit) = at(1024.0, 768.0);
    assert_eq!(([left, top, right, bottom], unit), ([60.0, 606.0, 259.0, 635.0], 1.0));
    assert_eq!(at(2248.0, 1536.0).0, [220.0, 1212.0, 619.0, 1270.0]);
    // nothing of it is in the tables of the game
    assert!(loaded.texts.is_empty(), "{:?}", loaded.texts.keys());
    assert_eq!(loaded.scripts.as_ref().unwrap().identity(), Vec::<u8>::new());
}

#[test]
fn what_cannot_be_made_is_refused_by_name() {
    let why = |test: &str, lua: &str| {
        let loaded = run(test, "", lua);
        let [(_, why)] = &loaded.left_out[..] else { panic!("{lua} ran: {:?}", loaded.log) };
        why.clone()
    };
    let own = r#"ee.ui.control("Mine", { based_on = "D OK Button", form = "Diplomacy Screen" })"#;
    assert!(why("own form", own).contains("the form \"Diplomacy Screen\" is the game's own"));
    let source = r#"ee.ui.control("Mine", { based_on = "D OK Button" })"#;
    assert!(why("no form", source).contains("\"D OK Button\" is on one of the game's own"));
    let twice = format!("{MARKET} ee.ui.form('Market', {{ based_on = 'Diplomacy Screen' }})");
    assert!(why("twice", &twice).contains("there is a form \"Market\" already"));
    let group = format!("{MARKET} ee.ui.control('Far', {{ based_on = 'Market Buy', group = 2 }})");
    assert!(why("group", &group).contains("its form has 2 groups"));
    let list = format!("{MARKET} ee.ui.control('List', {{ based_on = 'Market Buy', control_type = 7 }})");
    assert!(why("list", &list).contains("no control of the type 7"));
    let event = format!("{MARKET} ee.ui.on('Market Buy', 'clicked', function() end)");
    assert!(why("event", &event).contains("there is no event \"clicked\""));
    let early = format!("{MARKET} ee.ui.open('Market')");
    assert!(why("early", &early).contains("not for the scripts' first run"));
    assert!(why("refilled early", "ee.ui.refill()").contains("not for the scripts' first run"));
    assert!(why("later", "ee.machine.name()").contains("this game does not have it yet"));
    let bare = "ee.ui.alert('Mine', {})";
    assert!(why("no art", bare).contains("art names the texture it shows"));
    let uncut = "ee.ui.top_button('Mine', { art = 'mine', rect = { 0, 0, 1.5, 64 } })";
    assert!(why("uncut", uncut).contains("rect is the picture's place on its art, {left, top, right, bottom}"));
    assert!(why("raised early", "ee.ui.raise('Mine')").contains("not for the scripts' first run"));
    assert!(why("unknown", "ee.ui.draw('Mine')").contains("there is no ee.ui.draw"));
}

#[test]
fn a_screen_opens_answers_and_closes() {
    let lua = format!(
        r#"{MARKET}
        ee.command("buy", function(player, amount, fair) end)
        local said = {{}}
        local function say(name, what, value)
            said[#said + 1] = name .. " " .. what .. (value and " " .. tostring(value) or "")
            ee.log(said[#said])
        end
        ee.on("command_buttons", function() return ee.ui.open("Market", {{ pause = true }}) and nil end)
        ee.ui.on("Market", "open", function(...)
            say(...)
            ee.ui.text("Market Title", "one.title", "Babylon")
            ee.ui.range("Market Amount", 10, 50, 20, 5)
        end)
        for _, word in ipairs {{ "close", "command" }} do ee.ui.on("Market", word, say) end
        ee.ui.on("Market Amount", "changed", say)
        ee.ui.on("Market Fair", "checked", say)
        ee.ui.on("Market Buy", "click", function(name, what)
            assert(ee.ui.player() == 3 and ee.ui.age() == 2)
            assert(ee.player(3):resource("gold") == 70)
            ee.ui.send("buy", ee.ui.value("Market Amount"), ee.ui.value("Market Fair"))
        end)
        ee.ui.on("Market Other", "click", function() assert(ee.ui.close("Market")) end)
        ee.ui.on("Market Title", "click", function() ee.ui.group("Market", 1, true) end)
        "#
    );
    let loaded = run("answers", "Kind=simulation", &lua);
    let handlers = present(&loaded);
    let game = Played::default();
    let seen = Some(&game as &dyn Game);
    let log = || -> Vec<String> {
        let lines = handlers.take_log();
        lines.iter().map(|l| l.trim_start_matches("one: ").to_string()).collect()
    };
    assert_eq!((handlers.open_forms(), handlers.pauses()), (0, false));
    handlers.show(seen, ViewEvent::CommandButtons, &[ScriptValue::Nil]);
    assert_eq!(log(), ["Market open"]);
    assert_eq!((handlers.open_forms(), handlers.pauses()), (1, true));
    assert_eq!(now(&loaded, &handlers, "Market Title").unwrap().text, "Market of Babylon");
    let did = |name, did| handlers.did(seen, place(&loaded, name), did);
    // the wheel moves it by its step, no further than its end
    did("Market Amount", Did::Wheel(1));
    did("Market Amount", Did::Slide(90));
    did("Market Amount", Did::Wheel(1));
    did("Market Fair", Did::Click((0.0, 0.0)));
    assert_eq!(log(), ["Market Amount changed 25", "Market Amount changed 50", "Market Fair checked"]);
    did("Market Buy", Did::Click((0.0, 0.0)));
    let sent = ("one".to_string(), "buy".to_string(), vec![CommandValue::Whole(50), CommandValue::YesNo(true)]);
    assert_eq!(*game.0.borrow(), [sent]);
    // a command that has run is heard once
    handlers.run_screens(seen, 1);
    assert_eq!(log(), Vec::<String>::new());
    let simulation = loaded.scripts.as_ref().unwrap().start(Part::Simulation).unwrap();
    let bytes = ModCommand { owner: "one".into(), name: "buy".into(), values: Vec::new() }.encode().unwrap();
    simulation.command(&game, Some(PlayerNumber(3)), &bytes);
    handlers.run_screens(seen, 2);
    handlers.run_screens(seen, 3);
    assert_eq!(log(), ["Market command"]);
    // what does not show answers nothing
    assert_eq!(now(&loaded, &handlers, "Market Other"), None);
    did("Market Other", Did::Click((0.0, 0.0)));
    assert_eq!(handlers.open_forms(), 1);
    did("Market Title", Did::Click((0.0, 0.0)));
    let (seen_at, _) = handlers.shown_forms(None).unwrap();
    assert!(handlers.shown_forms(Some(seen_at)).is_none());
    did("Market Other", Did::Click((0.0, 0.0)));
    assert_eq!((log(), handlers.open_forms(), handlers.pauses()), (vec!["Market close".to_string()], 0, false));
    // opened again, it is as it was made
    handlers.show(seen, ViewEvent::CommandButtons, &[ScriptValue::Nil]);
    assert!(!now(&loaded, &handlers, "Market Fair").unwrap().checked);
    handlers.close_front_form(None);
    assert_eq!(log(), ["Market open", "Market close"]);
}

#[test]
fn a_control_that_the_mod_draws() {
    let lua = format!(
        r#"{MARKET}
        ee.ui.control("Market Art", {{ based_on = "D OK Button", form = "Market", art = {{
            {{ texture = "bar", rect = {{ 0, 0, 100, 10 }}, name = "bar" }},
            {{ picture = 3, at = {{ 10, 0 }}, size = {{ 20, 20 }}, color = {{ 1, 0.5, 0 }} }},
            {{ area = "left", at = {{ 0, 0 }}, size = {{ 50, 29 }}, tip = "The left" }},
            wheel = "Market Amount",
        }} }})
        ee.ui.control("Market Tips", {{ based_on = "D Tool Tips", form = "Market" }})
        ee.ui.on("Market Art", "click", function(name, what, area)
            ee.log(tostring(area))
            assert(ee.ui.fill("Market Art", "bar", 0.25))
            assert(ee.ui.art("Market Art", {{ {{ text = "one", at = {{ 5, 5 }} }} }}, "names"))
            assert(ee.ui.tint("Market Art", {{ 1, 1, 0 }}, 0.5))
            local width, height = ee.ui.size("Market Art")
            assert(width == 199 and height == 29)
            assert(not pcall(ee.ui.fill, "Market Art", "none", 1))
            assert(not pcall(ee.ui.text, "Market Art", "one.buy"))
        end)
        ee.ui.on("Market Amount", "changed", function(_, _, value) ee.log("amount " .. value) end)
        ee.on("command_buttons", function() ee.ui.open("Market") end)
        "#
    );
    let loaded = run("art", "", &lua);
    let handlers = present(&loaded);
    handlers.show(None, ViewEvent::CommandButtons, &[ScriptValue::Nil]);
    let at = place(&loaded, "Market Art");
    let control = &loaded.screens.controls[at];
    assert_eq!(control.kind, ControlKind::Art);
    assert_eq!(loaded.screens.controls[place(&loaded, "Market Tips")].kind, ControlKind::ToolTip);
    handlers.set_window((1024.0, 768.0), false);
    handlers.did(None, at, Did::Click((70.0, 610.0)));
    handlers.did(None, at, Did::Click((200.0, 610.0)));
    handlers.did(None, at, Did::Wheel(-1));
    assert_eq!(handlers.take_log(), ["one: left", "one: nil", "one: amount 85"]);
    let now = now(&loaded, &handlers, "Market Art").unwrap();
    assert_eq!((now.layers.len(), now.layers[0].fill, now.tint, now.saturation), (4, 0.25, [1.0, 1.0, 0.0], 0.5));
    assert!(matches!(&now.layers[1].shape, Shape::Cell(cell) if !cell.texture.is_empty()), "{:?}", now.layers[1]);
    assert_eq!(now.layers[3].shape, Shape::Text("one".to_string()));
    let window = Window { width: 1024.0, height: 768.0, designed: (1024.0, 768.0) };
    assert_eq!(control.help_at(&now, window, (70.0, 610.0)), "The left");
    assert_eq!(control.help_at(&now, window, (200.0, 610.0)), control.help);
}

#[test]
fn buttons_and_items_of_the_games_panels() {
    let lua = r#"
        ee.ui.alert("Raid", { art = "one_raid", rect = { 0, 0, 64, 64 }, tip = "one.tip" })
        ee.ui.alert("Flood", { art = "Textures\\one_flood", rect = { 1, 2, 3, 4 }, pressed_rect = { 5, 6, 7, 8 } })
        ee.ui.top_button("Trade", {})
        ee.on("command_buttons", function(unit)
            assert(ee.ui.raise("Raid") and ee.ui.raise("Flood") and ee.ui.raise("Flood", false))
            assert(ee.ui.show_item("resources", "iron", false) and ee.ui.blink("Trade"))
            for want, call in pairs {
                ['there is no alert "Trade"'] = function() ee.ui.raise("Trade") end,
                ['there is no list "units"'] = function() ee.ui.show_item("units", "iron", false) end,
                ['the list "resources" has no item "tin"'] = function() ee.ui.show_item("resources", "tin") end,
                ['a button of the game\'s panels takes only'] = function() ee.ui.text("Raid", "one.buy") end,
            } do
                local fine, why = pcall(call)
                assert(not fine and why:find(want, 1, true), why)
            end
        end)
        for _, word in ipairs { "click", "press", "right_click", "double_click", "over", "out" } do
            ee.ui.on("Raid", word, function(name, what) ee.log(name .. " " .. what) end)
        end
        ee.ui.on("Raid", "click", function() ee.ui.raise("Raid", false) end)"#;
    let loaded = run("panels", "", lua);
    let handlers = present(&loaded);
    let made = &loaded.screens;
    assert!(made.forms.is_empty() && !made.is_empty() && loaded.texts.is_empty());
    let looks: Vec<_> = made.line_buttons.iter().map(|b| (&b.name[..], b.line, &b.pictures[0].texture[..])).collect();
    assert_eq!(looks[0], ("Raid", Line::Alerts, "textures\\one_raid"));
    assert_eq!(looks[1], ("Flood", Line::Alerts, "Textures\\one_flood"));
    assert_eq!((looks[2].0, looks[2].1), ("Trade", Line::TopBar));
    assert!(!looks[2].2.is_empty(), "the civilization builder's own picture");
    assert_eq!(made.line_buttons[1].pictures.each_ref().map(|p| p.cut), [[1, 2, 3, 4], [5, 6, 7, 8]]);
    assert_eq!((made.line_buttons[0].help > 0, made.line_buttons[1].help), (true, 0));

    let as_begun = handlers.hud();
    let shown = |handlers: &Handlers| handlers.hud().buttons.iter().map(|b| (b.shown, b.blinking)).collect::<Vec<_>>();
    assert_eq!(shown(&handlers), [(false, false), (false, false), (true, false)]);
    handlers.did_to_button(None, 0, &Did::Click((1.0, 1.0)));
    assert_eq!(handlers.take_log(), Vec::<String>::new(), "a lowered alert is not there to click");

    handlers.show(None, ViewEvent::CommandButtons, &[ScriptValue::Nil]);
    assert_eq!(handlers.take_log(), Vec::<String>::new());
    assert_eq!(shown(&handlers), [(true, true), (false, false), (true, true)]);
    assert_eq!(handlers.hud().hidden, [false, false, false, false, true, false]);

    for did in [Did::Over, Did::Press, Did::RightClick, Did::DoubleClick, Did::Out, Did::Click((1.0, 1.0))] {
        handlers.did_to_button(None, 0, &did);
    }
    let log = handlers.take_log();
    let heard: Vec<_> = log.iter().filter_map(|l| Some(&l[l.find("Raid ")?..])).collect();
    assert_eq!(heard, ["Raid over", "Raid press", "Raid right_click", "Raid double_click", "Raid out", "Raid click"]);
    assert_eq!(shown(&handlers)[0], (false, false), "its click lowered it");

    handlers.begin_game();
    assert_eq!(handlers.hud(), as_begun);
}

#[test]
fn a_handler_that_fails_is_told_once_and_the_simulation_opens_nothing() {
    let lua = format!(
        r#"{MARKET}
        ee.on("command_buttons", function() ee.ui.open("Market") end)
        ee.on("unit_placed", function() ee.ui.open("Market") end)
        ee.ui.on("Market Buy", "click", function() ee.ui.show("Nothing") end)
        "#
    );
    let loaded = run("fails", "Kind=simulation", &lua);
    let handlers = present(&loaded);
    handlers.show(None, ViewEvent::CommandButtons, &[ScriptValue::Nil]);
    for _ in 0..2 {
        handlers.did(None, place(&loaded, "Market Buy"), Did::Click((0.0, 0.0)));
    }
    let log = handlers.take_log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("its handler of click of Market Buy failed"), "{log:?}");
    let simulation = loaded.scripts.as_ref().unwrap().start(Part::Simulation).unwrap();
    simulation.take_log();
    simulation.call(&Played::default(), ee_data::mod_events::SimEvent::UnitPlaced, &[ScriptValue::Whole(1)], None);
    assert!(simulation.take_log()[0].contains("it is for the handlers of what this machine shows"));
    assert_eq!(simulation.open_forms(), 0);
}

#[test]
fn the_form_in_front_closes_alone_and_says_so_once() {
    let lua = format!(
        r#"{MARKET}
        ee.ui.form("Stall", {{ based_on = "Diplomacy Screen" }})
        for _, form in ipairs {{ "Market", "Stall" }} do
            ee.ui.on(form, "close", function(name, what) ee.log(name .. " " .. what) end)
        end
        ee.on("command_buttons", function() ee.ui.open("Market") ee.ui.open("Stall") end)
        "#
    );
    let loaded = run("front", "", &lua);
    let handlers = present(&loaded);
    handlers.show(None, ViewEvent::CommandButtons, &[ScriptValue::Nil]);
    assert_eq!(handlers.open_forms(), 2);
    for (left, said) in [(1, vec!["one: Stall close"]), (0, vec!["one: Market close"]), (0, vec![])] {
        handlers.close_front_form(None);
        handlers.run_screens(None, 1);
        assert_eq!((handlers.open_forms(), handlers.take_log()), (left, said.into_iter().map(String::from).collect()));
    }
}

#[test]
fn forms_that_open_and_close_each_other_come_to_an_end() {
    let lua = format!(
        r#"{MARKET}
        ee.ui.form("Again", {{ based_on = "Diplomacy Screen" }})
        ee.ui.form("Round", {{ based_on = "Diplomacy Screen" }})
        local opened = 0
        ee.ui.on("Market", "open", function() assert(ee.ui.open("Market")) ee.log("itself") end)
        ee.ui.on("Again", "open", function() opened = opened + 1 ee.ui.close("Again") end)
        ee.ui.on("Again", "close", function() ee.ui.open("Again") end)
        ee.ui.on("Market Buy", "click", function() opened = 0 ee.ui.open("Again") ee.log("opened " .. opened) end)
        ee.ui.on("Market Other", "click", function()
            while true do pcall(function() ee.ui.open("Round") ee.ui.close("Round") end) end
        end)
        ee.ui.on("Market Title", "click", function() ee.ui.group("Market", 1, true) end)
        ee.on("command_buttons", function() ee.ui.open("Market") end)
        "#
    );
    let loaded = run("round", "", &lua);
    let handlers = present(&loaded);
    let click = |name| handlers.did(None, place(&loaded, name), Did::Click((0.0, 0.0)));
    // a form that opens itself is open once
    handlers.show(None, ViewEvent::CommandButtons, &[ScriptValue::Nil]);
    assert_eq!((handlers.take_log(), handlers.open_forms()), (vec!["one: itself".to_string()], 1));
    click("Market Title");
    // a form that closes itself, and opens itself again as it closes
    click("Market Buy");
    let log = handlers.take_log();
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log[0].ends_with("is not heard: the handlers cause each other without an end"), "{log:?}");
    assert_eq!(log[1], "one: opened 5");
    // nothing goes on by itself afterwards
    let (seen, _) = handlers.shown_forms(None).unwrap();
    for ticks in 1..4 {
        handlers.run_screens(None, ticks);
    }
    assert!(handlers.shown_forms(Some(seen)).is_none() && handlers.take_log().is_empty());
    // a handler that never ends is stopped, whatever it catches
    click("Market Other");
    let log = handlers.take_log();
    assert!(log.len() == 1 && log[0].contains("the mod's script does not end"), "{log:?}");
}

/// The form's number as the game knows it: its place in dbuiforms.
fn number(loaded: &Loaded, name: &str) -> u32 {
    loaded.screens.followed.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("{name} is not followed")).id
}

#[test]
fn the_games_own_forms_are_heard_also_without_a_game() {
    let lua = format!(
        r#"{MARKET}
        ee.command("buy", function() end)
        ee.properties.game {{ wave = 1 }}
        local function say(name, what) ee.log(name .. " " .. what) end
        for _, form in ipairs {{ "Main Menu Screen", "scott main game form", "Market" }} do
            for _, word in ipairs {{ "open", "close", "tick", "command" }} do ee.ui.on(form, word, say) end
        end
        ee.ui.on("Main Menu Screen", "open", function() ee.ui.open("Market", {{ pause = true }}) end)
        ee.ui.on("Market", "open", function()
            assert(ee.ui.player() == nil and ee.ui.age() == nil and ee.ui.text("Market Title", "one.title", "Ur"))
            for want, call in pairs {{
                ["no game is in play"] = function() ee.ui.send("buy") end,
                ["no game runs"] = function() return ee.player(1).epoch end,
                ["ee.game.kind"] = function() return ee.game.kind end,
                ["ee.properties"] = function() return ee.properties.game.wave end,
            }} do
                local fine, why = pcall(call)
                assert(not fine and why:find(want, 1, true) and why:find("no game", 1, true), why)
            end
        end)
        ee.ui.on("Main Menu Screens", "open", say)
        ee.ui.on("Diplomacy Screen", "click", say)
        "#
    );
    let loaded = run("followed", "", &lua);
    let handlers = present(&loaded);
    let left_out: Vec<_> = loaded.log.iter().filter(|l| l.contains("is left out")).collect();
    assert_eq!(left_out.len(), 2, "{left_out:?}");
    assert!(left_out[0].ends_with("ee.ui.on(\"Main Menu Screens\", \"open\") is left out: there is no such form"));
    assert!(left_out[1].ends_with("is left out: no mod made this control"));
    let (menu, panels) = (number(&loaded, "Main Menu Screen"), number(&loaded, "Scott Main Game Form"));
    assert_eq!((menu, panels, loaded.screens.followed.len()), (12, 11, 2));

    let log =
        || -> Vec<String> { handlers.take_log().iter().map(|l| l.trim_start_matches("one: ").to_string()).collect() };
    // a form of the mod's opens in the menu, once for each time that the menu does
    for _ in 0..2 {
        handlers.follow_game_forms(None, &[(6, 1), (menu, 2)]);
        assert_eq!(handlers.open_forms(), 1);
    }
    assert_eq!(log(), ["Main Menu Screen open", "Market open"]);
    assert_eq!(now(&loaded, &handlers, "Market Title").unwrap().text, "Market of Ur");
    // no game goes on there
    for ticks in 1..4 {
        handlers.run_screens(None, ticks);
    }
    assert_eq!(log(), Vec::<String>::new());
    handlers.close_front_form(None);
    // it closed and opened again in between
    handlers.follow_game_forms(None, &[(menu, 3)]);
    assert_eq!(log(), ["Market close", "Main Menu Screen close", "Main Menu Screen open", "Market open"]);
    handlers.close_front_form(None);
    log();

    // the panels of a game
    let game = Played::default();
    let seen = Some(&game as &dyn Game);
    handlers.follow_game_forms(seen, &[(panels, 0)]);
    assert_eq!(log(), ["Main Menu Screen close", "Scott Main Game Form open"]);
    handlers.run_screens(seen, 4);
    let simulation = loaded.scripts.as_ref().unwrap().start(Part::Simulation).unwrap();
    let bytes = ModCommand { owner: "one".into(), name: "buy".into(), values: Vec::new() }.encode().unwrap();
    simulation.command(&game, Some(PlayerNumber(3)), &bytes);
    handlers.run_screens(seen, 4);
    handlers.run_screens(seen, 4);
    assert_eq!(log(), ["Scott Main Game Form tick", "Scott Main Game Form command"]);
    handlers.follow_game_forms(seen, &[]);
    handlers.run_screens(seen, 5);
    assert_eq!(log(), ["Scott Main Game Form close"]);
}

#[test]
fn a_mod_that_only_follows_a_form_of_the_games_has_its_scripts() {
    let loaded =
        run("only", "Kind=cosmetic", r#"ee.ui.on("Main Menu Screen", "open", function() ee.log("there") end)"#);
    assert!(loaded.texts.is_empty(), "the tables are the game's");
    let handlers = present(&loaded);
    handlers.follow_game_forms(None, &[(number(&loaded, "Main Menu Screen"), 1)]);
    assert_eq!(handlers.take_log(), ["one: there"]);
}

#[test]
fn a_form_over_the_whole_screen_covers_a_window_of_any_shape() {
    let lua = r#"
        ee.ui.form("Whole", { based_on = "Diplomacy Screen", left_offset = 0, right_offset = 1, top_offset = 0,
            bottom_offset = 1 })
        background "Whole: Diplomacy Background" {
            left_offset_type = 0, left_offset = 0, right_offset_type = 3, right_offset = 0, attribute1 = 0,
        }
        ee.ui.form("Part", { based_on = "Diplomacy Screen", left_offset = 0.25, right_offset = 0.75 })
        background "Part: Diplomacy Background" { attribute2 = 1 }
    "#;
    let loaded = run("whole", "", lua);
    assert!(loaded.left_out.is_empty(), "{:?}", loaded.log);
    let [whole, part] = &loaded.screens.forms[..] else { panic!("{:?}", loaded.screens.forms) };
    let wide = Window { width: 1536.0, height: 768.0, designed: (1024.0, 768.0) };
    assert_eq!(whole.area(&wide), [0.0, 0.0, 1536.0, 768.0]);
    let [left, _, right, _] = part.area(&wide);
    assert_eq!((left, right), (512.0, 1024.0));
    // a panel without its frame is a plain one
    let ground = &whole.backgrounds[0];
    assert_eq!(ground.kind, BackgroundKind::Plain);
    let [left, _, right, _] = wide.area(&ground.place);
    assert_eq!((left, right), (0.0, 1536.0));
    assert_eq!(part.backgrounds[0].kind, BackgroundKind::Panel { large_corners: true });
}
