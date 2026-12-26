//! Convert player intent to the same validated records consumed by native replay.
use ee_sim::{
    ids::PlayerId,
    message_ids::GameMessageKind as Kind,
    netmsg::{
        bodies::replay::Message,
        records::{record_member, EE_NETMSG_RECORD_BYTES},
    },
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
    fn field(&mut self, index: u32, bytes: &[u8]) {
        let field = record_member(self.kind, index).expect("order field");
        self.fields[field.offset..field.offset + bytes.len()].copy_from_slice(bytes);
    }
    fn number(&mut self, index: u32, value: u32) {
        self.field(index, &value.to_le_bytes());
    }
    fn flag(&mut self, index: u32, value: bool) {
        self.field(index, &[value.into()]);
    }
    fn point(&mut self, index: u32, at: [f32; 2]) {
        self.field(index, &[at[0].to_le_bytes(), at[1].to_le_bytes()].concat());
    }
}

pub fn encode(world: &World, me: PlayerId, order: &Order, sequence: u8) -> Result<Vec<Packet>, &'static str> {
    let player = world.player(me).ok_or("Missing player")?;
    let slot = player.rts.slot;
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
        let Some(unit) = world.units().get_by_saved(ee_sim::ids::SavedUnitId::new(id)) else { continue };
        if unit.rts.player == Some(me) && unit.rts.is_valid && !unit.rts.is_queued_for_delete && !active.contains(&id) {
            select.list.extend(id.to_le_bytes());
            active.push(id);
        }
        if active.len() >= 200 {
            break;
        }
    }
    let actor = *active.first().ok_or("Select a unit you control")?;
    let kind = match order.kind.as_str() {
        "ground" => Kind::AttackGround,
        "unload" => Kind::UnloadTransport,
        "farm" => Kind::SmartFarmers,
        "move" => Kind::PathTo,
        "stop" => Kind::StopActiveGroup,
        "explore" => Kind::Explore,
        "attack" => Kind::AttackUnit,
        "gather" => Kind::GatherResource,
        "repair" => Kind::RepairUnit,
        "build" => Kind::BuildUnit,
        "research" => Kind::ResearchTechnology,
        "rally" => Kind::SetRallyGoal,
        "garrison" => Kind::LoadGarrison,
        "heal" => Kind::HealUnit,
        "drop" => Kind::DropoffResource,
        _ => return Err("Unknown order"),
    };
    let mut command = Packet::new(slot, kind, sequence);
    let queued = order.queued;
    let at = order.at;
    if !at.iter().all(|n| n.is_finite() && *n >= 0. && *n < world.map().map_or(0, |map| map.size()) as f32) {
        return Err("Outside the map");
    }
    if matches!(kind, Kind::ResearchTechnology | Kind::BuildUnit) {
        let class = world
            .units()
            .get_by_saved(ee_sim::ids::SavedUnitId::new(actor))
            .and_then(|u| u.unit.unit_class)
            .ok_or("Missing producer")?;
        let option = crate::technology::choice(world, me, class, order.tech).ok_or("Cannot produce that here")?;
        if !option.available || option.place != (kind == Kind::BuildUnit) {
            return Err("Technology unavailable");
        }
        if option.price.into_iter().enumerate().any(|(i, price)| price > player.saved.resource_caps[i + 2]) {
            return Err("Insufficient resources");
        }
    }
    match kind {
        Kind::AttackGround => {
            command.number(1, at[0].to_bits());
            command.number(2, at[1].to_bits());
        }
        Kind::UnloadTransport => {
            command.number(2, at[0] as u32);
            command.number(3, at[1] as u32);
        }
        Kind::PathTo => {
            command.number(2, at[0].to_bits());
            command.number(3, at[1].to_bits());
            command.flag(6, queued);
            command.flag(7, true);
        }
        Kind::BuildUnit => {
            command.point(1, at);
            command.number(2, order.tech);
            command.flag(3, queued);
        }
        Kind::ResearchTechnology => {
            command.number(1, actor);
            command.number(2, order.tech);
            command.flag(3, queued);
        }
        Kind::SetRallyGoal => {
            command.point(1, at);
            command.number(2, order.target.unwrap_or(u32::MAX));
            command.number(3, actor);
            command.flag(4, queued);
        }
        Kind::Explore | Kind::StopActiveGroup => {}
        _ => {
            let id = order.target.ok_or("Choose a target")?;
            let target =
                world.units().get_by_saved(ee_sim::ids::SavedUnitId::new(id)).ok_or("Target no longer exists")?;
            let [x, y] = target.rts.tile_xy.ok_or("Target is off the map")?;
            if !target.rts.is_valid
                || (!player.rts.sees_all
                    && world
                        .map()
                        .and_then(|m| m.tile(x.into(), y.into()))
                        .is_none_or(|t| t.visibility(me.index()) < 2))
            {
                return Err("Target lost");
            }
            command.number(1, id);
            if matches!(kind, Kind::AttackUnit | Kind::GatherResource | Kind::RepairUnit) {
                command.flag(2, queued);
            }
        }
    }
    Ok(vec![select, command])
}
