//! Direct calls on the RTSUnit hierarchy. The live kind is checked at each
//! virtual boundary because destruction changes it before calling base methods.

use crate::game_ids::EEResourceType;
use crate::unit_ids::EEUnitCategory;
use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
#[cfg(not(test))]
use crate::units::rec;

/// `EEUnit::IsPassableBy(other)`: a unit that doesn't block its tile, a dead one that is no resource, or wood for a
/// unit whose terrain mask has bit 14 (it crosses forests).
pub(crate) fn unit_is_passable_by(
    world: &crate::World,
    unit: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
    other: u64,
) -> bool {
    if unit.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT {
        return super::cu_world::is_passable_by(world, unit, class, crate::ids::UnitHandle::from_u64(other));
    }
    let Some(class) = class else { return false };
    let class = &class.fields;
    !class.mBlocksTile
        || (unit.unit.mHitPoints == 0 && class.mCategory != EEUnitCategory::kUnitCategoryResource as u32)
        || (class.mResourceType == EEResourceType::kResourceWood as i32
            && crate::world::UnitView::from_world_handle(world, other)
                .and_then(|o| o.stats())
                .is_some_and(|s| (s.upgrade().fields.mTerrainMask >> 14) & 1 != 0))
}

/// The receiver of the next lifecycle callback. Never carry this choice
/// across another callback, since a destructor can change the object kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LifecycleUnit {
    pub handle: u64,
    complex: bool,
}
impl LifecycleUnit {
    pub(crate) fn read(handle: u64, row: Option<&crate::world::Unit>) -> Self {
        Self { handle, complex: row.is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT) }
    }
}

/// The virtual free may start at the live kind, or continue a complex
/// release which already removed its parts during the final holder edit.
pub(super) enum NodeEdit {
    Begin,
    Cleared(super::cu_life::PendingModelRelease, super::cu_small::ModelPlacement),
    Verified(crate::ids::UnitId),
}

impl NodeEdit {
    #[cfg(not(test))]
    pub(super) fn clear(model: super::cu_life::PendingModelRelease) -> Self {
        let cleared = model.clear_model();
        Self::Cleared(model, cleared)
    }

    pub(super) fn apply(self, mut step: super::step::UnitStep<'_>, last: bool, retire_base: bool) -> NodeRelease {
        let unit = step.handle;
        let key = match self {
            Self::Begin => return NodeRelease::begin(step, retire_base),
            Self::Cleared(model, cleared) => {
                let key = model.key;
                match model.finish_free_node(&mut step, cleared, last) {
                    Ok(true) => key,
                    Ok(false) => return NodeRelease::Replaced,
                    Err(id) => return NodeRelease::Verify(id),
                }
            }
            Self::Verified(key) => {
                if !super::eu_more::release_verified(step.world, crate::ids::UnitHandle::opt_u64(unit), key, last) {
                    return NodeRelease::Replaced;
                }
                key
            }
        };
        if retire_base {
            NodeRelease::Base(super::eu_more::BaseDestruction::begin(step.world, key))
        } else {
            NodeRelease::Done
        }
    }
}

/// Resolve the dynamic kind just before FreeNode. Only the last simple
/// reference can go straight from unlinking its node to the base destructor.
pub(super) enum NodeRelease {
    Replaced,
    Model(super::cu_life::PendingModelRelease),
    Verify(crate::ids::UnitId),
    Base(super::eu_more::BaseDestruction),
    Done,
}

impl NodeRelease {
    pub(super) fn begin(step: super::step::UnitStep<'_>, last: bool) -> Self {
        let unit = step.handle;
        if step
            .key
            .and_then(|id| step.world.units().get(id))
            .is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT)
        {
            return Self::Model(super::cu_life::PendingModelRelease::free_parts(step));
        }
        match super::eu_more::release_node(step.world, crate::ids::UnitHandle::opt_u64(unit), None) {
            Err(id) => Self::Verify(id),
            Ok(()) if last => Self::Base(super::eu_more::BaseDestruction::after_free(
                step.world,
                crate::ids::UnitHandle::opt_u64(unit),
            )),
            Ok(()) => Self::Done,
        }
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::{cu_body, cu_body::game::Game as Complex, cu_life, cu_misc, eu_more};

