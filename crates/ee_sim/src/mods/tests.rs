use super::*;
use crate::units::save_prim::Primitive;
use std::collections::VecDeque;
use std::sync::Mutex;
use ScriptValue::{Nil, Number, Whole, YesNo};

fn property(owner: &str, of: PropertyOf, name: &str, default: ScriptValue) -> Property {
    Property { owner: owner.into(), of, name: name.into(), default }
}

fn properties() -> Arc<[Property]> {
    [
        property("one", PropertyOf::Unit, "charge", Whole(0)),
        property("one", PropertyOf::Player, "share", Number(0.5)),
        property("two", PropertyOf::Game, "over", YesNo(false)),
    ]
    .into()
}

fn world() -> World {
    let mut world = World::new();
    world.mods.install(None, EventSet::default(), properties());
    world
}

fn player(id: u8) -> PlayerId {
    PlayerId::new(id).unwrap()
}

#[derive(Default)]
struct File(VecDeque<u32>);

impl SaveIo for File {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        match field {
            Primitive::WriteU32(v) => self.0.push_back(v),
            Primitive::WriteI32(v) => self.0.push_back(v as u32),
            Primitive::ReadU32(v) => match self.0.pop_front() {
                Some(word) => *v = word,
                None => return ee_base::fs::Error::check(7),
            },
            _ => unreachable!("the mods' part has whole words only"),
        }
        Ok(())
    }
}

/// A game with a value of each kind and a player with gifts.
fn played() -> World {
    let mut world = world();
    world.mods.set_property(0, 12, Whole(-3));
    world.mods.set_property(0, 13, Whole(i32::MAX.into()));
    world.mods.set_property(1, 2, Number(0.1));
    world.mods.set_property(2, 0, YesNo(true));
    let given = world.mods.give(player(2));
    given.tags.push("Île".into());
    given.traits.push("Riders".into());
    given.replacements.push(ReplacedUnit::from_numbers(5, 1200).unwrap());
    let skin =
        |color| TextureLayer { name: "skin".into(), mode: LayerMode::Scale, color, units: vec![5, 9], epochs: vec![3] };
    let laid = [Some(skin(Some([1, 2, 255]))), Some(skin(None)), None];
    given.layers.extend(laid.map(|laid| ChosenLayer { name: "skin".into(), laid }));
    // (asked for, but nothing given)
    world.mods.give(player(1));
    world
}

#[test]
fn a_property_has_its_default_until_it_is_set_and_takes_only_its_own_type() {
    let mut world = world();
    assert_eq!(world.mods.property(0, 12), Whole(0));
    assert_eq!(world.mods.property(9, 12), Nil);
    world.mods.set_property(0, 12, Whole(4));
    for wrong in [Number(1.0), YesNo(true), Nil, Whole(1 << 31)] {
        world.mods.set_property(0, 12, wrong);
    }
    world.mods.set_property(1, 1, Number(f64::NAN));
    assert_eq!((world.mods.property(0, 12), world.mods.property(1, 1)), (Whole(4), Number(0.5)));
    // The default is not kept: a game where a value went back to it is the game where nothing was set.
    world.mods.set_property(0, 12, Whole(0));
    assert_eq!((world.mods.checksum(), world.mods.dump().len()), (0, 0));
}

#[test]
fn a_save_brings_back_the_values_and_the_gifts() {
    let world = played();
    let mut file = File::default();
    SavedMods::capture(&world).save(&mut file).unwrap();
    let whole_file = file.0.clone();
    let saved = SavedMods::load(&mut file, true).unwrap();
    assert!(file.0.is_empty());
    assert_eq!(saved, SavedMods::capture(&world));

    // Nothing of it is in the game before the game begins.
    let mut next = self::world();
    next.mods.stage(saved.clone());
    assert_eq!(next.mods.checksum(), 0);
    next.mods.install(None, EventSet::default(), properties());
    assert_eq!(next.mods.dump(), {
        let mut lines = world.mods.dump();
        lines.retain(|line| !line.starts_with("player 1:"));
        lines
    });
    assert_eq!(next.mods.checksum(), world.mods.checksum());

    // A load that was given up leaves nothing to the game after it.
    next.mods.stage(saved);
    next.mods.abandon_load();
    next.mods.install(None, EventSet::default(), properties());
    assert_eq!(next.mods.checksum(), 0);

    // A file that ends too soon is an error at every length.
    for length in 0..whole_file.len() {
        assert!(
            SavedMods::load(&mut File(whole_file.iter().take(length).copied().collect()), true).is_err(),
            "{length}"
        );
    }
}

