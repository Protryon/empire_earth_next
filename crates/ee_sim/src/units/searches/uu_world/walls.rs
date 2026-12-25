//! A wall in the world, and the crew that builds it.

use super::*;

// ---- the walls ----

/// Retain the note through all callbacks, but resolve membership again
/// after each assigned target. A callback can replace the next builder.
pub struct WallCrew {
    pub(in crate::units) group: GroupId,
    pub(in crate::units) count: i32,
    pub(in crate::units) note: super::super::uu_note::OpenNote,
}

impl WallCrew {
    fn select_builder(
        &self,
        reader: &mut dyn WorldSearch,
        index: i32,
        piece: Option<UnitHandle>,
        restart: &mut BTreeMap<u32, Option<UnitHandle>>,
        _sim_world: &crate::World,
    ) -> Option<UnitHandle> {
        let unit = reader.group_unit(self.group, index);
        if reader.goal(unit).is_some_and(|kind| kind != Some(EEUnitGoalKind::kGoalBuildRepair)) {
            restart.insert(reader.id(unit), unit);
        }
        reader.record_assignment(unit, piece);
        unit
    }
}

/// `EEBuildWall` (0x23e630): the wall pieces handed out to the group's builders: spread evenly first (the first
/// builder at the first piece, the last at the last), then every builder steps along (the first forward, the last
/// back, the others alternately further each way) until each piece has one; the builders that had another goal
/// start over (by unit id). An empty group or wall does nothing (the C++ loops forever or reads past the list).
/// Use the builder count sampled with the piece IDs for capture. Membership itself stays live.
pub fn build_wall<H: UuWorld + ?Sized>(
    h: &mut H,
    group: GroupId,
    pieces: &[Option<UnitHandle>],
    sim_world: &mut crate::World,
) {
    let n = pieces.len() as i32;
    let mut restart = BTreeMap::new();
    let (crew, mut first) = h.read_search(
        |reader| {
            let crew = reader.wall_crew(group, pieces);
            let first =
                (crew.count > 0 && n > 0).then(|| crew.select_builder(reader, 0, pieces[0], &mut restart, sim_world));
            (crew, first)
        },
        sim_world,
    );
    let units = crew.count;
    if units <= 0 || n == 0 {
        drop(crew.note.resume(sim_world));
        return;
    }
    let spacing = if units > 1 { ceil((n - 2) as f32 / (units - 1) as f32) } else { 0 };
    let mut counts = vec![0i32; n as usize];
    let mut targets = vec![0i32; units as usize];
    let mut steps = vec![0i32; units as usize];
    let mut assign = |h: &mut H, i: i32, piece: i32, targets: &mut [i32], steps: &mut [i32], counts: &mut [i32]| {
        // a target off the list (only an impossible spread) wraps instead of reading past it
        let piece = piece.rem_euclid(n);
        targets[i as usize] = piece;
        let target = pieces[piece as usize];
        let u = first.take().unwrap_or_else(|| {
            h.read_search(|reader| crew.select_builder(reader, i, target, &mut restart, sim_world), sim_world)
        });
        h.add_build_target(u, target, sim_world);
        steps[i as usize] += 1;
        counts[piece as usize] += 1;
    };
    let mut next = 0;
    for i in 0..units {
        let piece = if i == 0 {
            0
        } else if i == units - 1 {
            n - 1
        } else {
            next += spacing;
            if next >= n {
                next = 0;
            }
            next
        };
        assign(h, i, piece, &mut targets, &mut steps, &mut counts);
    }
    while counts.contains(&0) {
        for j in 0..units {
            let old = targets[j as usize];
            let step = steps[j as usize];
            let mut new = if j == 0 {
                old + 1
            } else if j == units - 1 {
                old - 1
            } else if step % 2 == 0 {
                old + step
            } else {
                old - step
            };
            if new < 0 {
                new += n;
            }
            if new >= n {
                new -= n;
            }
            assign(h, j, new, &mut targets, &mut steps, &mut counts);
        }
    }
    for (_, u) in restart {
        h.restart_idle(u, sim_world);
    }
    drop(crew.note.resume(sim_world));
}

