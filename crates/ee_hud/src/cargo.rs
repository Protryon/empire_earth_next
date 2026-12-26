//! Selection icons, transport unloading and launching individual aircraft.
use ee_data::known;
use ee_sim::{
    controls::{ActionValue, Command as Msg},
    ids::{FamilyId, SavedUnitId},
    message_ids::GameMessageKind as Kind,
    units::goals,
    world::UnitView,
    World,
};

#[derive(Debug, PartialEq, Eq)]
pub struct UnitClass {
    pub transport: bool,
    pub air_base: bool,
    pub paratrooper_bomber: bool,
    pub family: FamilyId,
}

#[derive(Debug)]
pub enum Order {
    Select(SavedUnitId),
    Remove(SavedUnitId),
    Unload { transport: SavedUnitId, cargo: SavedUnitId },
    Scramble { aircraft: SavedUnitId, tile: (i32, i32) },
}

impl UnitClass {
    fn of(view: &UnitView<'_>) -> Option<Self> {
        let class = view.class()?;
        let fields = &class.unit_class().fields;
        Some(Self {
            transport: fields.is_transport(),
            air_base: fields.is_air_base(),
            paratrooper_bomber: fields.is_paratrooper_bomber,
            family: fields.family,
        })
    }

    pub fn queue(&self) -> Option<u8> {
        match self.family {
            known::family::AIRCRAFT | known::family::SPACE_FIGHTER => Some(1),
            known::family::BOMBER if !self.paratrooper_bomber => Some(2),
            known::family::ATOMIC_BOMBER => Some(3),
            _ => None,
        }
    }
}

/// Re-read the carried unit and the base queues when the click arrives.
/// A queued flight mission owns the aircraft until the queue clears.
pub fn release(world: &World, unit: &UnitView<'_>) -> Option<Order> {
    let carrier = unit.container()?;
    if !unit.valid() || !carrier.valid() || carrier.player_id() != unit.player_id() {
        return None;
    }
    let class = UnitClass::of(&carrier)?;
    let cargo = SavedUnitId::new(unit.id());
    if class.transport {
        return Some(Order::Unload { transport: SavedUnitId::new(carrier.id()), cargo });
    }
    if class.air_base {
        let queue = UnitClass::of(unit)?.queue();
        if queue.is_some_and(|q| goals::queued_goal_in(carrier.key(), q.into(), world).is_some())
            || goals::queued_goal_in(unit.key(), 1, world).is_some()
        {
            return None;
        }
        let (x, y) = carrier.tile_xy()?;
        return Some(Order::Scramble { aircraft: cargo, tile: (x as i32, y as i32) });
    }
    None
}

/// Selection orders carry saved IDs and signed tile coordinates until
/// encoding the network record. No packed tile or unit handle leaves the HUD.
pub fn icon_bar(order: Order) -> Msg {
    let id = |id: SavedUnitId| ActionValue::from(id.raw() as i32);
    let (kind, values) = match order {
        Order::Select(unit) => (Kind::SelectUnit, vec![id(unit)]),
        Order::Unload { transport, cargo } => {
            (Kind::ImmediateCargoUnload, vec![id(transport), id(cargo), false.into()])
        }
        Order::Scramble { aircraft, tile: (x, y) } => (Kind::ScrambleAircraft, vec![x.into(), y.into(), id(aircraft)]),
        Order::Remove(unit) => (Kind::RemoveUnitFromSelectedGroup, vec![id(unit)]),
    };
    Msg { kind, values }
}