#[test]
fn a_save_from_before_the_texture_layers_is_read_to_its_end() {
    let mut saved = SavedMods::capture(&played());
    saved.given.iter_mut().for_each(|(_, given)| given.layers.clear());
    let mut file = File::default();
    saved.save(&mut file).unwrap();
    // (the only player's empty list of layers, one word, ends the file)
    assert_eq!(saved.given.len(), 1);
    file.0.truncate(file.0.len() - 1);
    assert_eq!(SavedMods::load(&mut file, false).unwrap(), saved);
    assert!(file.0.is_empty());
}

#[test]
fn a_saved_value_finds_its_property_by_name() {
    let saved = SavedMods::capture(&played());
    let mut next = World::new();
    next.mods.stage(saved);
    // In another place, of another type, and not declared any more.
    let now = [
        property("one", PropertyOf::Player, "share", Whole(1)),
        property("two", PropertyOf::Unit, "charge", Whole(0)),
        property("one", PropertyOf::Unit, "charge", Whole(0)),
    ];
    next.mods.install(None, EventSet::default(), now.into());
    assert_eq!(next.mods.property(2, 12), Whole(-3));
    assert_eq!((next.mods.property(0, 2), next.mods.property(1, 12)), (Whole(1), Whole(0)));
}

#[test]
fn the_checksum_sees_each_value_and_gift() {
    let base = played().mods.checksum();
    let changes: [fn(&mut ModState); 8] = [
        |m| m.set_property(0, 12, Whole(-4)),
        |m| m.set_property(0, 14, Whole(-3)),
        |m| m.set_property(1, 2, Number(0.1 + f64::EPSILON)),
        |m| m.set_property(2, 0, YesNo(false)),
        |m| m.give(player(2)).tags.clear(),
        |m| m.give(player(1)).traits.push("Riders".into()),
        |m| m.give(player(2)).layers.truncate(2),
        |m| m.give(player(2)).layers[1].laid.as_mut().unwrap().color = Some([0; 3]),
    ];
    for (at, change) in changes.into_iter().enumerate() {
        let mut world = played();
        change(&mut world.mods);
        assert_ne!(world.mods.checksum(), base, "change {at}");
    }
}

#[test]
fn what_a_save_has_brought_up_to_date_is_not_in_the_game_that_goes_on() {
    let mut world = played();
    let before = world.mods.checksum();
    let kept = world.mods.before_save();
    world.mods.set_property(0, 12, Whole(99));
    let saved = SavedMods::capture(&world);
    world.mods.after_save(kept);
    assert_eq!(world.mods.checksum(), before);
    let mut next = self::world();
    next.mods.stage(saved);
    next.mods.install(None, EventSet::default(), properties());
    assert_eq!(next.mods.property(0, 12), Whole(99));
}

/// Doubles what it is asked, and causes one more event from inside the first.
#[derive(Default)]
struct Doubling(Mutex<Vec<(SimEvent, Vec<ScriptValue>)>>);

impl Handlers for Doubling {
    fn call(
        &self,
        world: &mut World,
        event: SimEvent,
        args: &[ScriptValue],
        answer: Option<ScriptValue>,
    ) -> Option<ScriptValue> {
        self.0.lock().unwrap().push((event, args.to_vec()));
        if event == SimEvent::GameStarted {
            world.announce(SimEvent::TickEnd, &[]);
        }
        let Some(Whole(n)) = answer else { return answer };
        Some(Whole(n * 2))
    }
    fn ask(&self, _: &World, _: SimEvent, _: &[ScriptValue], _: ScriptValue) -> ScriptValue {
        YesNo(false)
    }
    fn command(&self, _: &mut World, player: Option<PlayerId>, bytes: &[u8]) {
        let of = player.map_or(Nil, |p| Whole(p.raw().into()));
        self.0.lock().unwrap().push((SimEvent::PlayerTick, vec![of, Whole(bytes.len() as i64)]));
    }
}