    use crate::world::game_hooks::GameWorld;

    fn is_complex(owner: &dyn GameWorld, unit: u64, sim_world: &crate::World) -> bool {
        rec::with_unit_in(owner, unit, |u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT, sim_world)
            .unwrap_or(false)
    }

    /// Copying a transport can recursively convert its passengers. Resolve
    /// object kinds first, then compare the players only at the transfer step.
    pub(crate) fn copy_from(
        owner: &dyn GameWorld,
        unit: u64,
        source: u64,
        transfer: impl FnOnce(u64, cu_life::PassengerTransfer, &mut crate::World),
        sim_world: &mut crate::World,
    ) {
        cu_life::copy_from(
            &mut Complex::for_owner(owner),
            crate::ids::UnitHandle::from_u64(unit),
            crate::ids::UnitHandle::from_u64(source),
            |_, other, owners, sim_world| transfer(crate::ids::UnitHandle::opt_u64(other), owners, sim_world),
            sim_world,
        );
    }

    impl LifecycleUnit {
        pub(crate) fn invalidate(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
            if self.complex {
                cu_body::invalidate(
                    &mut Complex::for_owner(owner),
                    crate::ids::UnitHandle::from_u64(self.handle),
                    sim_world,
                )
            } else {
                eu_more::remove(&mut eu_more::Game::for_owner(owner), self.handle, false, sim_world)
            }
        }

        pub(crate) fn kill(
            self,
            owner: &dyn GameWorld,
            killed: bool,
            keep_research: bool,
            other: bool,
            sim_world: &mut crate::World,
        ) {
            if self.complex {
                cu_body::kill(
                    &mut Complex::for_owner(owner),
                    crate::ids::UnitHandle::from_u64(self.handle),
                    killed,
                    keep_research,
                    other,
                    sim_world,
                )
            } else {
                crate::units::eu_body::game::kill_in(owner, self.handle, killed, keep_research, other, sim_world)
            }
        }
    }
    pub fn sight_here_in(owner: &dyn GameWorld, unit: u64, on: bool, sim_world: &mut crate::World) {
        crate::units::sight_host::complex_sight(owner, unit, None, on, sim_world);
    }
    pub fn clear(owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) {
        cu_life::UnitReset::clear(owner, crate::ids::UnitHandle::from_u64(unit), sim_world);
    }
    pub(crate) fn is_passable_by(owner: &dyn GameWorld, unit: u64, other: u64, sim_world: &crate::World) -> bool {
        rec::with_unit_and_class_in(owner, unit, |w, u, c| unit_is_passable_by(w, u, c, other), sim_world)
            .unwrap_or(false)
    }
    pub(crate) fn is_passable_by_in(world: &crate::World, unit: u64, other: u64) -> bool {
        rec::unit_and_class_in(world, unit).is_some_and(|(unit, class)| unit_is_passable_by(world, unit, class, other))
    }
    pub fn kill_for(
        owner: &dyn GameWorld,
        unit: u64,
        killed: bool,
        keep_research: bool,
        other: bool,
        sim_world: &mut crate::World,
    ) {
        LifecycleUnit { handle: unit, complex: is_complex(owner, unit, sim_world) }.kill(
            owner,
            killed,
            keep_research,
            other,
            sim_world,
        );
    }
    pub fn load_media(owner: &dyn GameWorld, unit: u64, foundation: bool, sim_world: &mut crate::World) {
        use crate::units::upgrade_media;
        use crate::world::preload::PreloadPost;
        let source = crate::units::unit_queries::UnitQueries { unit, class: None };
        let (complex, background) = source.inspect_link_for(
            owner,
            |world, row| {
                (
                    row.is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT),
                    foundation.then(|| PreloadPost::class(world, unit, true)),
                )
            },
            sim_world,
        );
        if let Some(post) = background {
            post.post(sim_world);
        } else if !foundation {
            upgrade_media::game::unit_class_media(owner, unit, upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD, sim_world);
        }
        if complex {
            cu_misc::finish_media(
                &mut Complex::for_owner(owner),
                crate::ids::UnitHandle::from_u64(unit),
                foundation,
                sim_world,
            );
        }
    }
}
