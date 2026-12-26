//! Where a battlefield decal goes: a unit's shell holes around a point (an airplane's crash, a shot's impact) and its
//! blood stain or track under it, each a placed effect of the graphic effect or one of its linked variants, rolled by
//! its chance. The first shell hole renews a decal already on the spot unless its scatter roll moves it.
//!
//! This is simulation code (called from the physics models and the units' update, RUST_PLAN 2.1): the effects' random
//! numbers are drawn in a fixed order and count, and the f32 operations keep their order.

use crate::effects::decal::DecalKind;
use crate::effects::effect::{with_record, EffectId};
use crate::effects::reads::{EffectScope, GraphicEffectId};
use ee_data::known;
use ee_sim::ids::ClassId;

use ee_base::math::types::Ge3DPoint;
use ee_base::math::um::{um_arctan2, um_cos};

use crate::effects::state::{EffectRandom, EffectRecord, EffectState};

/// What the placement reads from a graphic effect: its chance to be made at all, the chance and the width of a step
/// aside, how many decals an impact leaves and how far they spread, and its linked effects.
#[derive(Clone, Copy, Debug)]
pub struct DecalEffect {
    pub chance: f32,
    pub scatter_chance: f32,
    pub scatter_width: f32,
    pub spread: f32,
    pub count: i32,
    pub linked: [Option<GraphicEffectId>; 3],
}

/// The game's effects as the placement asks them.
pub struct DecalSpots<'a> {
    pub(super) token: EffectScope<'a>,
}

/// The placement's questions (the tests' log).
///
pub trait DecalHost {
    fn rng(&self) -> &EffectRandom;
    fn effect(&mut self, effect: Option<GraphicEffectId>) -> DecalEffect;
    /// the manager's list (newest first): the effect after `effect` (none: the head), none past the last
    fn next(&mut self, effect: Option<EffectId>, sim_world: &ee_sim::World) -> Option<EffectId>;
    /// whether the effect's record passes `test`
    fn matches(&mut self, effect: EffectId, test: &dyn Fn(&EffectRecord) -> bool) -> bool;
    /// the decal's age back to 0
    fn renew(&mut self, effect: EffectId);
    fn height(&mut self, point: &Ge3DPoint, sim_world: &ee_sim::World) -> f32;
    fn place(&mut self, effect: Option<GraphicEffectId>, point: &Ge3DPoint, sim_world: &mut ee_sim::World);
}

impl DecalHost for &DecalSpots<'_> {
    fn rng(&self) -> &EffectRandom {
        &self.token.session.effect_random
    }
    fn effect(&mut self, effect: Option<GraphicEffectId>) -> DecalEffect {
        let ge = self.token.graphic(effect);
        let f = ge.fields();
        DecalEffect {
            chance: f.param2,
            scatter_chance: f.param3,
            scatter_width: f.param4,
            spread: f.param5,
            count: f.int_param2,
            linked: [ge.linked(0), ge.linked(1), ge.linked(2)],
        }
    }
    fn next(&mut self, effect: Option<EffectId>, sim_world: &ee_sim::World) -> Option<EffectId> {
        crate::effects::effect::current_next(self.token, effect, sim_world)
    }
    fn matches(&mut self, effect: EffectId, test: &dyn Fn(&EffectRecord) -> bool) -> bool {
        with_record(self.token.effects().at(effect), |r| test(r)).unwrap_or(false)
    }
    fn renew(&mut self, effect: EffectId) {
        with_record(self.token.effects().at(effect), |r| {
            if let EffectState::Decal(decal) = &mut r.own {
                decal.age = 0.0;
            }
        });
    }
    fn height(&mut self, point: &Ge3DPoint, sim_world: &ee_sim::World) -> f32 {
        crate::effects::reads::terrain(sim_world).mesh_z(point.x, point.y)
    }
    fn place(&mut self, effect: Option<GraphicEffectId>, point: &Ge3DPoint, sim_world: &mut ee_sim::World) {
        let _ = crate::effects::effect::place(self.token, effect, *point, sim_world);
    }
}

