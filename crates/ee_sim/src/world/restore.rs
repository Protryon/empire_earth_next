//! Saved objects repair their links in registration order, interleaving
//! game-owned managers with units from the simulation arena.
use crate::ids::{CalamityHelperHandle, DoppelgangerId, EffectManagerHandle, EnvironmentHandle};

/// Registration stores the image ID. During repair the same order carries
/// an owned image operation ready for media callbacks outside the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restorable<Image = DoppelgangerId> {
    Effects(EffectManagerHandle),
    Environment(EnvironmentHandle),
    Calamities(CalamityHelperHandle),
    Doppelganger(Image),
}

#[derive(Default, Debug)]
pub struct Restorables(Vec<Restorable>);

impl Restorables {
    pub fn push(&mut self, item: Restorable) {
        self.0.push(item);
    }

    /// Before the repair pass starts, forget an object that a later chunk
    /// superseded. Its replacement joins at its own position in the stream.
    /// Release the World borrow before invoking a destructor.
    pub fn unregister(&mut self, old: Restorable) {
        self.0.retain(|item| *item != old);
    }

    /// Copy one entry out of the World before repair. Entries appended
    /// during a repair are visible to the next iteration of the same pass.
    pub fn at(&self, index: usize) -> Option<Restorable> {
        self.0.get(index).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CalamityHelperHandle, DoppelgangerId, EffectManagerHandle, EnvironmentHandle, Restorable, Restorables,
    };
    use Restorable::{Calamities, Doppelganger, Environment};

    fn effects(manager: usize) -> Restorable {
        Restorable::Effects(EffectManagerHandle::fixture(manager))
    }

    #[test]
    fn replaced_managers_rejoin_after_interleaved_unit_repairs() {
        let mut queue = Restorables::default();
        let a = Doppelganger(DoppelgangerId::from_raw(1 << 32).unwrap());
        let b = Doppelganger(DoppelgangerId::from_raw((1 << 32) + 1).unwrap());
        for item in
            [effects(7), a, Environment(EnvironmentHandle::fixture(8)), Calamities(CalamityHelperHandle::fixture(9)), b]
        {
            queue.push(item);
        }
        queue.unregister(Environment(EnvironmentHandle::fixture(8)));
        queue.push(Environment(EnvironmentHandle::fixture(10)));
        queue.unregister(effects(7));
        queue.push(effects(8));
        queue.unregister(Calamities(CalamityHelperHandle::fixture(9)));
        queue.push(Calamities(CalamityHelperHandle::fixture(11)));
        assert_eq!(queue.at(0), Some(a));
        assert_eq!(queue.at(1), Some(b));
        assert_eq!(queue.at(2), Some(Environment(EnvironmentHandle::fixture(10))));
        assert_eq!(queue.at(3), Some(effects(8)));
        assert_eq!(queue.at(4), Some(Calamities(CalamityHelperHandle::fixture(11))));
        assert_eq!(queue.at(5), None);
    }

    #[test]
    fn mixed_repair_order_includes_registrations_during_the_pass() {
        use crate::world::game_hooks::WorldStore;
        let loading = WorldStore::default();
        let other = WorldStore::default();
        let d = Doppelganger(DoppelgangerId::from_raw(1 << 32).unwrap());
        loading.update(|world| {
            world.restorables.push(effects(7));
            world.restorables.push(d);
            world.restorables.push(Environment(EnvironmentHandle::fixture(9)));
        });
        other.update(|world| world.restorables.push(effects(1)));
        let mut seen = Vec::new();
        while let Some(item) = loading.inspect(|world| world.restorables.at(seen.len())) {
            seen.push(item);
            if item == d {
                loading.update(|world| world.restorables.push(Calamities(CalamityHelperHandle::fixture(5))));
            }
        }
        assert_eq!(
            seen,
            [effects(7), d, Environment(EnvironmentHandle::fixture(9)), Calamities(CalamityHelperHandle::fixture(5))]
        );
        loading.update(crate::World::abandon_load);
        assert!(loading.inspect(|world| world.restorables.is_empty()));
        assert_eq!(other.inspect(|world| world.restorables.at(0)), Some(effects(1)));
    }
}
