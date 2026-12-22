use crate::combat::walks::EeCombatHandle;

/// The walk and its trace use the same immutable unit list.
pub trait Pursuit {
    fn links(&mut self, unit: EeCombatHandle, sim_world: &crate::World) -> [EeCombatHandle; 2];
    fn head(&mut self, unit: EeCombatHandle) -> bool;
    fn pursuing_tile(&mut self, unit: EeCombatHandle) -> Option<(i32, i32)>;
    fn distance(&mut self, unit: EeCombatHandle, distance: i32, sim_world: &crate::World);
}

/// `EEGetPursuerOf`: the nearest unit (by the squared tile distance to its nearest footprint tile of the unit, the
/// first of equals) whose goal attacks or gathers from the unit, along the unit list both ways (one step each way a
/// turn). `distance` gets each pursuer and its distance.
pub fn pursuer_of<H: Pursuit>(
    unit: EeCombatHandle,
    x: i32,
    y: i32,
    host: &mut H,
    sim_world: &crate::World,
) -> EeCombatHandle {
    let mut best: i32 = -1;
    let mut result: EeCombatHandle = 0;
    let [mut forward, mut backward] = host.links(unit, sim_world);
    let mut forward_done = forward == 0 || host.head(forward);
    let mut backward_done = backward == 0;
    let mut visit = |host: &mut H, other: EeCombatHandle| {
        if let Some((tile_x, tile_y)) = host.pursuing_tile(other) {
            let (dy, dx) = (y.wrapping_sub(tile_y), x.wrapping_sub(tile_x));
            let distance = dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx));
            host.distance(other, distance, sim_world);
            if best == -1 || distance < best {
                result = other;
                best = distance;
            }
        }
    };
    while !forward_done || !backward_done {
        if !forward_done {
            visit(host, forward);
            forward = host.links(forward, sim_world)[0];
            forward_done = forward == 0 || host.head(forward);
        }
        if backward_done {
            continue;
        }
        visit(host, backward);
        backward = host.links(backward, sim_world)[1];
        backward_done = backward == 0;
    }
    result
}