#[test]
fn only_the_events_that_are_heard_reach_the_handlers() {
    let handlers = Arc::new(Doubling::default());
    let mut events = EventSet::default();
    for event in [SimEvent::GameStarted, SimEvent::TickEnd, SimEvent::DamageDealt, SimEvent::CanAfford] {
        events.insert(event);
    }
    let mut world = World::new();
    world.mods.install(Some(handlers.clone()), events, properties());
    world.announce(SimEvent::GameStarted, &[]);
    world.announce(SimEvent::GameLoaded, &[]);
    assert_eq!(world.ask_mods(SimEvent::DamageDealt, &[Nil, Nil], Whole(4)), Whole(8));
    assert_eq!(world.ask_mods(SimEvent::Payment, &[], Whole(4)), Whole(4));
    assert!(!world.inquire_yes(SimEvent::CanAfford, &[], true));
    assert!(world.inquire_yes(SimEvent::AgeGate, &[], true));
    world.end_mods_tick(true);
    let heard: Vec<_> = handlers.0.lock().unwrap().iter().map(|(event, _)| *event).collect();
    assert_eq!(heard, [SimEvent::GameStarted, SimEvent::TickEnd, SimEvent::DamageDealt]);
}

#[test]
fn a_unit_that_left_keeps_its_values_to_the_end_of_the_tick() {
    let mut world = played();
    world.mods.left.push(12);
    assert_eq!(world.mods.property(0, 12), Whole(-3));
    // (a save in between has them no more)
    assert_eq!(SavedMods::capture(&world).values[0].values, [(13, Whole(i32::MAX.into()))]);
    world.end_mods_tick(false);
    assert_eq!((world.mods.property(0, 12), world.mods.property(1, 2)), (Whole(0), Number(0.1)));
}

#[test]
fn a_conversion_is_told_when_the_new_unit_has_its_id() {
    use crate::world::unit::Unit;
    let handlers = Arc::new(Doubling::default());
    let mut events = EventSet::default();
    for event in [SimEvent::UnitConverted, SimEvent::UnitPlaced, SimEvent::UnitActionChanged] {
        events.insert(event);
    }
    let mut world = World::new();
    world.mods.install(Some(handlers.clone()), events, properties());
    let mut add = |id| {
        let mut unit = Unit::new(true);
        unit.rts.unit_id = id;
        world.units_mut().insert(Box::new(unit), false).1
    };
    let (old, new) = (add(12), add(u32::MAX));
    world.mods.set_property(0, 12, Whole(5));
    world.unit_converts(old, new);
    // Without an id it is no unit to a script.
    world.announce_unit(SimEvent::UnitActionChanged, new, &[Whole(5000)]);
    world.mods.left.push(12);
    world.end_mods_tick(false);
    assert!(handlers.0.lock().unwrap().is_empty());
    assert_eq!(world.mods.property(0, 12), Whole(5));

    world.units_mut().get_by_handle_mut(new).unwrap().rts.unit_id = 40;
    world.unit_arrives(new);
    let told = [(SimEvent::UnitPlaced, vec![Whole(40)]), (SimEvent::UnitConverted, vec![Whole(12), Whole(40)])];
    assert_eq!(*handlers.0.lock().unwrap(), told);
    assert_eq!(world.mods.property(0, 12), Whole(5));
    world.end_mods_tick(false);
    assert_eq!(world.mods.property(0, 12), Whole(0));
    // A new unit that has its id already is told at once.
    world.unit_converts(old, new);
    assert_eq!(handlers.0.lock().unwrap().last(), Some(&(SimEvent::UnitConverted, vec![Whole(12), Whole(40)])));
}

#[test]
fn a_command_goes_to_the_handlers_with_the_player_of_its_slot() {
    use crate::netmsg::bodies::AcceptedModCommand;
    let handlers = Arc::new(Doubling::default());
    let mut world = World::new();
    let send = |world: &mut World| AcceptedModCommand { slot: 3, bytes: vec![1, 2] }.apply(world);
    send(&mut world);
    world.mods.install(Some(handlers.clone()), EventSet::default(), properties());
    send(&mut world);
    // (nobody plays in this world)
    assert_eq!(*handlers.0.lock().unwrap(), [(SimEvent::PlayerTick, vec![Nil, Whole(2)])]);
}