/// `EEShapeWall` (0x24e647): the piece's frame set and facing for its corner (`EEOrientWallPiece`).
pub fn shape_wall<H: UnitEdits + ?Sized>(
    h: &mut H,
    complex: Option<UnitHandle>,
    corner: i32,
    mut m: GeTransformation,
    sim_world: &mut crate::World,
) -> [[f32; 4]; 4] {
    let piece = wall_piece(corner);
    if piece.turns != 0 {
        m.set_orientation(RotationOrder::Ypr, piece.yaw, 0.0, 0.0);
    }
    h.set_animation(complex, piece.frame_set, sim_world);
    h.set_transformation(complex, &m, sim_world)
}

pub(in crate::units) struct WallClass {
    pub(super) handle: Option<UnitClassHandle>,
    pub(super) unit_type: ClassId,
    pub(super) capture: crate::units::uu_line::CombatCapture,
}

impl WallClass {
    pub(in crate::units) fn read(
        reader: &mut dyn crate::units::uu::PlacementReader,
        handle: Option<UnitClassHandle>,
    ) -> Self {
        let unit_type = UuClassView(reader.class_record_for(handle).fields, handle).unit_type();
        Self { handle, unit_type, capture: reader.capture() }
    }

    pub(in crate::units) fn record_type(&self) -> i64 {
        if self.handle.is_none() {
            -2
        } else {
            self.unit_type.raw().into()
        }
    }
}

/// `EEPlanWall` (0x23ebb2) extends the initial line to nearby walls, then
/// places affordable pieces and reshapes existing ones. Keep the original
/// line and corners but recheck the live world after every placement or
/// animation. Junctions are determined only after all pieces are in place.
pub(in crate::units) struct WallPlan {
    pub(super) class: Option<UnitClassHandle>,
    pub(super) unit_type: ClassId,
    pub(super) player: Option<PlayerHandle>,
    pub(super) map: Option<MapHandle>,
    pub(super) tiles: std::vec::IntoIter<Tile>,
    corners: std::vec::IntoIter<i32>,
    existing: std::collections::VecDeque<UnitHandle>,
    pub(super) placed: Vec<Tile>,
    reshaped: Option<UnitHandle>,
    pub(super) foundation: bool,
    approved: Option<bool>,
}

pub(in crate::units) enum WallAction {
    CheckCost(Option<UnitClassHandle>),
    Place(Tile, i32),
    Shape(Option<UnitHandle>, i32, GeTransformation),
    Junction(Option<UnitHandle>),
}

impl WallPlan {
    pub(in crate::units) fn new(
        h: &mut impl UuHost,
        start: [f32; 2],
        end: [f32; 2],
        wall: WallClass,
        player: Option<PlayerHandle>,
        foundation: bool,
        sim_world: &crate::World,
    ) -> Self {
        let WallClass { handle: class, unit_type, capture } = wall;
        let line = wall_line(h, &capture, start.map(trunc_long), end.map(trunc_long));
        let mut tiles = Vec::new();
        extend_wall_line(h, &line, player, unit_type, &mut tiles, sim_world);
        let (map, corners) = h.read_placement(
            |reader| {
                let map = reader.map_handle();
                (map, wall_pieces_in(reader, map, &tiles))
            },
            sim_world,
        );
        Self {
            class,
            unit_type,
            player,
            map,
            tiles: tiles.into_iter(),
            corners: corners.into_iter(),
            existing: Default::default(),
            placed: Vec::new(),
            reshaped: None,
            foundation,
            approved: None,
        }
    }

    pub(in crate::units) fn priced(&mut self, approved: bool) {
        self.approved = Some(approved);
    }

