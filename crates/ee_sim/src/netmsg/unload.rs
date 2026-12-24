//! Immediate unload targets two saved IDs. The sender's current selection
//! is irrelevant after the command passes the fast-selection check.
use super::{accepted::linked_unit, Record};
use crate::ids::{PlayerHandle, UnitHandle, UnitId};
use crate::message_ids::GameMessageKind as Kind;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
use crate::units::cu_cargo::Passenger;
use crate::World;

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub struct AcceptedUnload {
    transport: u32,
    cargo: u32,
}

#[derive(Debug, PartialEq, Eq)]
struct Unload {
    transport: UnitId,
    carrier: UnitHandle,
    passenger: Passenger,
}

impl AcceptedUnload {
    pub fn decode(kind: Kind, fields: &mut [u8; EE_NETMSG_RECORD_BYTES]) -> Option<Self> {
        Self::from_record(&Record::new(kind, fields))
    }

    pub(super) fn from_record(record: &Record<'_>) -> Option<Self> {
        // The third wire member is reserved. Do not reinterpret it as a force flag.
        (record.message_type == Kind::ImmediateCargoUnload)
            .then(|| Self { transport: record.u32(1), cargo: record.u32(2) })
    }

    /// Check health on the addressed part, then disability and membership
    /// on the linked complex units. Neither ID alone authorizes a release.
    fn resolve(self, world: &World) -> Option<Unload> {
        let units = world.units();
        let transport = units.id_of_handle(linked_unit(world, self.transport)?)?;
        let source = units.get(transport)?;
        if source.unit.hit_points <= 0 {
            return None;
        }
        let carrier = source.unit.complex_unit?;
        let hold = &units.get(carrier)?.complex;
        if hold.is_disabled {
            return None;
        }
        let passenger = units.get_by_handle(linked_unit(world, self.cargo)?)?.unit.complex_unit?;
        let carrier = units.key_of(carrier)?;
        let passenger = Passenger::aboard(world, Some(carrier), units.key_of(passenger))?;
        Some(Unload { transport, carrier, passenger })
    }

    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        self.into_pass().apply(owner, sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn into_pass(self) -> super::UnitPass {
        super::UnitPass::Unload(UnloadPass::Accepted(self))
    }
}

#[cfg(not(test))]
use crate::units::{
    cu_cargo::ImmediateUnload,
    player_events::{EventBatch, EventBoundary},
};

#[cfg(not(test))]
pub(super) enum UnloadPass {
    Accepted(AcceptedUnload),
    Failed(UnitId),
    Events(Box<EventBatch>),
}

#[cfg(not(test))]
pub(super) enum UnloadStep {
    Place { source: UnitId, carrier: UnitHandle, plan: ImmediateUnload },
    Notify(Box<EventBatch>, EventBoundary),
}

#[cfg(not(test))]
impl UnloadPass {
    pub(super) fn advance(self, world: &mut World) -> Option<UnloadStep> {
        let source = match self {
            Self::Accepted(input) => {
                let Unload { transport, carrier, passenger } = input.resolve(world)?;
                if let Some(plan) = ImmediateUnload::prepare(world, Some(carrier), passenger) {
                    return Some(UnloadStep::Place { source: transport, carrier, plan });
                }
                transport
            }
            Self::Failed(source) => source,
            Self::Events(mut events) => {
                let next = events.advance(world)?;
                return Some(UnloadStep::Notify(events, next));
            }
        };
        // A denied room check reports immediately. A failed search re-reads
        // the original part only after the placement callback returned.
        let Failure { player, tile, text } = Failure::read(world, source)?;
        let mut events = EventBatch::message(player?, tile, text);
        let next = events.advance(world)?;
        Some(UnloadStep::Notify(Box::new(events), next))
    }
}

#[cfg(not(test))]
impl UnloadStep {
    pub(super) fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<UnloadPass> {
        match self {
            Self::Place { source, carrier, plan } => {
                let mut game = crate::units::cu_body::game::Game::for_owner(owner);
                (!plan.run(&mut game, Some(carrier), sim_world)).then_some(UnloadPass::Failed(source))
            }
            Self::Notify(events, notice) => {
                notice.deliver(owner, sim_world);
                Some(UnloadPass::Events(events))
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Failure {
    player: Option<PlayerHandle>,
    tile: (i32, i32),
    text: i32,
}

impl Failure {
    /// Placement can reenter gameplay. Report the current class, position
    /// and owner of the original part only if its generation is still live.
    fn read(world: &World, transport: UnitId) -> Option<Self> {
        let source = world.units().get(transport)?;
        let text = source
            .unit
            .unit_class
            .and_then(|id| world.class(id))
            .filter(|class| class.fields.is_transport())
            .map_or(0, |class| crate::units::cls_dispatch::unload_message(class.fields.category));
        let player = source.rts.player.and_then(|id| world.player_key(id));
        Some(Failure { player, tile: (source.rts.tile_x, source.rts.tile_y), text })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};

    #[test]
    fn failure_follows_the_addressed_part_after_placement_and_never_its_replacement() {
        let mut world = World::new();
        let owner = PlayerId::new(1).unwrap();
        world.set_player(owner, Box::new(Player::new()));
        let class = ClassId::new(1);
        let mut row = UnitClass::new();
        row.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryFortress;
        world.unit_classes_mut().insert(class, row);
        let (transport, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (carrier, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let (cargo, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (passenger, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let input = || AcceptedUnload { transport: 0x0100_0001, cargo: 0x0100_0002 };
        for (key, complex, id) in [(transport, carrier, input().transport), (cargo, passenger, input().cargo)] {
            let part = world.units_mut().get_mut(key).unwrap();
            part.rts.unit_id = id;
            part.unit.complex_unit = Some(complex);
            let handle = part.key().unwrap();
            let bucket = &mut world.player_mut(owner).unwrap().buckets[(id & 127) as usize];
            bucket.first = Some(handle);
            bucket.count = 1;
        }
        let slot = &mut world.units_mut().get_mut(carrier).unwrap().complex;
        slot.cargo = vec![None, Some(cargo)];
        world.units_mut().get_mut(transport).unwrap().unit.hit_points = 1;
        assert_eq!(input().resolve(&world), None);
        world.units_mut().get_mut(carrier).unwrap().complex.cargo.push(Some(passenger));
        let unload = input().resolve(&world).unwrap();
        assert_eq!(Some(unload.carrier), world.units().key_of(carrier));
        assert_eq!(
            Some(unload.passenger),
            Passenger::aboard(&world, Some(unload.carrier), world.units().key_of(passenger))
        );
        assert_eq!(Failure::read(&world, unload.transport).unwrap().text, 0);
        let source = world.units_mut().get_mut(transport).unwrap();
        source.rts.tile_x = 3;
        source.rts.tile_y = 9;
        source.rts.player = Some(owner);
        source.unit.unit_class = Some(class);
        assert_eq!(
            Failure::read(&world, unload.transport),
            Some(Failure { player: world.player_key(owner), tile: (3, 9), text: 0x7c39 })
        );
        world.units_mut().remove(transport).unwrap();
        world.units_mut().insert(Box::new(Unit::new(false)), false);
        assert_eq!(Failure::read(&world, unload.transport), None);
    }
}
