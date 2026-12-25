//! The next engine's view (`EECPNextView`, EECPNext.h before; lane A, round 3): the snapshot of what the strategy
//! may know, built fresh each step (`next_game`), and the table the script gets (`EECPNextViewValue`,
//! EECPNextLua.cpp before): snake_case fields, arrays 1-based, per-resource values as maps by resource name, the 0/1
//! flags as booleans, classes by name. Also the orders' check (every order is refused now: the verbs are
//! data/ai/lib/verbs.lua's).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ffi::CStr;
use std::sync::Arc;

use crate::ai::lua_api::{LuaCtx, Scalar};
use crate::ai::lua_value::{OwnedKey, Value};
use crate::ai::next_save::OrderResult;
use crate::ai::{names, names_db, Session};
use crate::ids::ClassId;

/// `kNextResources`
pub const RESOURCES: usize = 5;
/// `kEECPClaimRange`, `kEECPClaimRangeStep`, `kEECPClaimRangeMax` (ee/EECPTrace.h)
pub const CLAIM_RANGE: i32 = 25;
pub const CLAIM_RANGE_STEP: i32 = 5;
pub const CLAIM_RANGE_MAX: i32 = 45;
/// `kNextMaxOrders`: orders past this many in one step are dropped (traced)
pub const MAX_ORDERS: usize = 200;
/// `kNextRefused`, `kNextReasonBadArgument`
pub const CODE_REFUSED: i32 = 2;
pub const REASON_BAD_ARGUMENT: i32 = 6;

/// A resource centre (`EECPNextSite`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Site {
    pub index: i32,
    pub id: i32,
    pub resource: i32,
    pub units: i32,
    pub amount: i32,
    pub room: i32,
    pub workers: i32,
    pub capacity: i32,
    pub x: i32,
    pub y: i32,
    pub distance: i32,
    pub claimed: i32,
    pub has_drop: i32,
    pub ready: [i32; RESOURCES],
    pub drop: [i32; RESOURCES],
    pub has_tower: i32,
    pub danger: i32,
    pub patch: i32,
    pub explored: i32,
    pub blocked: i32,
    pub holds: [i32; RESOURCES],
    pub home: i32,
    pub cause: i32,
}

/// The player's buildings of one type (`EECPNextBuildings`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Buildings {
    pub unit_type: ClassId,
    pub finished: i32,
    pub unfinished: i32,
    pub queued: i32,
    pub busy: i32,
    pub queue: i32,
}

/// The player's living land soldiers of one class (`EECPNextSoldiers`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Soldiers {
    pub unit_type: ClassId,
    pub count: i32,
    pub strength: i32,
}

/// Seen enemy soldiers near the town, by player (`EECPNextThreat`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Threat {
    pub player: i32,
    pub count: i32,
    pub strength: i32,
    pub x: i32,
    pub y: i32,
    pub distance: i32,
}

/// What the player has seen of an enemy (`EECPNextEnemy`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Enemy {
    pub player: i32,
    pub epoch: i32,
    pub era: i32,
    pub seen_army: i32,
    pub seen_strength: i32,
    pub last_seen: i32,
    pub town_x: i32,
    pub town_y: i32,
    pub towers: i32,
    pub citizens_seen: i32,
    pub citizen_x: i32,
    pub citizen_y: i32,
    pub army_x: i32,
    pub army_y: i32,
}

/// A class the player can make now (`EECPNextClassCost`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassCost {
    pub unit_type: ClassId,
    pub cost: [i32; RESOURCES],
    pub building: i32,
    pub military: i32,
    pub producer: Option<ClassId>,
    pub producers: i32,
    pub requested: i32,
    pub in_production: i32,
    pub counts_toward_epoch: i32,
}

/// An event since the last step (`EECPNextEvent`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewEvent {
    pub kind: i32,
    pub unit_type: i32,
    pub count: i32,
}

