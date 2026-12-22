//! Run a herd operation on an owned snapshot so nested calls can access the live herd.
#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use super::file::SaveFile;
use super::herd::{EeHerdFields, EeHerdPoint, Herd};
use super::herd_world::{Game, AREA_KIND_HERD};
use crate::astar::objects::{AreaEdit, HerdSnapshot};
use crate::ids::{HerdHandle, PlayerHandle};
use crate::units::player_save::SaveCtx;
use crate::world::game_hooks::GameWorld;

fn edit_herd_in<'a, R>(
    owner: &'a dyn GameWorld,
    edit: impl FnOnce(&crate::World) -> AreaEdit<EeHerdFields>,
    body: impl FnOnce(&mut Herd<'_, Game<'a>>, &mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> (Option<HerdHandle>, R) {
    AreaEdit::run_phase(
        owner,
        edit,
        |world, herd, _, runtime| {
            std::ops::ControlFlow::Continue((herd, runtime, crate::astar::objects::HerdInputs::read(world)))
        },
        |fields, (herd, runtime, inputs), sim_world| {
            let mut game = Game::for_herd(owner, HerdHandle::opt_u64(herd), runtime, inputs);
            (herd, body(&mut Herd::new(&mut game, fields), sim_world))
        },
        sim_world,
    )
}

fn with_herd_in<'a, R>(
    owner: &'a dyn GameWorld,
    h: u64,
    body: impl FnOnce(&mut Herd<'_, Game<'a>>, &mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> R {
    edit_herd_in(owner, |_| AreaEdit::Update(HerdHandle::from_u64(h)), body, sim_world).1
}

/// `new EEHerd()`: no units, leader, target or path request, then `Clear`. Its handle (the `EEAIArea*`).
pub fn new_default(owner: &dyn GameWorld, sim_world: &mut crate::World) -> u64 {
    let (herd, ()) = edit_herd_in(
        owner,
        |_| AreaEdit::Create(AREA_KIND_HERD),
        |h, sim_world| {
            h.reset_handles();
            h.clear(sim_world);
        },
        sim_world,
    );
    HerdHandle::opt_u64(herd)
}

/// `new EEHerd(player, animal, id)` in `owner`: its handle.
pub fn new_herd_in(
    owner: &dyn GameWorld,
    player: PlayerHandle,
    (animal, id): (i32, u16),
    sim_world: &mut crate::World,
) -> u64 {
    let (herd, _) = edit_herd_in(
        owner,
        |_| AreaEdit::Create(AREA_KIND_HERD),
        |x, sim_world| x.construct(player, animal, id, sim_world),
        sim_world,
    );
    HerdHandle::opt_u64(herd)
}

/// `delete` of a herd in `owner` (0: nothing).
pub fn delete_herd_in(owner: &dyn GameWorld, h: u64, sim_world: &mut crate::World) {
    if h == 0 {
        return;
    }
    edit_herd_in(owner, |_| AreaEdit::Delete(HerdHandle::from_u64(h)), |x, sim_world| x.clear(sim_world), sim_world);
}

/// The unit's herd's `AttackBack(unit, true)` or `HandleUnitHit(unit)` in `owner`.
pub fn unit_herd_act_in(owner: &dyn GameWorld, unit: u64, attack_back: bool, sim_world: &mut crate::World) {
    use std::ops::ControlFlow::{Break, Continue};
    AreaEdit::run_phase(
        owner,
        |world| super::herd_world::member_edit(world, unit),
        |world, herd, fields, runtime| {
            let member = super::herd_world::member_record(world, unit);
            let counter = if attack_back {
                let Some(units) = super::herd_world::counter_attack(world, &member, &fields.mLists.units) else {
                    return Break(());
                };
                Some(units)
            } else {
                None
            };
            Continue((
                Game::for_herd(
                    owner,
                    HerdHandle::opt_u64(herd),
                    runtime,
                    crate::astar::objects::HerdInputs::read(world),
                ),
                member,
                counter,
            ))
        },
        |fields, (mut game, member, counter), sim_world| {
            let mut herd = Herd::new(&mut game, fields);
            if let Some(units) = counter {
                herd.attack(member.last_attacker, &units, sim_world);
            } else {
                herd.handle_unit_hit(unit, member, sim_world);
            }
        },
        sim_world,
    );
}

/// `AddUnit` in `owner`.
pub fn add_unit_in(owner: &dyn GameWorld, herd: u64, unit: u64, sim_world: &mut crate::World) -> bool {
    use std::ops::ControlFlow::{Break, Continue};
    AreaEdit::run_phase(
        owner,
        |_| AreaEdit::TimedUpdate(HerdHandle::from_u64(herd)),
        |world, handle, fields, runtime| {
            let Some(joined) = super::herd_world::admit(world, HerdHandle::opt_u64(handle), fields, unit) else {
                return Break(false);
            };
            Continue((
                Game::for_herd(
                    owner,
                    HerdHandle::opt_u64(handle),
                    runtime,
                    crate::astar::objects::HerdInputs::read(world),
                ),
                joined,
            ))
        },
        |fields, (mut game, joined), sim_world| {
            Herd::new(&mut game, fields).join(unit, joined, sim_world);
            true
        },
        sim_world,
    )
}

/// `RemoveUnit` in `owner`.
pub fn remove_unit_in(owner: &dyn GameWorld, herd: u64, unit: u64, sim_world: &mut crate::World) -> bool {
    with_herd_in(owner, herd, |h, sim_world| h.remove_unit(unit, sim_world), sim_world)
}

/// `Update`.
pub(crate) fn update(
    owner: &dyn crate::world::game_hooks::GameWorld,
    step: crate::astar::objects::HerdSnapshot,
    time: u32,
    sim_world: &mut crate::World,
) -> Option<Box<crate::astar::objects::HerdWrite>> {
    step.tick(|herd, fields, runtime, inputs| {
        let mut game = Game::for_herd(owner, HerdHandle::opt_u64(herd), runtime, inputs);
        Herd::new(&mut game, fields).update(time, sim_world);
    })
}

/// `Create` (the area's override) over `tiles` in `owner`.
pub fn herd_create_in(owner: &dyn GameWorld, herd: u64, tiles: &[EeHerdPoint], sim_world: &mut crate::World) {
    with_herd_in(owner, herd, |h, sim_world| h.create(tiles, sim_world), sim_world)
}

pub enum HerdArchive {
    Save(Box<super::herd::SavedHerd>),
    Load(Box<HerdSnapshot>),
}

/// Release the roster borrow before touching the archive or invoking game callbacks.
pub fn transfer(
    owner: &dyn GameWorld,
    snapshot: HerdArchive,
    major: u32,
    minor: u32,
    mut stream: SaveCtx,
    sim_world: &mut crate::World,
) -> i32 {
    let mut file = SaveFile::new(&mut stream);
    match snapshot {
        HerdArchive::Save(record) => record.write(major, minor, &mut file),
        HerdArchive::Load(snapshot) => snapshot.run(
            owner,
            |herd, fields, runtime, inputs, _world| {
                let mut game = Game::for_herd(owner, HerdHandle::opt_u64(herd), runtime, inputs);
                Herd::new(&mut game, fields).load(major, minor, &mut file)
            },
            sim_world,
        ),
    }
}

/// `RepairPointers` in `owner`.
pub fn repair_pointers_in(
    owner: &dyn GameWorld,
    herd: u64,
    (major, minor): (u32, u32),
    sim_world: &mut crate::World,
) -> i32 {
    AreaEdit::<EeHerdFields>::run_phase(
        owner,
        |_| AreaEdit::Update(HerdHandle::from_u64(herd)),
        |world, handle, fields, runtime| {
            super::herd_world::restore_roster(world, HerdHandle::opt_u64(handle), fields);
            std::ops::ControlFlow::Continue((runtime, crate::astar::objects::HerdInputs::read(world)))
        },
        |fields, (runtime, inputs), sim_world| {
            let mut game = Game::for_herd(owner, herd, runtime, inputs);
            Herd::new(&mut game, fields).finish_repair(major, minor, sim_world)
        },
        sim_world,
    )
}
