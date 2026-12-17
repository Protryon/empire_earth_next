//! Exercise production spell payment and effects without a connected output sink.
use ee_sim::ids::{ClassId, PlayerId, UnitId};
use ee_sim::records::{EeRtsWorldFields, EeWorldFields};
use ee_sim::tech::calamity_class::{ClassSnapshot, EeCalamityClassFields};
use ee_sim::tech::calamity_record::{CalamityTick, CastOrder, CastTarget};
use ee_sim::tech_tree_ids::EETechTreeTechID;
use ee_sim::units::kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT};
use ee_sim::world::game_hooks::{GameSession, WorldStore};
use ee_sim::world::view::{PublishedWorld, WorldRecords};
use ee_sim::world::{Player, Unit, UnitClass};
use ee_sim::World;

const CONSCRIPTION: i32 = 20;
const CASTER: u32 = 0x0100_0001;
const TARGET: u32 = 0x0100_0002;
const PART: u32 = 0x0100_0003;
const PRICE: i32 = 15;

#[derive(Default)]
struct Header {
    spell: EeCalamityClassFields,
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: ee_sim::app::options_fields::EeAppOptionsFields,
    lobby: ee_sim::app::options_fields::EeAppOptionsFields,
}

struct Session {
    store: WorldStore,
    ids: [UnitId; 3],
    // WorldRecords borrows the roster by address. Drop the store first.
    _header: Box<Header>,
}

fn address<T>(record: &T) -> usize {
    std::ptr::from_ref(record).expose_provenance()
}

impl Session {
    fn new(stock: i32, living: bool) -> Self {
        let mut world = World::new();
        let seat = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.saved.mResourceCaps[3] = stock;

        let tech = world.tech_mut();
        let global = tech.global_tree();
        tech.grow_epochs(global, 1);
        let tree = tech.new_tree();
        tech.initialize_tree(tree);
        let epoch = tech.prepare_epoch(tree, 0);
        let spell = tech.prepare_node(epoch);
        let data = &mut tech.node_data_mut(spell).unwrap().fields;
        data.mID = EETechTreeTechID::kTechConscriptionSpell as i32;
        data.mCosts[3] = PRICE;
        tech.index_database_node(epoch, 0, spell);
        player.objects.mTechnologies = Some(tree);

        let class_id = ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.mUnitType = 91;
        world.unit_classes_mut().insert(class_id, class);
        let ids = [CASTER, TARGET, PART].map(|id| {
            let mut unit = Box::new(Unit::new(id != PART));
            unit.rts.mPlayer = Some(seat);
            unit.rts.mUnitID = id;
            unit.rts.mObjectKind.mValue = if id == PART { EE_OBJECT_UNIT } else { EE_OBJECT_COMPLEX_UNIT };
            unit.rts.mIsValid = true;
            unit.unit.mUnitClass = Some(class_id);
            // Give the part the opposite health so checking it instead of its parent fails.
            unit.unit.mHitPoints = match id {
                TARGET => i32::from(living),
                PART => i32::from(!living),
                _ => 100,
            };
            unit.unit.mResourceAmount = 73;
            unit.complex.mCurrentResearch = 100000;
            unit.complex.mProductionTime = 123;
            let (key, handle) = world.units_mut().insert(unit, false);
            let bucket = &mut player.buckets[(id & 127) as usize];
            bucket.first = handle as usize;
            bucket.count = 1;
            key
        });
        let [caster, target, part] = ids;
        for (id, parent) in [(caster, caster), (target, target), (part, target)] {
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(parent);
        }
        let mut header = Box::<Header>::default();
        header.spell.mClassEnum = CONSCRIPTION;
        header.rts.mNumPlayers = 2;
        header.rts.mPlayers[1] = std::ptr::from_mut(player.as_mut()).cast();
        let publication = PublishedWorld {
            records: WorldRecords {
                object: address(header.as_ref()),
                rts: address(&header.rts),
                fields: address(&header.fields),
                game_options: address(&header.options),
                lobby_options: address(&header.lobby),
            },
            clock: world.shared.clock.clone(),
        };
        GameSession::publish(&mut world, publication);
        world.set_player(seat, player);
        let snapshot = ClassSnapshot::read(address(&header.spell) as u64, &header.spell);
        world.shared.environment.calamities.replace_classes(vec![Some(snapshot)]);
        Self { store: WorldStore::new(world), ids, _header: header }
    }

    fn issue(&self, target: u32, expected: bool) {
        let order = CastOrder { class: 0, caster: CASTER, player: 1, target: CastTarget::Unit(target) };
        let admission = self.store.update(|world| order.issue(world));
        assert_eq!(admission.accepted(), expected);
        assert_eq!(admission.finish(&self.store), expected);
    }