/// The view (`EECPNextView`; value-initialized: every count starts at 0).
#[derive(Clone, Debug, Default)]
pub struct View {
    pub player: i32,
    pub time: i32,
    pub epoch: i32,
    pub epoch_start: i32,
    pub last_epoch: i32,
    /// How many epochs the data has.
    pub epoch_count: i32,
    /// The era of `epoch` (`TechStore::era_number`).
    pub era: i32,
    pub advancing: i32,
    pub stock: [i32; RESOURCES],
    pub income: [i32; RESOURCES],
    pub income_total: [i32; RESOURCES],
    pub reserve: [i32; RESOURCES],
    pub gatherers: [i32; RESOURCES],
    pub wanted: [i32; RESOURCES],
    pub idle: i32,
    pub citizens: i32,
    pub boats: i32,
    pub population: i32,
    pub population_cap: i32,
    pub town_x: i32,
    pub town_y: i32,
    pub claim_range: i32,
    pub sites: Vec<Site>,
    pub site_units: Vec<Vec<i32>>,
    pub buildings: Vec<Buildings>,
    pub soldiers: Vec<Soldiers>,
    pub army_count: i32,
    pub army_strength: i32,
    pub threats: Vec<Threat>,
    pub threat_strength: i32,
    pub enemies: Vec<Enemy>,
    pub next_epoch_cost: [i32; RESOURCES],
    pub epoch2_cost: [i32; RESOURCES],
    pub sol_missing: i32,
    pub costs: Vec<ClassCost>,
    pub events: Vec<ViewEvent>,
    pub free_soldiers: i32,
    pub free_strength: i32,
    pub hunt: i32,
    pub hunters: i32,
    pub wood_x: i32,
    pub wood_y: i32,
    pub wood_distance: i32,
    pub wood_drop: i32,
    pub wood_ready: i32,
}

/// Where the view's table goes: a script's stack ([`StepView::push`]) or a tree (the traces, the save check).
/// A map's keys come in the tree's order and its field count is the one it is opened with, so the script's table
/// is the one a pushed tree would give, down to its iteration order.
trait Table {
    /// A new map of `fields` fields, or an array of `items`, inside the open one.
    fn map(&mut self, fields: usize);
    fn array(&mut self, items: usize);
    fn fields(&mut self, fields: &[(&'static CStr, Scalar<'_>)]);
    fn ints(&mut self, items: &[i32]);
    /// The open table is complete: it becomes the field `key`, or the item `index`, of the one around it.
    fn close_field(&mut self, key: &'static CStr);
    fn close_item(&mut self, index: usize);
}

/// The script's stack. Nothing here owns memory: a push may raise.
struct Stack<'l>(LuaCtx<'l>);

impl Table for Stack<'_> {
    fn map(&mut self, fields: usize) {
        self.0.create_table(0, fields as i32);
    }
    fn array(&mut self, items: usize) {
        self.0.create_table(items as i32, 0);
    }
    fn fields(&mut self, fields: &[(&'static CStr, Scalar<'_>)]) {
        self.0.set_fields(fields);
    }
    fn ints(&mut self, items: &[i32]) {
        for (i, &v) in items.iter().enumerate() {
            self.0.push_integer(v as i64);
            self.0.raw_seti(-2, i as i64 + 1);
        }
    }
    fn close_field(&mut self, key: &'static CStr) {
        self.0.set_field(-2, key);
    }
    fn close_item(&mut self, index: usize) {
        self.0.raw_seti(-2, index as i64 + 1);
    }
}

/// The open tables from the outermost, each with the size it was opened with.
#[derive(Default)]
struct TreeBuilder(Vec<(Value, usize)>);

