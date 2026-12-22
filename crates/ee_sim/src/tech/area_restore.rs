//! Rebuild generated fields, affecting lists, then the active list. Old
//! references remain visible until the last release callback returns.
use super::{EeAreaEffectRunning, EeAreaEffectSavedRef};
use crate::ids::{AreaEffectHandle, SavedUnitId, UnitId};
use crate::tech::area_effect::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS;
use crate::tech::area_records::AreaLinks;
use crate::world::WorldView;
use crate::World;

fn complex(world: &World, id: u32) -> Option<UnitId> {
    let player = if let Some(view) = WorldView::from_world(world) {
        let slot = (id >> 24) as usize;
        if slot >= view.num_players() as usize {
            return None;
        }
        view.player(slot)?.handle()
    } else {
        world.player(SavedUnitId::new(id).player()?)?.as_handle()
    };
    let part = crate::units::player_units::player_unit_in(world, player, id)?;
    let key = part.unit.mComplexUnit?;
    world.units().get(key).map(|_| key)
}

fn generated(world: &World, id: u32) -> Option<&[AreaEffectHandle]> {
    let unit = world.units().get(complex(world, id)?)?;
    Some(unit.complex.mAreaEffects.items())
}

fn retain_refs(world: &mut World, refs: &[EeAreaEffectSavedRef], lost: &mut u64) -> Vec<AreaEffectHandle> {
    let mut items = Vec::with_capacity(refs.len());
    for r in refs {
        let effect = usize::try_from(r.mIndex).ok().and_then(|index| generated(world, r.mOwner)?.get(index));
        if let Some(&effect) = effect {
            world.area_effects.effects.retain(effect.raw());
            items.push(effect);
        } else {
            *lost += 1;
        }
    }
    items
}

#[derive(Clone, Copy)]
enum Phase {
    Locations,
    Affecting(usize),
    Replace(usize, UnitId),
    Active,
    ReplaceActive,
}

pub(crate) struct AreaRestore {
    state: EeAreaEffectRunning,
    phase: Phase,
    pub(crate) lost: u64,
}

impl AreaRestore {
    pub(crate) fn new(state: EeAreaEffectRunning) -> Self {
        Self { state, phase: Phase::Locations, lost: 0 }
    }

    fn locations(&mut self, world: &mut World) {
        for saved in &self.state.units {
            let Some(key) = complex(world, saved.id) else {
                self.lost += 1;
                continue;
            };
            let (areas, units) = world.effects_and_units();
            let items = units.get(key).unwrap().complex.mAreaEffects.items();
            if items.len() != saved.own.len() {
                self.lost += 1;
                continue;
            };
            for (effect, own) in items.iter().zip(&saved.own) {
                areas.effects.update(effect.raw(), |record| {
                    let f = &mut record.fields;
                    f.mLocation.x = own.mX;
                    f.mLocation.y = own.mY;
                    if f.mKind == EE_AREA_EFFECT_MORALE_FROM_BUILDINGS && own.mIsMorale {
                        f.mDirty = own.mDirty;
                        f.mCount = own.mCount;
                    }
                });
            }
        }
    }

    /// A final effect release may retire its owner and unload media. Return
    /// the references in their old order and resume on the same unit generation.
    pub(crate) fn advance(&mut self, world: &mut World) -> Option<AreaLinks> {
        loop {
            match self.phase {
                Phase::Locations => {
                    self.locations(world);
                    self.phase = Phase::Affecting(0);
                }
                Phase::Affecting(index) => {
                    let Some(saved) = self.state.units.get(index) else {
                        self.phase = Phase::Active;
                        continue;
                    };
                    let Some(key) = complex(world, saved.id) else {
                        self.phase = Phase::Affecting(index + 1);
                        continue;
                    };
                    self.phase = Phase::Replace(index, key);
                    let handle = world.units().handle_of(key).expect("validated effect owner");
                    if let Some(links) =
                        AreaLinks::clear_unit(world, handle, crate::tech::area_effect::UnitEffectList::Affecting)
                    {
                        return Some(links);
                    }
                }
                Phase::Replace(index, key) => {
                    self.phase = Phase::Affecting(index + 1);
                    let Some(unit) = world.units_mut().get_mut(key) else { continue };
                    unit.complex.mAffectingAreaEffects.clear();
                    let items = retain_refs(world, &self.state.units[index].affecting, &mut self.lost);
                    world
                        .units_mut()
                        .get_mut(key)
                        .expect("validated effect owner")
                        .complex
                        .mAffectingAreaEffects
                        .items = items;
                }
                Phase::Active => {
                    self.phase = Phase::ReplaceActive;
                    if let Some(links) = AreaLinks::release_active(world) {
                        return Some(links);
                    }
                }
                Phase::ReplaceActive => {
                    world.active_area_effects.clear();
                    world.active_area_effects.items = retain_refs(world, &self.state.active, &mut self.lost);
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "area_restore_tests.rs"]
mod tests;