/// `AmbientPickVariant`: the effect or one of its up to three linked variants, each equally likely (no
/// draw without a linked effect).
fn pick_variant<H: DecalHost>(h: &mut H, effect: GraphicEffectId) -> Option<GraphicEffectId> {
    let e = h.effect(Some(effect));
    let count = if e.linked[2].is_some() {
        4
    } else if e.linked[1].is_some() {
        3
    } else if e.linked[0].is_some() {
        2
    } else {
        return Some(effect);
    };
    match h.rng().random_long(1, count) {
        2 => e.linked[0],
        3 => e.linked[1],
        4 => e.linked[2],
        _ => Some(effect),
    }
}

/// The effect's chance; always without a draw at 1 or more.
fn roll_chance(rng: &EffectRandom, e: &DecalEffect) -> bool {
    if e.chance >= 1.0 {
        return true;
    }
    rng.random() <= e.chance
}

/// With the scatter chance the point moved within the scatter width; whether it moved.
fn scatter(rng: &EffectRandom, e: &DecalEffect, at: &mut Ge3DPoint) -> bool {
    if rng.random() >= e.scatter_chance {
        return false;
    }
    at.x += e.scatter_width * (0.5 - rng.random());
    at.y += e.scatter_width * (0.5 - rng.random());
    true
}

/// `AmbientFindNear`: the first battlefield decal (kind 0x32) of type `kind` within 0.05 of `at` in the
/// manager's list (compared in double, as the original's literals were).
fn find_near<H: DecalHost>(h: &mut H, kind: DecalKind, at: &Ge3DPoint, sim_world: &ee_sim::World) -> Option<EffectId> {
    let near = |d: &EffectRecord| {
        let EffectState::Decal(d) = &d.own else { return false };
        if d.kind != kind {
            return false;
        }
        let (x, y) = ((at.x - d.center.x) as f64, (at.y - d.center.y) as f64);
        x < 0.05 && x > -0.05 && y < 0.05 && y > -0.05
    };
    let mut effect = h.next(None, sim_world);
    while let Some(e) = effect {
        if h.matches(e, &near) {
            return effect;
        }
        effect = h.next(effect, sim_world);
    }
    None
}

/// `EEPlaceImpactDecal` after its tests (ambient effects on, the class's shell hole effect `effect`): up to
/// `count` decals around `location`, raised 0.005, each a picked variant that passed its roll (a failed roll
/// stops); the first renews a type-0 decal on the spot (its age 0) unless its scatter roll moved it, the others spread
/// over `spread` at the map's height.
pub fn impact<H: DecalHost>(h: &mut H, effect: GraphicEffectId, location: &Ge3DPoint, sim_world: &mut ee_sim::World) {
    let e = h.effect(Some(effect));
    let mut at = *location;
    at.z += 0.005;
    for i in 0..e.count {
        let variant = pick_variant(h, effect);
        let v = h.effect(variant);
        if !roll_chance(h.rng(), &v) {
            return;
        }
        if i == 0 {
            if let Some(near) = find_near(h, DecalKind::SHELL_HOLE, &at, sim_world) {
                if !scatter(h.rng(), &v, &mut at) {
                    h.renew(near);
                    continue;
                }
            }
        } else {
            at.x = (0.5 - h.rng().random()) * e.spread + location.x;
            at.y = (0.5 - h.rng().random()) * e.spread + location.y;
            at.z = h.height(&at, sim_world) + 0.005;
        }
        h.place(variant, &at, sim_world);
    }
}

/// `EEPlaceTrackDecal` after its tests (ambient effects and blood on, the class's blood stain effect
/// `effect`): a picked variant that passed its roll at `position`, moved forward along the heading (`[m00, m10]`: the
/// unit's location's first column) for a giraffe (0.4) or a horse (0.3, turned back an eighth), raised 0.005.
pub fn track<H: DecalHost>(
    h: &mut H,
    effect: GraphicEffectId,
    position: &Ge3DPoint,
    animal: TrackAnimal,
    [m00, m10]: [f32; 2],
    sim_world: &mut ee_sim::World,
) {
    let variant = pick_variant(h, effect);
    let v = h.effect(variant);
    if !roll_chance(h.rng(), &v) {
        return;
    }
    let mut at = *position;
    if animal != TrackAnimal::Other {
        // the game's lookup-table trigonometry (UMArcTan2, UMCos), never std's: std's differ by ulps
        let mut angle = um_arctan2(m10, m00);
        let mut distance = 0.4f32;
        if animal == TrackAnimal::Horse {
            distance = 0.3;
            angle -= 0.785_398_2;
        }
        at.x += um_cos(angle) * distance;
        at.y += um_cos(1.570_796_4 - angle) * distance;
    }
    at.z += 0.005;
    h.place(variant, &at, sim_world);
}

