//! Resolve IDs and permissions at the worker boundary. Both clients pass
//! screen input to ee_sim::controls, then submit records to the same engine.
use ee_sim::{
    controls::{Click, Command, PathTo, Selection, CONTROL, SHIFT},
    ids::{PlayerId, SavedUnitId, UnitHandle},
    message_ids::GameMessageKind as Kind,
    netmsg::{bodies::replay::Message, records::EE_NETMSG_RECORD_BYTES},
    World,
};
use ee_web_api::Order;

pub struct Packet {
    slot: u8,
    kind: Kind,
    fast: u8,
    fields: [u8; EE_NETMSG_RECORD_BYTES],
    list: Vec<u8>,
}

impl Packet {
    fn new(slot: u8, kind: Kind, fast: u8) -> Self {
        Self { slot, kind, fast, fields: [0; EE_NETMSG_RECORD_BYTES], list: Vec::new() }
    }

    pub fn message(&self) -> Message<'_> {
        Message {
            slot: self.slot,
            target: 0xff,
            kind: self.kind.into(),
            fast: self.fast,
            fields: self.fields,
            list: &self.list,
        }
    }
}

fn visible(world: &World, me: PlayerId, id: u32) -> Result<UnitHandle, &'static str> {
    let u = world.units().get_by_saved(SavedUnitId::new(id)).ok_or("Target no longer exists")?;
    let [x, y] = u.rts.tile_xy.ok_or("Target is off the map")?;
    if !u.rts.is_valid
        || u.rts.is_queued_for_delete
        || u.complex.container.is_some()
        || (u.rts.player != Some(me)
            && (u.complex.is_cloaked
                || (!world.player(me).is_some_and(|p| p.rts.sees_all)
                    && world
                        .map()
                        .and_then(|m| m.tile(x.into(), y.into()))
                        .is_none_or(|t| t.visibility(me.index()) < 2))))
    {
        return Err("Target lost");
    }
    u.key().ok_or("Target lost")
}

