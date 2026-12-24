//! A tribute from the form's clicks to the receiver's store, through the messages the form sends.

use std::collections::BTreeMap;

use ee_sim::ids::PlayerId;
use ee_sim::netmsg::bodies::replay::{Cursor, Message, Rules};
use ee_sim::netmsg::records::EE_NETMSG_RECORD_BYTES;
use ee_sim::records::{EeRtsWorldFields, EeWorldFields};
use ee_sim::world::game_hooks::{GameSession, WorldStore};
use ee_sim::world::{view::PublishedWorld, Player};

use super::*;
use crate::hud::hud_sends::{self, Msg};

const LOCAL: PlayerId = PlayerId::new(2).unwrap();
const RECEIVER: PlayerId = PlayerId::new(3).unwrap();
const PLAYERS: u32 = 4;
const SLOT: u8 = 7;

/// The form's controls, and the messages it sent since the last click.
#[derive(Default)]
struct Controls {
    labels: BTreeMap<u32, Vec<u8>>,
    checks: BTreeMap<u32, bool>,
    tributes: BTreeMap<u32, i32>,
    control: Option<Control>,
    shift: bool,
    closed: bool,
    sent: Vec<Msg>,
}

impl DiplomacyHost for Controls {
    fn shift_down(&mut self) -> bool {
        self.shift
    }
    fn close_screen(&mut self) {
        self.closed = true;
    }
    fn player_count(&mut self, _: &ee_sim::World) -> u32 {
        PLAYERS
    }
    fn current_player(&mut self, _: &ee_sim::World) -> Option<PlayerId> {
        Some(LOCAL)
    }
    fn has_player(&mut self, _: &ee_sim::World) -> bool {
        true
    }
    fn teams_locked(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn is_multiplayer(&mut self, _: &ee_sim::World) -> bool {
        true
    }
    fn is_server(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn player(&mut self, player: PlayerId, world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
        crate::hud::hud_views::diplomacy_player(player, || true, world)
    }
    fn player_name(&mut self, _: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        Vec::new()
    }
    fn civilization_name(&mut self, _: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        Vec::new()
    }
    fn event_control(&mut self) -> Option<Control> {
        self.control
    }
    fn hide(&mut self, _: Control) {}
    fn checked(&mut self, control: Control) -> bool {
        let control = control.number();
        self.checks.get(&control).copied().unwrap_or_default()
    }
    fn set_checked(&mut self, control: Control, checked: bool) {
        let control = control.number();
        self.checks.insert(control, checked);
    }
    fn set_toggle_event(&mut self, _: Control, _: DiplomacyEvent) {}
    fn set_click_event(&mut self, _: Control, _: DiplomacyEvent) {}
    fn set_right_click_event(&mut self, _: Control, _: DiplomacyEvent) {}
    fn set_label(&mut self, control: Control, text: &[u8]) {
        let control = control.number();
        self.labels.insert(control, text.to_vec());
    }
    fn label_number(&mut self, control: Control) -> i32 {
        let control = control.number();
        crate::campaign::atoi(&self.labels[&control])
    }
    fn tribute(&mut self, control: Control) -> i32 {
        let control = control.number();
        self.tributes.get(&control).copied().unwrap_or_default()
    }
    fn set_tribute(&mut self, control: Control, amount: i32) {
        let control = control.number();
        self.tributes.insert(control, amount);
    }
    fn string(&mut self, _: u32, _: &mut ee_sim::World) -> Vec<u8> {
        Vec::new()
    }
    fn change_resource(&mut self, player: PlayerId, resource: Resource, amount: u32, add: bool) {
        self.sent.push(hud_sends::change_resource(player, resource, amount, add));
    }
    fn send_stance(&mut self, player: PlayerId, hostile: bool) {
        self.sent.push(hud_sends::stance(player, hostile));
    }
    fn send_custom_chat(&mut self, player: PlayerId, selected: bool) {
        self.sent.push(hud_sends::custom_chat(player, selected));
    }
    fn pay_tribute(&mut self, to: PlayerId, amounts: [u32; 5]) {
        self.sent.push(hud_sends::tribute(to, &amounts));
    }
}

/// A game of three players and the second one's open form.
struct Table {
    store: WorldStore,
    form: Controls,
    _session: GameSession,
}

impl Table {
    fn new(fee: f32, stock: [i32; 5]) -> Self {
        let mut world = ee_sim::World::new();
        let mut rts = EeRtsWorldFields { mNumPlayers: PLAYERS, ..Default::default() };
        for index in 1..PLAYERS {
            let id = PlayerId::from_index(index as usize).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = index;
            player.rts.mSlot = if id == LOCAL { SLOT } else { id.raw() };
            player.fields.mTributeFee = fee;
            player.saved.mResourceCaps[2..].copy_from_slice(&stock);
            assert!(world.set_player(id, player).is_none());
            world.initialize_player_groups(id);
            rts.mPlayers[index as usize] = world.player_key(id);
        }
        let fields = EeWorldFields { mCurrentPlayer: LOCAL.raw().into(), ..Default::default() };
        let records = PublishedWorld::standalone(rts, fields, Default::default(), Default::default());
        let session = GameSession::publish(&mut world, records);
        let mut table = Self { store: WorldStore::new(world), form: Controls::default(), _session: session };
        table.event(DiplomacyEvent::Open);
        table
    }

    /// The form's event, then the messages it sent, as the game runs them.
    fn event(&mut self, event: DiplomacyEvent) {
        self.store.update(|world| dispatch(&mut self.form, event, world));
        for message in std::mem::take(&mut self.form.sent) {
            let record = crate::gamecpp::mrecord::action_record(message.kind.into(), &message.values);
            let fields: [u8; EE_NETMSG_RECORD_BYTES] = crate::gamecpp::mrecord::fixed_fields(record);
            crate::gamecpp::mrecord::release(record);
            let mut message = Message { slot: SLOT, target: 0xff, kind: message.kind, fast: 0, fields, list: &[] };
            let rules = Rules { ticks_per_second: 20, cheats_enabled: false, victory: None };
            let header = ee_sim::netmsg::batch::TickHeader { inputs: 1, ticks: 1, speed_divisor: 1 };
            Cursor::default().play(&self.store, rules, header, std::slice::from_mut(&mut message)).unwrap();
        }
    }

    /// A left or right click on the receiver's button of `resource`.
    fn click(&mut self, event: DiplomacyEvent, resource: Resource, shift: bool) {
        (self.form.control, self.form.shift) = (Some(Self::button(resource)), shift);
        self.event(event);
    }

    fn button(resource: Resource) -> Control {
        Control::Row(row_of(RECEIVER, LOCAL), Cell::Tribute(resource))
    }

    fn tribute(&mut self, resource: Resource) -> i32 {
        self.form.tribute(Self::button(resource))
    }

    /// Players 1 to 3's food, wood, stone, gold and iron.
    fn stores(&self) -> [[i32; 5]; 3] {
        self.store.inspect(|world| {
            [1, 2, 3].map(|index| {
                let caps = &world.player(PlayerId::new(index).unwrap()).unwrap().saved.mResourceCaps;
                Resource::ALL.map(|r| caps[r as usize])
            })
        })
    }

    fn held(&self) -> [u32; 5] {
        self.store.inspect(|world| world.player(LOCAL).unwrap().fields.mTributeHeld)
    }
}

const STOCK: [i32; 5] = [3000, 3100, 3200, 3300, 3400];
/// The fee of a new game, the one after its technology or civilization power, and none.
const FEES: [f32; 3] = [0.4, 0.2, 0.0];

#[test]
fn a_tribute_reaches_the_receiver_in_the_resource_the_player_clicked() {
    use DiplomacyEvent::{Accept, TributeLower, TributeRaise};
    // The clicks that raise each resource: food by 100, wood by 200 and so on, iron by 500 at once.
    let clicks: [&[bool]; 5] = [&[false], &[false; 2], &[false; 3], &[false; 4], &[true]];
    let alone = Resource::ALL.map(|r| vec![r]);
    for fee in FEES {
        for resources in alone.iter().cloned().chain([Resource::ALL.to_vec()]) {
            let mut table = Table::new(fee, STOCK);
            let mut amounts = [0; 5];
            for &r in &resources {
                for &shift in clicks[r.index()] {
                    table.click(TributeRaise, r, shift);
                }
                // One step too many, taken back.
                table.click(TributeRaise, r, false);
                table.click(TributeLower, r, false);
                amounts[r.index()] = 100 * (r.index() as i32 + 1);
                assert_eq!(table.tribute(r), amounts[r.index()]);
            }
            let cost = amounts.map(|a| a + (fee * a as f32) as i32);
            let less = |from: [i32; 5], by: [i32; 5]| std::array::from_fn(|k| from[k] - by[k]);
            assert_eq!(table.stores(), [STOCK, less(STOCK, cost), STOCK], "{resources:?} taken, fee {fee}");
            assert_eq!(table.held(), cost.map(|c| c as u32), "{resources:?} held, fee {fee}");
            table.event(Accept);
            let paid = [STOCK, less(STOCK, cost), less(STOCK, amounts.map(|a| -a))];
            assert_eq!(table.stores(), paid, "{resources:?} paid, fee {fee}");
            assert_eq!(table.held(), [0; 5], "{resources:?} left, fee {fee}");
            assert!(table.form.closed);
        }
    }
}

/// A store the fee empties: the form offers the odd rest.
#[test]
fn a_poor_players_last_resources_are_paid_whole() {
    for fee in FEES {
        for r in Resource::ALL {
            let mut table = Table::new(fee, [137, 52, 9, 1, 211]);
            let before = table.stores();
            for _ in 0..3 {
                table.click(DiplomacyEvent::TributeRaise, r, false);
            }
            let amount = table.tribute(r);
            table.event(DiplomacyEvent::Accept);
            let after = table.stores();
            let k = r.index();
            assert_eq!(after[2][k] - before[2][k], amount, "{r:?}, fee {fee}");
            // Each click takes whole resources, so several may take one less than the whole fee.
            let cost = amount + (fee * amount as f32) as i32;
            let taken = before[1][k] - after[1][k];
            assert!((cost - 2..=cost).contains(&taken), "{r:?}, fee {fee}: {taken} for {cost}");
            assert_eq!(table.held(), [0; 5], "{r:?}, fee {fee}");
        }
    }
}

#[test]
fn a_form_closed_without_paying_leaves_the_store_as_it_was() {
    use DiplomacyEvent::{Cancel, Clear, TributeLower, TributeRaise};
    for fee in FEES {
        for stock in [STOCK, [137, 52, 9, 1, 211]] {
            for close in [Cancel, Clear] {
                let mut table = Table::new(fee, stock);
                for r in Resource::ALL {
                    table.click(TributeRaise, r, true);
                    table.click(TributeRaise, r, false);
                    table.click(TributeLower, r, false);
                }
                assert_ne!(table.stores()[1], stock);
                table.event(close);
                assert_eq!(table.stores(), [stock; 3], "{close:?}, fee {fee}");
                assert_eq!(table.held(), [0; 5], "{close:?}, fee {fee}");
            }
        }
    }
}
