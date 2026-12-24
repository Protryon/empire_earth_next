//! The calamity casts (TEST ONLY). "<seq> cast <form> <enum> <offset>": the local player casts the calamity class of
//! that EECalamityEnum (3 earthquake, 4 hurricane, 9 volcano, 24 meteor storm, ...) at the camera's focus tile moved
//! <offset> tiles east (a unit kind: at the other players' unit nearest it; a global kind: everywhere), straight into
//! the calamity manager under the world's write lock, as EE-SIM --calamities does, on a thread of its own. It prints
//! "TEST UI cast <enum> <result> at <x> <y>", then every second while a calamity of that class lives "TEST UI
//! calamity <enum> alive <ms>", and "TEST UI calamity <enum> ended" (or "... timeout" after 90 s).

use crate::gamecpp::records::{read_unit_in, visit_player_units_in, UnitKey};
use ee_sim::ids::UnitHandle;
use ee_sim::tech::calamity_class::{kind_number, target_kind, ClassKey, TargetKind};
use ee_sim::tech::calamity_record::{CastOrder, CastTarget};
use ee_sim::world::WorldView;

use super::host::{self, Call, EeFixtureOp as Op};

/// The local player's first living unit, the caster.
fn caster(_owner: &crate::sim_world::WorldCell, world: &WorldView, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    let p = world.in_arena(sim_world).current_player()?;
    let mut first = None;
    visit_player_units_in(
        &p,
        |_, u| {
            if first.is_none() && u.complex_key().is_some() && u.hit_points() > 0 {
                first = Some(u.key());
            }
        },
        sim_world,
    );
    first
}

/// The living unit nearest a tile, of the local player's (`mine`) or of the others': its id and handle.
pub(super) fn nearest(
    _owner: &crate::sim_world::WorldCell,
    world: &WorldView,
    mine: bool,
    x: i64,
    y: i64,
    sim_world: &ee_sim::World,
) -> Option<(u32, UnitHandle)> {
    let current = world.current_player_handle();
    let mut best: Option<((u32, UnitHandle), i64)> = None;
    for k in 1..world.num_players() as usize {
        let Some(p) = world.in_arena(sim_world).player(k) else { continue };
        if (Some(p.handle()) == current) != mine {
            continue;
        }
        visit_player_units_in(
            &p,
            |_, u| {
                let (ux, uy) = u.tile_xy();
                let (dx, dy) = (ux - x, uy - y);
                let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
                if u.complex_key().is_some() && u.hit_points() > 0 && best.is_none_or(|(_, b)| d < b) {
                    best = Some(((u.id(), u.key()), d));
                }
            },
            sim_world,
        );
    }
    best.map(|(unit, _)| unit)
}

pub fn run(owner: &'static crate::sim_world::WorldCell, class_enum: i64, offset: i64) {
    let mut result = "no-class";
    let (mut x, mut y) = (0i64, 0i64);
    if !host::world_ready() {
        return;
    }
    owner.command(|sim_world| {
        let scope = crate::sim_world::WorldScope::outputs(sim_world);
        let Some(world) = scope.header() else { return };
        if crate::gamecpp::persist_parts::calamity_owner(sim_world).is_none() {
            return;
        }
        for row in 0..sim_world.calamity_classes.class_count() {
            let Some(class) = sim_world.calamity_classes.class(ClassKey::Index(row)) else { continue };
            if i64::from(kind_number(class.kind)) != class_enum {
                continue;
            }
            let Some(caster) =
                caster(owner, &world.of(sim_world), sim_world).filter(|_| world.of(sim_world).map_handle().is_some())
            else {
                result = "no-caster";
                break;
            };
            let camera = Call::new(Op::Camera).run(owner, sim_world);
            x = camera.f(0) as i32 as i64 + offset;
            y = camera.f(1) as i32 as i64;
            let player = world.of(sim_world).in_arena(sim_world).current_player().map_or(0, |p| p.id());
            let destination = match class.kind.map(target_kind) {
                Some(TargetKind::Unit) => {
                    nearest(owner, &world.of(sim_world), false, x, y, sim_world).map(|(id, _)| CastTarget::Unit(id))
                }
                Some(TargetKind::Location) => Some(CastTarget::Location(x as i32, y as i32)),
                _ => Some(CastTarget::Global),
            };
            let pending = destination.and_then(|target| {
                read_unit_in(
                    UnitKey::of(caster),
                    |_, unit| Some(CastOrder { class: row, caster: unit.rts.mUnitID, player, target }),
                    sim_world,
                )
            });
            let cast = pending.is_some_and(|cast| {
                let admission = {
                    let w = &mut *sim_world;
                    cast.issue(w)
                };
                admission.finish(owner, sim_world)
            });
            result = if cast { "cast" } else { "refused" };
            break;
        }
    });
    host::stderr(&format!("TEST UI cast {class_enum} {result} at {x} {y}\n"));
    if result != "cast" {
        return;
    }
    for _ in 0..90 {
        host::sleep_ms(1000);
        let alive = host::world_ready()
            .then(|| {
                let _guard = crate::sim_world::WorldScope::read_guard();
                owner.inspect(std::panic::Location::caller(), |world| {
                    world.active_casts.iter().rev().find_map(|cast| {
                        let class = world.calamity_classes.class(ClassKey::Handle(cast.links.mClass))?;
                        (i64::from(kind_number(class.kind)) == class_enum).then_some(cast.fields.mTimeAlive as i32)
                    })
                })
            })
            .flatten()
            .unwrap_or(-1);
        if alive < 0 {
            host::stderr(&format!("TEST UI calamity {class_enum} ended\n"));
            return;
        }
        host::stderr(&format!("TEST UI calamity {class_enum} alive {alive}\n"));
    }
    host::stderr(&format!("TEST UI calamity {class_enum} timeout\n"));
}