    pub(in crate::units) fn next(
        &mut self,
        reader: &mut impl WorldSearch,
        skip_player_checks: bool,
    ) -> Option<WallAction> {
        if let Some(complex) = self.reshaped.take() {
            if reader.record(Some(complex)).animation() != 0xb {
                self.existing.push_back(complex);
            }
        }
        while !self.tiles.as_slice().is_empty() {
            let allowed = if self.foundation {
                let Some(result) = self.approved.take() else { return Some(WallAction::CheckCost(self.class)) };
                result
            } else {
                true
            };
            let at = self.tiles.next()?;
            let corner = self.corners.next().expect("one corner per wall tile");
            if allowed {
                let site = PlacementSite::read(reader, self.unit_type, at);
                let rules = crate::units::uu_place::PlacementRules {
                    player: self.player,
                    skip_player_checks,
                    ..Default::default()
                };
                if check_site(reader, site, rules).allowed() {
                    self.placed.push(at);
                    return Some(WallAction::Place(at, corner));
                }
            }
            if reader.tile_handle(self.map, at).is_none() {
                continue;
            }
            let piece = tile_unit_of_type_in(reader, at, self.unit_type, Some(self.player));
            if piece.is_none() {
                continue;
            }
            let p = reader.record(piece);
            let complex = p.0.complex;
            if complex.is_none() {
                continue;
            }
            let pc = p.class();
            if p.hit_points() > 0
                && p.0.player == self.player
                && pc.is_wall()
                && pc.category() != EEUnitCategory::kUnitCategoryGate
            {
                self.reshaped = complex;
            }
            return Some(WallAction::Shape(complex, corner, reader.transform(complex)));
        }
        while let Some(unit) = self.existing.pop_front() {
            if wall_junction(reader, Some(unit), &self.placed, self.player, self.map) {
                return Some(WallAction::Junction(Some(unit)));
            }
        }
        None
    }

    pub(in crate::units) fn apply(
        &self,
        h: &mut impl UuWorld,
        action: WallAction,
        placement: &mut WallPlacement<'_>,
        out: &mut Vec<Option<UnitHandle>>,
        sim_world: &mut crate::World,
    ) {
        match action {
            WallAction::Place([x, y], corner) => {
                out.push(h.make_wall_piece(self.class, self.player, x, y, corner, placement, sim_world));
            }
            WallAction::Shape(complex, corner, transform) => {
                shape_wall(h, complex, corner, transform, sim_world);
            }
            WallAction::Junction(unit) => install_junction(h, unit, sim_world),
            WallAction::CheckCost(_) => unreachable!("cost checks run in the player edit"),
        }
    }
}

// ---- the scenario editor's placement ----

/// `EEEditorCanPlace` (0x24f4f2): whether the scenario editor (free camera) may place a unit of the type at the tile:
/// into the player's transport under the mouse; else on a terrain the class allows, flat unless it builds on
/// elevation, without a blocking unit, and (a one-tile path point or complex unit) apart from the units around
/// (`editor_spacing_clear`); a land building or the type 0x167 anywhere on the map; never next to the map's edge.
pub(in crate::units) fn editor_can_place<R: WorldSearch>(
    reader: &mut R,
    player: Option<PlayerHandle>,
    at: [f32; 3],
    site: PlacementSite,
    sim_world: &crate::World,
) -> bool {
    let PlacementSite { position: [x, y], unit_type, class: c, map, tile } = site;
    if unit_type != known::unit::X_CAMERA_OBJECT {
        let Some(tile) = tile else { return false };
        if !reader.editor_transport_takes(player, unit_type) {
            let class = UuClassView(c.fields, c.obj);
            if !class.terrain(reader.surface(tile)) || (!class.builds_on_elevation() && !reader.flat_site([x, y])) {
                return false;
            }
            let occupants = reader.tile_occupants(tile);
            let check = super::super::uu::StandingCheck { player, unit_type, ignore_owner: false };
            if super::super::uu::collect_standing(reader, &check, &occupants, 2, &mut Vec::new()) {
                return false;
            }
            if class.tile_size() <= 1
                && c.land_building == 0
                && (class.unit_type() == known::unit::PATHPOINT || class.is_complex() == 1)
                && !editor_spacing_clear(reader, class, at, x, y, sim_world)
            {
                return false;
            }
        }
    }
    reader.tile_handle(map, [x + 1, y]).is_some()
        && reader.tile_handle(map, [x - 1, y]).is_some()
        && reader.tile_handle(map, [x, y + 1]).is_some()
        && reader.tile_handle(map, [x, y - 1]).is_some()
}