/// The animal leaving a track: the giraffe's and the horse's are placed ahead of the unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackAnimal {
    /// any other unit
    Other,
    /// `res_giraffe`
    Giraffe,
    /// `res_horse`
    Horse,
}

impl TrackAnimal {
    /// The animal of a unit type.
    pub fn of(unit_type: ClassId) -> Self {
        match unit_type {
            known::unit::RES_GIRAFFE => Self::Giraffe,
            known::unit::RES_HORSE => Self::Horse,
            _ => Self::Other,
        }
    }
}

impl DecalSpots<'_> {
    /// `impact` over a host table.
    pub fn impact(&self, effect: GraphicEffectId, location: &Ge3DPoint, sim_world: &mut ee_sim::World) {
        impact(&mut &*self, effect, location, sim_world)
    }

    /// `track` over a host table.
    pub fn track(
        &self,
        effect: GraphicEffectId,
        position: &Ge3DPoint,
        animal: TrackAnimal,
        heading: [f32; 2],
        sim_world: &mut ee_sim::World,
    ) {
        track(&mut &*self, effect, position, animal, heading, sim_world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::record::{own, own_mut};
    use ee_sim::world::graphic_effects::GraphicKind;

    struct Log {
        rng: EffectRandom,
        effects: Vec<DecalEffect>,
        decals: Vec<EffectRecord>,
        placed: Vec<(u64, Ge3DPoint)>,
    }

    fn fx(param2: f32, int_param2: i32, linked: usize) -> DecalEffect {
        let mut l = [None; 3];
        for (i, x) in l.iter_mut().enumerate().take(linked) {
            *x = Some(id(i as u64 + 2));
        }
        DecalEffect {
            chance: param2,
            scatter_chance: 0.0,
            scatter_width: 0.5,
            spread: 2.0,
            count: int_param2,
            linked: l,
        }
    }

    impl DecalHost for Log {
        fn rng(&self) -> &EffectRandom {
            &self.rng
        }
        fn effect(&mut self, effect: Option<GraphicEffectId>) -> DecalEffect {
            self.effects[usize::try_from(effect.unwrap().handle() - 1).unwrap()]
        }
        fn next(&mut self, effect: Option<EffectId>, _: &ee_sim::World) -> Option<EffectId> {
            let next = effect.map_or(0, |e| e.index() + 1);
            (next < self.decals.len()).then(|| EffectId::pack(next as u32, 0))
        }
        fn matches(&mut self, effect: EffectId, test: &dyn Fn(&EffectRecord) -> bool) -> bool {
            test(&self.decals[effect.index()])
        }
        fn renew(&mut self, effect: EffectId) {
            own_mut!(self.decals[effect.index()], Decal).age = 0.0;
        }
        fn height(&mut self, _point: &Ge3DPoint, world: &ee_sim::World) -> f32 {
            world.map().map_or(7.0, |map| map.tile_by_array_index(0).unwrap().height())
        }
        fn place(&mut self, effect: Option<GraphicEffectId>, point: &Ge3DPoint, _sim_world: &mut ee_sim::World) {
            self.placed.push((effect.unwrap().handle(), *point));
        }
    }

    /// a graphic effect's handle: its 1-based index
    fn id(n: u64) -> GraphicEffectId {
        GraphicEffectId::from_handle(n).expect("a 1-based index")
    }

    fn log(effects: Vec<DecalEffect>) -> Log {
        Log { rng: EffectRandom::default(), effects, decals: Vec::new(), placed: Vec::new() }
    }

    #[test]
    fn spread_uses_the_map_of_each_issuing_world() {
        let mut host = log(vec![fx(1.0, 2, 0)]);
        let mut worlds = [ee_sim::World::new(), ee_sim::World::new()];
        for (world, height) in worlds.iter_mut().zip([2.0, 9.0]) {
            let mut map = Box::new(ee_sim::world::Map::new(1.0));
            map.reserve_tiles(1);
            map.take_next_tile(height).unwrap();
            world.install_map(map);
        }
        for index in [0, 1, 0] {
            impact(&mut host, id(1), &Ge3DPoint::default(), &mut worlds[index]);
            assert_eq!(host.placed.last().unwrap().1.z, [2.005, 9.005][index]);
        }
    }

    #[test]
    fn sure_holes_spread_round_the_first() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = log(vec![fx(1.0, 3, 0)]);
        impact(&mut h, id(1), &Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 }, sim_world);
        assert_eq!(h.placed.len(), 3);
        assert_eq!(h.placed[0], (1, Ge3DPoint { x: 10.0, y: 20.0, z: 1.005 }));
        assert!(h.placed[1..]
            .iter()
            .all(|(_, p)| (p.x - 10.0).abs() <= 1.0 && (p.y - 20.0).abs() <= 1.0 && p.z == 7.005));
    }

    #[test]
    fn scatter_and_spread_consume_only_the_placing_sessions_stream() {
        let sim_world = &mut ee_sim::World::new();
        let mut effect = fx(1.0, 2, 0);
        effect.scatter_chance = 1.0;
        let mut h = log(vec![effect]);
        let other = log(vec![effect]);
        let mut check = ee_base::random::URandom::new(1);
        h.decals.push(EffectRecord::new(GraphicKind::DECAL));
        impact(&mut h, id(1), &Ge3DPoint::default(), sim_world);
        // The first placement skips both the variant and chance draws.
        // Its nearby decal triggers one scatter roll and two offsets.
        check.generate();
        let scattered = Ge3DPoint {
            x: effect.scatter_width * (0.5 - check.generate()),
            y: effect.scatter_width * (0.5 - check.generate()),
            z: 0.005,
        };
        let spread = Ge3DPoint {
            x: (0.5 - check.generate()) * effect.spread,
            y: (0.5 - check.generate()) * effect.spread,
            z: 7.005,
        };
        assert_eq!(h.placed, [(1, scattered), (1, spread)]);
        assert_eq!(h.rng.random_seed(), check.seed);
        assert_eq!(other.rng.random_seed(), 1);
    }

    #[test]
    fn a_shell_hole_never_renews_a_different_decal_at_the_same_spot() {
        for kind in [DecalKind(1), DecalKind(2), DecalKind(-1)] {
            let mut world = ee_sim::World::new();
            let mut h = log(vec![fx(1.0, 1, 0)]);
            let mut decal = EffectRecord::new(GraphicKind::DECAL);
            own_mut!(decal, Decal).kind = kind;
            own_mut!(decal, Decal).age = 0.5;
            h.decals.push(decal);
            impact(&mut h, id(1), &Ge3DPoint::default(), &mut world);
            assert_eq!(h.placed.len(), 1);
            assert_eq!(own!(h.decals[0], Decal).age, 0.5);
        }
    }

    #[test]
    fn a_hole_on_a_hole_renews_it() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = log(vec![fx(1.0, 1, 0)]);
        let mut r = EffectRecord::new(GraphicKind::DECAL);
        own_mut!(r, Decal).center = Ge3DPoint { x: 10.01, y: 20.0, z: 0.0 };
        own_mut!(r, Decal).age = 0.5;
        h.decals.push(EffectRecord::new(GraphicKind::EXHAUST_TRAIL));
        h.decals.push(r);
        impact(&mut h, id(1), &Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 }, sim_world);
        assert!(h.placed.is_empty());
        assert_eq!(own!(h.decals[1], Decal).age, 0.0);
    }

    #[test]
    fn a_failed_roll_places_nothing_and_variants_are_picked() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = log(vec![fx(-1.0, 2, 0)]);
        impact(&mut h, id(1), &Ge3DPoint::default(), sim_world);
        track(&mut h, id(1), &Ge3DPoint::default(), TrackAnimal::Other, [1.0, 0.0], sim_world);
        assert!(h.placed.is_empty());
        let mut h = log(vec![fx(1.0, 1, 3), fx(1.0, 1, 0), fx(1.0, 1, 0), fx(1.0, 1, 0)]);
        for _ in 0..40 {
            track(&mut h, id(1), &Ge3DPoint::default(), TrackAnimal::Giraffe, [1.0, 0.0], sim_world);
        }
        let mut seen: Vec<_> = h.placed.iter().map(|(e, _)| *e).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen, [1, 2, 3, 4]);
        assert!(h.placed.iter().all(|(_, p)| (p.x - 0.4).abs() < 1e-6 && p.y.abs() < 1e-6 && p.z == 0.005));
    }
}