fn resolve(world: &World, me: PlayerId, units: &[UnitHandle], order: &Order) -> Result<Command, &'static str> {
    let actor = world.units().get_by_handle(units.first().copied()).ok_or("Select a unit you control")?;
    let id = actor.rts.unit_id;
    let player = world.player(me).ok_or("Missing player")?;
    let Order { at, tech, value, queued, .. } = *order;
    let inside = |p: [f32; 2]| {
        p.into_iter().all(|n| n.is_finite() && n >= 0. && n < world.map().map_or(0, |map| map.size()) as f32)
    };
    if !inside(at) || (order.kind == "wall" && !order.end.is_some_and(inside)) {
        return Err("Outside the map");
    }
    let target = order.target.map(|t| visible(world, me, t)).transpose()?;
    let picked = || order.target.ok_or("Choose a target");
    let command = match order.kind.as_str() {
        "context" => {
            let modifiers = (u32::from(queued) * SHIFT) | (u32::from(order.control) * CONTROL);
            let click = Click { at, moves: true, modifiers, ..Default::default() };
            Selection { player: me, units }.click(click, target, world).ok_or("No order here")?
        }
        "move" => Command::path(PathTo { facing: 0., at, control: true, rotating: false, shift: queued, force: true }),
        "ground" => Command::attack_ground(at),
        "unload" => Command::unload(id, at.map(|p| p as i32)),
        "rally" => Command::rally(at, order.target, id, queued),
        "patrol" => Command::new(Kind::AddPatrolPoint, &[at.into()]),
        "stop" => Command::new(Kind::StopActiveGroup, &[]),
        "explore" => Command::new(Kind::Explore, &[]),
        "attack" | "convert" => Command::attack(picked()?, queued, order.kind == "convert"),
        "heal" => Command::heal(picked()?),
        "board" => Command::new(Kind::LoadTransport, &[picked()?.into(), (-1).into(), 0.into()]),
        "garrison" => {
            let target = world.units().get_by_handle(target).ok_or("Choose a building")?;
            let class = world.class(target.unit.unit_class.ok_or("Invalid garrison")?).ok_or("Invalid garrison")?;
            if !target.complex.is_built
                || target.rts.player != Some(me)
                || class.fields.garrison_capacity <= target.complex.garrison_count
            {
                return Err("Select a completed building with garrison space");
            }
            Command::garrison(picked()?, id)
        }
        "drop" => Command::new(Kind::DropoffResource, &[picked()?.into()]),
        "gather" => Command::new(Kind::GatherResource, &[picked()?.into(), queued.into()]),
        "repair" => Command::new(Kind::RepairUnit, &[picked()?.into(), queued.into()]),
        "farm" => Command::new(Kind::SmartFarmers, &[picked()?.into(), queued.into()]),
        "replant" => Command::new(Kind::ReplantFarms, &[(-1).into()]),
        "lock" | "unlock" => Command::new(Kind::LockUnlock, &[(order.kind == "lock").into()]),
        "disband" => Command::new(Kind::Disband, &[]),
        // Older saved order journals use "delete" for whole-group deletion.
        "delete" | "delete-one" => Command::new(Kind::KillUnit, &[(order.kind == "delete").into()]),
        "formation" if value <= 7 => Command::new(Kind::ChangeFormation, &[value.into(), true.into()]),
        "behavior" if matches!(value, 0 | 1 | 2 | 5) => Command::new(Kind::SetUnitBehavior, &[value.into()]),
        "cancel-current" | "cancel-queued" => {
            let current = order.kind == "cancel-current";
            if current && actor.complex.current_research.is_none_or(|t| t.raw() as u32 != tech) {
                return Err("Production already completed");
            }
            Command::cancel(id, tech as i32, current, !current && queued)
        }
        "build" | "place" | "wall" | "gate" | "research" => {
            let class = actor.unit.unit_class.ok_or("Missing producer")?;
            let option = crate::technology::choice(world, me, class, tech).ok_or("Cannot produce that here")?;
            if !option.available
                || option.place != (order.kind != "research")
                || option.wall != (order.kind == "wall")
                || option.gate != (order.kind == "gate")
            {
                return Err("Technology unavailable");
            }
            if option.price.into_iter().enumerate().any(|(i, price)| price > player.saved.resource_caps[i + 2]) {
                return Err("Insufficient resources");
            }
            let tech = tech as i32;
            match order.kind.as_str() {
                "research" => Command::research(id, tech, queued),
                "wall" => Command::wall(at, order.end.ok_or("Choose the end of the wall")?, tech, me),
                "gate" if (1..=4).contains(&value) => Command::gate(at, tech, value as i32, me),
                "gate" => return Err("Invalid gate alignment"),
                // Earlier turn journals already store the top left tile.
                "build" => Command::build(at, 1, tech, queued.into()),
                _ => {
                    let size = world
                        .class(ee_sim::ids::ClassId::new(option.product))
                        .ok_or("Missing building")?
                        .fields
                        .tile_size;
                    Command::build(at, size.into(), tech, queued.into())
                }
            }
        }
        _ => return Err("Unknown order"),
    };
    Ok(command)
}

pub fn encode(world: &World, me: PlayerId, order: &Order, sequence: u8) -> Result<Vec<Packet>, &'static str> {
    let slot = world.player(me).ok_or("Missing player")?.rts.slot;
    if order.kind == "resign" {
        // Even a resignation must carry the sender's last fast-selection id.
        return Ok(vec![
            Packet::new(slot, Kind::UnselectAllUnits, sequence),
            Packet::new(slot, Kind::Resign, sequence),
        ]);
    }
    let mut select = Packet::new(slot, Kind::SelectTheseUnits, sequence);
    let mut active = Vec::new();
    for &id in &order.units {
        let Some(unit) = world.units().get_by_saved(SavedUnitId::new(id)) else { continue };
        let Some(key) = unit.key() else { continue };
        if unit.rts.player == Some(me)
            && unit.rts.is_valid
            && !unit.rts.is_queued_for_delete
            && unit.complex.is_commandable
            && unit.complex.container.is_none()
            && unit.unit.unit_class != Some(ee_data::known::unit::PATHPOINT)
            && !active.contains(&key)
        {
            select.list.extend(id.to_le_bytes());
            active.push(key);
        }
        if active.len() >= 200 {
            break;
        }
    }
    let command = resolve(world, me, &active, order)?;
    let fields = command.fixed_fields().ok_or("Invalid order fields")?;
    let packet = Packet { fields, ..Packet::new(slot, command.kind, sequence) };
    Ok(vec![select, packet])
}
