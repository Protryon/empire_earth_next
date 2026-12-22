use crate::ids::UnitHandle;

/// The walk and its trace use the same immutable unit list.
pub trait Pursuit {
    fn links(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [Option<UnitHandle>; 2];
    fn head(&mut self, unit: Option<UnitHandle>) -> bool;
    fn pursuing_tile(&mut self, unit: Option<UnitHandle>) -> Option<(i32, i32)>;
    fn distance(&mut self, unit: Option<UnitHandle>, distance: i32, sim_world: &crate::World);
}

/// `EEGetPursuerOf`: the nearest unit (by the squared tile distance to its nearest footprint tile of the unit, the
/// first of equals) whose goal attacks or gathers from the unit, along the unit list both ways (one step each way a
/// turn). `distance` gets each pursuer and its distance.
pub fn pursuer_of<H: Pursuit>(
    unit: Option<UnitHandle>,
    x: i32,
    y: i32,
    host: &mut H,
    sim_world: &crate::World,
) -> Option<UnitHandle> {
    let mut best: i32 = -1;
    let mut result = None;
    let [mut forward, mut backward] = host.links(unit, sim_world);
    let mut forward_done = forward.is_none() || host.head(forward);
    let mut backward_done = backward.is_none();
    let mut visit = |host: &mut H, other: Option<UnitHandle>| {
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
            forward_done = forward.is_none() || host.head(forward);
        }
        if backward_done {
            continue;
        }
        visit(host, backward);
        backward = host.links(backward, sim_world)[1];
        backward_done = backward.is_none();
    }
    result
}
