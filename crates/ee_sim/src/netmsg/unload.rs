//! Immediate unload targets two saved IDs. The sender's current selection
//! is irrelevant after the command passes the fast-selection check.
use super::{accepted::linked_unit, t, Record};
use crate::ids::UnitId;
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
    carrier: u64,
    passenger: Passenger,
}

impl AcceptedUnload {
    pub fn decode(kind: u8, fields: &mut [u8; EE_NETMSG_RECORD_BYTES]) -> Option<Self> {
        Self::from_record(&Record::new(kind, fields))
    }

    pub(super) fn from_record(record: &Record<'_>) -> Option<Self> {
        // The third wire member is reserved. Do not reinterpret it as a force flag.
        (record.message_type == t::IMMEDIATE_CARGO_UNLOAD)
            .then(|| Self { transport: record.u32(1), cargo: record.u32(2) })
    }

    /// Check health on the addressed part, then disability and membership
    /// on the linked complex units. Neither ID alone authorizes a release.
    fn resolve(self, world: &World) -> Option<Unload> {
        let units = world.units();
        let transport = units.id_of_handle(linked_unit(world, self.transport)?)?;
        let source = units.get(transport)?;
        if source.unit.mHitPoints <= 0 {
            return None;
        }
        let carrier = source.unit.mComplexUnit?;
        let hold = &units.get(carrier)?.complex;
        if hold.mIsDisabled {
            return None;
        }
        let passenger = units.get_by_handle(linked_unit(world, self.cargo)?)?.unit.mComplexUnit?;
        let carrier = units.handle_of(carrier)?;
        let passenger = Passenger::aboard(world, carrier, units.handle_of(passenger)?)?;
        Some(Unload { transport, carrier, passenger })
    }

    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld) {
        use crate::units::{
            cu_body::game::Game,
            cu_cargo::ImmediateUnload,
            player_events::{EventBatch, EventBoundary},
        };
        enum Boundary {
            Place { source: UnitId, carrier: u64, plan: ImmediateUnload },
            Notify(EventBoundary),
        }

        let mut order = Some(self);
        let mut failed = None;
        let mut events = EventBatch::default();
        while let Some(boundary) = owner.update(|world| {
            if let Some(input) = order.take() {
                let Unload { transport, carrier, passenger } = input.resolve(world)?;
                if let Some(plan) = ImmediateUnload::prepare(world, carrier, passenger) {
                    return Some(Boundary::Place { source: transport, carrier, plan });
                }
                failed = Some(transport);
            }
            // A denied room check can report immediately. A failed search
            // must instead re-read the addressed part after placement.
            if let Some(source) = failed.take() {
                let Failure { player, tile, text } = Failure::read(world, source)?;
                events = EventBatch::message(player, tile, text);
            }
            events.advance(world).map(Boundary::Notify)
        }) {
            match boundary {
                Boundary::Place { source, carrier, plan } => {
                    if plan.run(&mut Game::for_owner(owner), carrier) {
                        return;
                    }
                    failed = Some(source);
                }
                Boundary::Notify(notice) => notice.deliver(owner),
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Failure {
    player: u64,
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
            .mUnitClass
            .and_then(|id| world.class(id))
            .filter(|class| class.fields.is_transport())
            .map_or(0, |class| crate::units::cls_dispatch::unload_message(class.fields.mCategory));
        let player = crate::units::rec::player_handle_in(world, source.rts.mPlayer);
        Some(Failure { player, tile: (source.rts.mTileX, source.rts.mTileY), text })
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
        row.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryFortress as u32;
        world.unit_classes_mut().insert(class, row);
        let (transport, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (carrier, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let (cargo, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (passenger, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let input = || AcceptedUnload { transport: 0x0100_0001, cargo: 0x0100_0002 };
        for (key, complex, id) in [(transport, carrier, input().transport), (cargo, passenger, input().cargo)] {
            let part = world.units_mut().get_mut(key).unwrap();
            part.rts.mUnitID = id;
            part.unit.mComplexUnit = Some(complex);
            let handle = part.as_handle();
            let bucket = &mut world.player_mut(owner).unwrap().buckets[(id & 127) as usize];
            bucket.first = handle as usize;
            bucket.count = 1;
        }
        let slot = &mut world.units_mut().get_mut(carrier).unwrap().complex;
        slot.mCargo = vec![None, Some(cargo)];
        world.units_mut().get_mut(transport).unwrap().unit.mHitPoints = 1;
        assert_eq!(input().resolve(&world), None);
        world.units_mut().get_mut(carrier).unwrap().complex.mCargo.push(Some(passenger));
        let unload = input().resolve(&world).unwrap();
        assert_eq!(Some(unload.carrier), world.units().handle_of(carrier));
        assert_eq!(
            Some(unload.passenger),
            Passenger::aboard(&world, unload.carrier, world.units().handle_of(passenger).unwrap())
        );
        assert_eq!(Failure::read(&world, unload.transport).unwrap().text, 0);
        let source = world.units_mut().get_mut(transport).unwrap();
        source.rts.mTileX = 3;
        source.rts.mTileY = 9;
        source.rts.mPlayer = Some(owner);
        source.unit.mUnitClass = Some(class);
        assert_eq!(
            Failure::read(&world, unload.transport),
            Some(Failure { player: world.player_handle(owner), tile: (3, 9), text: 0x7c39 })
        );
        world.units_mut().remove(transport).unwrap();
        world.units_mut().insert(Box::new(Unit::new(false)), false);
        assert_eq!(Failure::read(&world, unload.transport), None);
    }
}