impl TreeBuilder {
    fn field(&mut self, key: &'static CStr, value: Value) {
        let Some((Value::Map(fields), _)) = self.0.last_mut() else { panic!("a field outside a map") };
        let key = OwnedKey::Name(key.to_str().expect("a field name"));
        assert!(fields.last().is_none_or(|(last, _)| last.as_key() < key.as_key()), "{key:?} is out of order");
        fields.push((key, value));
    }
    fn close(&mut self) -> Value {
        let (value, size) = self.0.pop().expect("an open table");
        let filled = match &value {
            Value::Map(fields) => fields.len(),
            Value::Array(items) => items.len(),
            _ => unreachable!("an open table"),
        };
        assert_eq!(filled, size, "the size a table was opened with");
        value
    }
}

impl Table for TreeBuilder {
    fn map(&mut self, fields: usize) {
        self.0.push((Value::Map(Vec::with_capacity(fields)), fields));
    }
    fn array(&mut self, items: usize) {
        self.0.push((Value::Array(Vec::with_capacity(items)), items));
    }
    fn fields(&mut self, fields: &[(&'static CStr, Scalar<'_>)]) {
        for &(key, value) in fields {
            let value = match value {
                Scalar::Bool(b) => Value::Bool(b),
                Scalar::Int(n) => Value::Int(n),
                Scalar::Str(s) => Value::Str(s.to_vec()),
            };
            self.field(key, value);
        }
    }
    fn ints(&mut self, items: &[i32]) {
        let Some((Value::Array(open), _)) = self.0.last_mut() else { panic!("items outside an array") };
        open.extend(items.iter().map(|&v| Value::Int(v as i64)));
    }
    fn close_field(&mut self, key: &'static CStr) {
        let value = self.close();
        self.field(key, value);
    }
    fn close_item(&mut self, index: usize) {
        let value = self.close();
        let Some((Value::Array(open), _)) = self.0.last_mut() else { panic!("an item outside an array") };
        assert_eq!(open.len(), index);
        open.push(value);
    }
}

fn int(v: i32) -> Scalar<'static> {
    Scalar::Int(v as i64)
}

fn flag(v: i32) -> Scalar<'static> {
    Scalar::Bool(v != 0)
}

fn text(v: &CStr) -> Scalar<'_> {
    Scalar::Str(v.to_bytes())
}

/// The field `key`: the amounts by resource name (in the names' order).
fn resources(out: &mut impl Table, key: &'static CStr, v: &[i32; RESOURCES]) {
    out.map(RESOURCES);
    out.fields(&[
        (c"food", int(v[0])),
        (c"gold", int(v[3])),
        (c"iron", int(v[4])),
        (c"stone", int(v[2])),
        (c"wood", int(v[1])),
    ]);
    out.close_field(key);
}

const BLOCKED: [&CStr; 6] = [c"", c"unexplored", c"enemy_near", c"danger", c"area", c"tower"];

