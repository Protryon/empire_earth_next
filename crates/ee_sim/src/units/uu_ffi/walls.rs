//! Walls in the world.

use super::*;

/// `EEBuildWall` (73).
pub fn build_wall(
    owner: &dyn GameWorld,
    group: crate::ids::GroupId,
    pieces: &[Option<UnitHandle>],
    sim_world: &mut crate::World,
) {
    uu_world::build_wall(&mut Scoped(owner), group, pieces, sim_world);
}

pub enum WallSource {
    Class { class: Option<UnitClassHandle>, player: crate::ids::PlayerHandle },
    Technology { technology: TechnologyId, player: crate::ids::PlayerHandle },
}

impl From<(Option<UnitClassHandle>, crate::ids::PlayerHandle)> for WallSource {
    fn from((class, player): (Option<UnitClassHandle>, crate::ids::PlayerHandle)) -> Self {
        Self::Class { class, player }
    }
}

/// `EEPlanWall` (74) appends new pieces to the supplied plan (`None` for one that could not be made).
pub fn plan_wall_in(
    owner: &dyn GameWorld,
    ([start_x, start_y], [end_x, end_y]): ([f32; 2], [f32; 2]),
    source: impl Into<WallSource>,
    mut placement: uu_world::WallPlacement<'_>,
    skip_player_checks: bool,
    pieces: &mut Vec<Option<UnitHandle>>,
    sim_world: &mut crate::World,
) {
    use super::super::uu_world::{WallAction, WallPlan};
    enum Progress {
        Deliver,
        Apply(WallAction),
        Done,
    }
    let foundation = matches!(placement, uu_world::WallPlacement::Foundation);
    let source = source.into();
    let player = match source {
        WallSource::Class { player, .. } | WallSource::Technology { player, .. } => player,
    };
    let mut active = None;
    loop {
        let action = super::super::player::PlayerEdit::run(
            owner,
            player,
            |edit| {
                let world = &mut *edit.world;
                let (plan, _) = active.get_or_insert_with(|| {
                    let class = match source {
                        WallSource::Class { class, .. } => class,
                        WallSource::Technology { technology, .. } => {
                            super::super::tech_cases::wall_class_in(world, Some(player), technology)
                        }
                    };
                    let wall = uu_world::WallClass::read(&mut super::super::uu_cases::View(world), class);
                    let player_id = noted_player(world, Some(player));
                    let prefix = noted_pieces(world, pieces);
                    let note = Note::begin(world, 74);
                    note.f(start_x)
                        .f(start_y)
                        .f(end_x)
                        .f(end_y)
                        .i(wall.record_type())
                        .i(player_id)
                        .i(i64::from(foundation));
                    note.i(i64::from(skip_player_checks)).ids(prefix.into_iter());
                    let plan = WallPlan::new(
                        &mut &*world,
                        [start_x, start_y],
                        [end_x, end_y],
                        wall,
                        Some(player),
                        foundation,
                        world,
                    );
                    (plan, note.pause())
                });
                loop {
                    match plan.next(&mut super::super::uu_cases::View(world), skip_player_checks, world) {
                        Some(WallAction::CheckCost(class)) => {
                            let class = super::super::rec::ClassRef::from(class).resolve(world);
                            let owner = world.player_by_handle(player);
                            let tech = class
                                .map_or(Some(TechnologyId::of_epoch(0)), |class| world.technology_of(owner, class));
                            let allowed = super::super::player_kind::can_produce_in(
                                world,
                                player,
                                (tech, Some(known::unit::CITIZEN), 1),
                                true,
                                3,
                                None,
                            );
                            plan.priced(allowed);
                            // Delivery can change terrain. Keep the price decision,
                            // then examine the tile exactly once after delivery.
                            if world.has_outputs() {
                                return Progress::Deliver;
                            }
                        }
                        Some(action) => return Progress::Apply(action),
                        None => return Progress::Done,
                    }
                }
            },
            sim_world,
        );
        match action {
            Progress::Apply(action) => active.as_ref().expect("active wall").0.apply(
                &mut Scoped(owner),
                action,
                &mut placement,
                pieces,
                sim_world,
            ),
            Progress::Deliver => continue,
            Progress::Done => break,
        }
    }
    let (_, note) = active.expect("active wall");
    let note = note.resume(sim_world);
    note.ids(noted_pieces(sim_world, pieces).into_iter());
}

/// `EEShapeWall` (76) (its raised corners unused but noted).
pub fn shape_wall_in(
    owner: &dyn GameWorld,
    complex: Option<UnitHandle>,
    map: Option<crate::ids::MapHandle>,
    ([x, y], corner): (Tile, i32),
    sim_world: &mut crate::World,
) {
    super::super::uu_cases::read_records_in(
        owner,
        |reader| {
            let raised = reader.0.map_by_handle(map).map_or(0, |m| m.raised_corners(x as u32, y as u32));
            WallShape::read(reader.0, complex, raised)
        },
        sim_world,
    )
    .apply(owner, corner, sim_world);
}

/// The wall and its geometry are selected after creation, before animation
/// callbacks. The placement returns the final transform for tracing.
pub(in crate::units) struct WallShape {
    complex: Option<UnitHandle>,
    raised: i32,
    id: i64,
    transform: GeTransformation,
}

impl WallShape {
    pub(in crate::units) fn read(world: &crate::World, complex: Option<UnitHandle>, raised: i32) -> Self {
        let actor = UnitView::from_world_handle(world, complex);
        let id = actor.as_ref().map_or(-2, |u| i64::from(u.id()));
        let transform = GeTransformation { m: actor.map(|u| u.transform_in(world)).unwrap_or_default() };
        Self { complex, raised, id, transform }
    }
    pub(in crate::units) fn apply(
        self,
        owner: &dyn GameWorld,
        corner: i32,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let n = Note::begin(sim_world, 76);
        n.i(self.id).i(corner.into()).i(self.raised.into());
        let n = n.pause();
        let final_pose = uu_world::shape_wall(&mut Scoped(owner), self.complex, corner, self.transform, sim_world);
        n.resume(sim_world).m(&final_pose);
        self.complex
    }
}