    fn check(&self, stock: i32, paid: bool, holders: [u32; 3]) {
        self.store.inspect(|world| {
            let player = world.player(PlayerId::new(1).unwrap()).unwrap();
            assert_eq!(player.saved.mResourceCaps[3], stock);
            assert_eq!(self.ids.map(|id| world.units().holders(id).unwrap()), holders);
            let [caster, target, part] = self.ids.map(|id| world.units().get(id).unwrap());
            assert_eq!(caster.unit.mResourceAmount, 73);
            assert_eq!(part.unit.mResourceAmount, 73);
            assert_eq!(target.unit.mResourceAmount, if paid { 0 } else { 73 });
            assert_eq!(target.complex.mProductionTime, if paid { 0 } else { 123 });
        });
    }
}

#[test]
fn conscription_charges_once_and_applies_to_the_living_parent_without_delivery() {
    for (target, stock, living, paid) in [
        (TARGET, PRICE, true, true),
        (PART, PRICE + 2, true, true),
        (PART, PRICE - 1, true, false),
        (PART, PRICE, false, false),
        (TARGET, PRICE, false, false),
    ] {
        let session = Session::new(stock, living);
        let db = session.store.shared().environment.calamities.clone();
        session.issue(target, true);
        let remaining = if paid { stock - PRICE } else { stock };
        assert!(db.is_active(CONSCRIPTION));
        session.check(remaining, paid, if target == PART { [2, 1, 2] } else { [2, 2, 1] });

        let mut tick = CalamityTick::begin(&db, 16.);
        assert!(tick.advance(&session.store).is_none());
        assert_eq!(db.active_count(), 0);
        session.check(remaining, paid, [1; 3]);
    }
}

#[test]
fn rejected_and_pending_orders_are_local_to_the_issuing_session() {
    let first = Session::new(PRICE, true);
    let second = Session::new(PRICE, true);
    let db = first.store.shared().environment.calamities.clone();
    first.issue(0x0100_0004, false);
    assert_eq!(db.active_count(), 0);
    first.check(PRICE, false, [1; 3]);

    first.issue(TARGET, true);
    first.issue(PART, true);
    second.issue(PART, true);
    assert_eq!(db.active_count(), 2);
    first.check(0, true, [3, 2, 2]);
    db.destroy_orders(&first.store);
    assert_eq!(db.active_count(), 0);
    first.check(0, true, [1; 3]);
    second.check(0, true, [2, 1, 2]);
    second.store.shared().environment.calamities.destroy_orders(&second.store);
    second.check(0, true, [1; 3]);
}

#[test]
fn restored_conscription_releases_repaired_links_without_repeating_start() {
    use ee_sim::tech::calamity_class::ClassKey;
    use ee_sim::world::heads::CalamityHead;

    let session = Session::new(PRICE, true);
    let db = session.store.shared().environment.calamities.clone();
    let class = db.class(ClassKey::Index(0)).unwrap();

    // Start after link repair, at the same ownership transfer as the game loader.
    // Both references are already held. Restoring must not run payment or effects.
    let mut head = Box::new(CalamityHead::empty());
    head.fields.mInitialized = true;
    head.fields.mHasTargetUnit = true;
    head.fields.mTargetUnitID = PART;
    head.fields.mOriginatingUnitID = CASTER;
    head.fields.mPlayerNumber = 1;
    head.links.mClass = class.handle as usize;
    let [caster, _, part] = session.ids;
    let [caster, part] = session.store.update(|world| {
        [caster, part].map(|id| {
            world.units_mut().add_holder(id).unwrap();
            world.units().handle_of(id).unwrap() as usize
        })
    });
    head.links.mCasterUnit = caster;
    head.links.mTargetUnit = part;
    let original = address(head.as_ref());
    assert_eq!(db.activate_order(head, &class), (original, 0));
    session.check(PRICE, false, [2, 1, 2]);

    let mut tick = CalamityTick::begin(&db, 16.);
    assert!(tick.advance(&session.store).is_none());
    assert_eq!(db.active_count(), 0);
    session.check(PRICE, false, [1; 3]);
}

#[test]
fn clearing_a_match_discards_unexpired_orders_before_reusing_the_arena() {
    let session = Session::new(PRICE, true);
    let db = session.store.shared().environment.calamities.clone();
    session.issue(PART, true);
    session.check(0, true, [2, 1, 2]);
    let mut tick = CalamityTick::begin(&db, 16.);
    session.store.update(World::clear);
    assert_eq!(db.active_count(), 0);
    assert_eq!(db.class_count(), 1);
    assert!(tick.advance(&session.store).is_none());
    session.store.inspect(|world| assert_eq!(world.unit_count(), 0));
}