/// `EECPNextViewValue`: the view as the script sees it, with the last step's results. `class(type)` is
/// `EECPNextClassName`. The table stays open.
fn write_view<'a>(view: &'a View, results: &'a [OrderResult], class: impl Fn(i32) -> &'a [u8], out: &mut impl Table) {
    let name = |number| Scalar::Str(class(number));
    let class = |class: ClassId| name(class.raw().into());
    let has_wood = view.wood_x >= 0;
    out.map(43 + usize::from(has_wood));
    out.fields(&[
        (c"advancing", flag(view.advancing)),
        (c"army_count", int(view.army_count)),
        (c"army_strength", int(view.army_strength)),
        (c"boats", int(view.boats)),
    ]);
    out.array(view.buildings.len());
    for (i, b) in view.buildings.iter().enumerate() {
        out.map(6);
        out.fields(&[
            (c"busy", int(b.busy)),
            (c"finished", int(b.finished)),
            (c"queue", int(b.queue)),
            (c"queued", int(b.queued)),
            (c"type", class(b.unit_type)),
            (c"unfinished", int(b.unfinished)),
        ]);
        out.close_item(i);
    }
    out.close_field(c"buildings");
    out.fields(&[
        (c"citizens", int(view.citizens)),
        (c"claim_range", int(view.claim_range)),
        (c"claim_range_max", int(CLAIM_RANGE_MAX)),
        (c"claim_range_min", int(CLAIM_RANGE)),
        (c"claim_range_step", int(CLAIM_RANGE_STEP)),
    ]);
    out.array(view.costs.len());
    for (i, c) in view.costs.iter().enumerate() {
        out.map(8 + usize::from(c.producer.is_some()));
        out.fields(&[(c"building", flag(c.building))]);
        resources(out, c"cost", &c.cost);
        out.fields(&[
            (c"counts_toward_epoch", flag(c.counts_toward_epoch)),
            (c"in_production", int(c.in_production)),
            (c"military", flag(c.military)),
        ]);
        if let Some(producer) = c.producer {
            out.fields(&[(c"producer", class(producer))]);
        }
        out.fields(&[
            (c"producers", int(c.producers)),
            (c"requested", int(c.requested)),
            (c"type", class(c.unit_type)),
        ]);
        out.close_item(i);
    }
    out.close_field(c"costs");
    out.array(view.enemies.len());
    for (i, n) in view.enemies.iter().enumerate() {
        out.map(14);
        out.fields(&[
            (c"army_x", int(n.army_x)),
            (c"army_y", int(n.army_y)),
            (c"citizen_x", int(n.citizen_x)),
            (c"citizen_y", int(n.citizen_y)),
            (c"citizens_seen", int(n.citizens_seen)),
            (c"epoch", int(n.epoch)),
            (c"era", int(n.era)),
            (c"last_seen", int(n.last_seen)),
            (c"player", int(n.player)),
            (c"seen_army", int(n.seen_army)),
            (c"seen_strength", int(n.seen_strength)),
            (c"towers", int(n.towers)),
            (c"town_x", int(n.town_x)),
            (c"town_y", int(n.town_y)),
        ]);
        out.close_item(i);
    }
    out.close_field(c"enemies");
    out.fields(&[(c"epoch", int(view.epoch))]);
    resources(out, c"epoch2_cost", &view.epoch2_cost);
    out.fields(&[
        (c"epoch_count", int(view.epoch_count)),
        (c"epoch_start", int(view.epoch_start)),
        (c"era", int(view.era)),
    ]);
    out.array(view.events.len());
    for (i, e) in view.events.iter().enumerate() {
        let kind = (c"kind", text(names::event_name(e.kind as i64, c"unknown")));
        out.map(3);
        match e.kind as i64 {
            names::EVENT_TRIBUTE => out.fields(&[(c"amount", int(e.count)), kind, (c"player", int(e.unit_type))]),
            names::EVENT_HELP_REQUEST => out.fields(&[(c"count", int(e.count)), kind, (c"player", int(e.unit_type))]),
            _ => out.fields(&[(c"count", int(e.count)), kind, (c"type", name(e.unit_type))]),
        }
        out.close_item(i);
    }
    out.close_field(c"events");
    out.fields(&[(c"free_soldiers", int(view.free_soldiers)), (c"free_strength", int(view.free_strength))]);
    resources(out, c"gatherers", &view.gatherers);
    out.fields(&[(c"hunt", int(view.hunt)), (c"hunters", int(view.hunters)), (c"idle", int(view.idle))]);
    resources(out, c"income", &view.income);
    resources(out, c"income_total", &view.income_total);
    out.fields(&[(c"last_epoch", int(view.last_epoch))]);
    resources(out, c"next_epoch_cost", &view.next_epoch_cost);
    out.fields(&[
        (c"player", int(view.player)),
        (c"population", int(view.population)),
        (c"population_cap", int(view.population_cap)),
    ]);
    resources(out, c"reserve", &view.reserve);
    out.array(results.len());
    for (i, r) in results.iter().enumerate() {
        let reason = if r.reason == 0 { c"none" } else { names::reason_name(r.reason as i64) };
        out.map(4);
        out.fields(&[
            (c"code", text(names::code_name(r.code as i64))),
            (c"count", int(r.count)),
            (c"reason", text(reason)),
            (c"verb", Scalar::Str(&r.verb)),
        ]);
        out.close_item(i);
    }
    out.close_field(c"results");
    out.array(view.sites.len());
    for (i, s) in view.sites.iter().enumerate() {
        let blocked = (1..=5).contains(&s.blocked).then(|| (c"blocked", text(BLOCKED[s.blocked as usize])));
        let resource =
            usize::try_from(s.resource).ok().and_then(|r| names::RESOURCES.get(r)).map(|r| (c"resource", text(r)));
        let ids = view.site_units.get(i);
        out.map(20 + [blocked.is_some(), resource.is_some(), ids.is_some()].into_iter().filter(|&set| set).count());
        out.fields(&[(c"amount", int(s.amount))]);
        out.fields(blocked.as_slice());
        out.fields(&[
            (c"capacity", int(s.capacity)),
            (c"claimed", flag(s.claimed)),
            (c"danger", int(s.danger)),
            (c"distance", int(s.distance)),
        ]);
        resources(out, c"drop", &s.drop);
        out.fields(&[
            (c"explored", flag(s.explored)),
            (c"has_drop", flag(s.has_drop)),
            (c"has_tower", flag(s.has_tower)),
        ]);
        resources(out, c"holds", &s.holds);
        out.fields(&[(c"home", flag(s.home)), (c"id", int(s.id))]);
        if let Some(ids) = ids {
            out.array(ids.len());
            out.ints(ids);
            out.close_field(c"ids");
        }
        out.fields(&[(c"index", int(s.index.wrapping_add(1))), (c"patch", flag(s.patch))]);
        resources(out, c"ready", &s.ready);
        out.fields(resource.as_slice());
        out.fields(&[
            (c"room", int(s.room)),
            (c"units", int(s.units)),
            (c"workers", int(s.workers)),
            (c"x", int(s.x)),
            (c"y", int(s.y)),
        ]);
        out.close_item(i);
    }
    out.close_field(c"sites");
    out.fields(&[(c"sol_missing", int(view.sol_missing))]);
    out.array(view.soldiers.len());
    for (i, s) in view.soldiers.iter().enumerate() {
        out.map(3);
        out.fields(&[(c"count", int(s.count)), (c"strength", int(s.strength)), (c"type", class(s.unit_type))]);
        out.close_item(i);
    }
    out.close_field(c"soldiers");
    resources(out, c"stock", &view.stock);
    out.fields(&[(c"threat_strength", int(view.threat_strength))]);
    out.array(view.threats.len());
    for (i, t) in view.threats.iter().enumerate() {
        out.map(6);
        out.fields(&[
            (c"count", int(t.count)),
            (c"distance", int(t.distance)),
            (c"player", int(t.player)),
            (c"strength", int(t.strength)),
            (c"x", int(t.x)),
            (c"y", int(t.y)),
        ]);
        out.close_item(i);
    }
    out.close_field(c"threats");
    out.fields(&[(c"time", int(view.time)), (c"town_x", int(view.town_x)), (c"town_y", int(view.town_y))]);
    resources(out, c"wanted", &view.wanted);
    if has_wood {
        out.map(5);
        out.fields(&[
            (c"distance", int(view.wood_distance)),
            (c"has_drop", flag(view.wood_drop)),
            (c"ready", flag(view.wood_ready)),
            (c"x", int(view.wood_x)),
            (c"y", int(view.wood_y)),
        ]);
        out.close_field(c"wood");
    }
}

/// What a step gives the script: the view and the last step's results, with the names of the classes in them.
pub struct StepView {
    pub view: View,
    pub results: Vec<OrderResult>,
    pub session: Arc<Session>,
}

impl StepView {
    /// Pushes the table onto the script's stack.
    pub(super) fn push(&self, l: LuaCtx<'_>) {
        let class = |t| match names_db::class_name_ref(&self.session, i64::from(t)) {
            Cow::Borrowed(name) => name,
            Cow::Owned(name) => l.copy_bytes(&name),
        };
        write_view(&self.view, &self.results, class, &mut Stack(l));
    }

    pub fn to_value(&self) -> Value {
        let view = &self.view;
        let types = (view.buildings.iter().map(|b| b.unit_type))
            .chain(view.soldiers.iter().map(|s| s.unit_type))
            .chain(view.costs.iter().flat_map(|c| [Some(c.unit_type), c.producer]).flatten())
            .map(|class| class.raw().into())
            .chain(view.events.iter().map(|e| e.unit_type));
        let names: BTreeMap<i32, _> =
            types.map(|t| (t, names_db::class_name_ref(&self.session, i64::from(t)))).collect();
        let mut tree = TreeBuilder::default();
        write_view(view, &self.results, |t| &names[&t], &mut tree);
        tree.close()
    }
}

/// A step's orders run: the trace lines (event, text) and the results.
pub type Orders = (Vec<(&'static str, String)>, Vec<OrderResult>);

/// What `EECPNextRunOrders` does with a step's orders: Err(message) when they are not an array of orders (a
/// `next.error` line), else the trace lines (event, text) in order and the results. Every order is refused as
/// bad_argument with verb "?" (stage 6: the verbs are data/ai/lib/verbs.lua's).
pub fn run_orders(orders: &Value) -> Result<Orders, &'static str> {
    let items = match orders {
        Value::Nil => return Ok((Vec::new(), Vec::new())),
        Value::Map(m) if m.is_empty() => return Ok((Vec::new(), Vec::new())),
        Value::Array(a) => a,
        _ => return Err("the orders must be an array of tables {verb = ...}"),
    };
    let mut lines = Vec::new();
    let mut n = items.len();
    if n > MAX_ORDERS {
        lines.push(("next.orders", format!("dropped={} (at most {} a step)", n - MAX_ORDERS, MAX_ORDERS)));
        n = MAX_ORDERS;
    }
    let mut results = Vec::new();
    for order in &items[..n] {
        let why = match order {
            Value::Map(m) => match m.iter().find(|(k, _)| *k == OwnedKey::Str(b"verb".to_vec())) {
                Some((_, Value::Str(verb))) => format!("unknown verb {}", String::from_utf8_lossy(verb)),
                _ => "no verb".to_string(),
            },
            _ => "an order is a table {verb = ...}".to_string(),
        };
        lines.push(("next.order", format!("verb=? ({why}) result=refused reason=bad_argument n=0")));
        results.push(OrderResult { verb: b"?".to_vec(), code: CODE_REFUSED, reason: REASON_BAD_ARGUMENT, count: 0 });
    }
    Ok((lines, results))
}

/// `EECPNextOneLine`: one line of trace text (no line breaks or tabs, at most 400 bytes)
pub fn one_line(text: &[u8]) -> Vec<u8> {
    let mut line = Vec::new();
    for &c in text {
        if line.len() >= 400 {
            break;
        }
        match c {
            b'\r' => {}
            b'\n' => line.extend_from_slice(b" | "),
            b'\t' => line.push(b' '),
            _ => line.push(c),
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::lua_value::to_text;

    fn text(v: &Value) -> String {
        let mut out = Vec::new();
        to_text(v, &mut out);
        String::from_utf8(out).unwrap()
    }

    fn view_text(view: View, results: Vec<OrderResult>) -> String {
        text(&StepView { view, results, session: Default::default() }.to_value())
    }

    #[test]
    fn a_tribute_event_carries_the_sender_and_amount() {
        let mut view = View::default();
        view.events.push(ViewEvent { kind: names::EVENT_TRIBUTE as i32, unit_type: 3, count: 200 });
        let t = view_text(view, Vec::new());
        assert!(t.contains("events=[{amount=200,kind=\"tribute\",player=3}]"), "{t}");
    }

    #[test]
    fn a_help_request_carries_the_sender_and_count() {
        let mut view = View::default();
        view.events.push(ViewEvent { kind: names::EVENT_HELP_REQUEST as i32, unit_type: 2, count: 3 });
        let t = view_text(view, Vec::new());
        assert!(t.contains("events=[{count=3,kind=\"help_request\",player=2}]"), "{t}");
    }

    #[test]
    fn the_view_table() {
        let mut view = View { player: 2, wood_x: -1, ..Default::default() };
        view.stock[0] = 100;
        view.sites.push(Site {
            index: 0,
            id: 41,
            resource: 3,
            blocked: 5,
            x: 4,
            y: 5,
            claimed: 1,
            ..Default::default()
        });
        view.site_units.push(vec![41, 42]);
        view.costs.push(ClassCost { unit_type: ClassId::new(7), ..Default::default() });
        view.events.push(ViewEvent { kind: 9, unit_type: 7, count: 1 });
        let t = view_text(view, vec![OrderResult { verb: b"?".to_vec(), code: 2, reason: 6, count: 0 }]);
        assert!(t.starts_with("{advancing=false,army_count=0,army_strength=0,boats=0,buildings=[],citizens=0,"), "{t}");
        assert!(t.contains("claim_range_max=45,claim_range_min=25,claim_range_step=5,"));
        assert!(t.contains("costs=[{building=false,cost={food=0,gold=0,iron=0,stone=0,wood=0},counts_toward_epoch=false,in_production=0,military=false,producers=0,requested=0,type=\"dbobjects_7\"}]"));
        assert!(t.contains("events=[{count=1,kind=\"unknown\",type=\"dbobjects_7\"}]"));
        assert!(t.contains("results=[{code=\"refused\",count=0,reason=\"bad_argument\",verb=\"?\"}]"));
        assert!(t.contains("blocked=\"tower\",capacity=0,claimed=true,"));
        assert!(t.contains("ids=[41,42],index=1,"));
        assert!(t.contains("resource=\"gold\","));
        assert!(t.contains("stock={food=100,"));
        assert!(!t.contains("wood={"));
    }

    #[test]
    fn orders_are_refused() {
        assert!(run_orders(&Value::Nil).unwrap().1.is_empty());
        assert!(run_orders(&Value::Map(Vec::new())).unwrap().1.is_empty());
        assert!(run_orders(&Value::Int(3)).is_err());
        let order = Value::Map(vec![(OwnedKey::Str(b"verb".to_vec()), Value::Str(b"build".to_vec()))]);
        let (lines, results) = run_orders(&Value::Array(vec![order, Value::Int(1), Value::Map(Vec::new())])).unwrap();
        assert_eq!(lines[0].1, "verb=? (unknown verb build) result=refused reason=bad_argument n=0");
        assert_eq!(lines[1].1, "verb=? (an order is a table {verb = ...}) result=refused reason=bad_argument n=0");
        assert_eq!(lines[2].1, "verb=? (no verb) result=refused reason=bad_argument n=0");
        assert_eq!(results.len(), 3);
        let many = Value::Array(vec![Value::Nil; 205]);
        let (lines, results) = run_orders(&many).unwrap();
        assert_eq!(lines[0], ("next.orders", "dropped=5 (at most 200 a step)".to_string()));
        assert_eq!(results.len(), 200);
    }

    #[test]
    fn one_line_text() {
        assert_eq!(one_line(b"a\r\nb\tc"), b"a | b c");
        assert_eq!(one_line(&[b'x'; 500]).len(), 400);
    }
}
