//! Sight transitions for complex units, using the shared tile and player visibility rules.

#![cfg(not(test))]

use crate::app::sight_capture::Sight;
use crate::ids::PlayerHandle;
use crate::units::sight::{sight, BuildingSight, EeUnitsSightUnit, Footprint, Recipients, SightHost};
use crate::units::tile_sight_host as ts;
use crate::world::game_hooks::GameWorld;
use crate::world::view::PlayerView;
use ts::OwnedGame;

pub(crate) struct PreparedSight {
    source: EeUnitsSightUnit,
    publication: crate::world::view::WorldPublication,
}

impl PreparedSight {
    pub(super) fn read(world: &crate::World, u: u64) -> Self {
        let view = crate::world::UnitView::from_world_handle(world, u).expect("ee_units::sight: a unit");
        Self::from_view(world, view)
    }

    pub(crate) fn complex(world: &crate::World, unit: u64, at: Option<(u32, u32)>) -> Option<(Self, [u32; 2])> {
        let view = crate::world::UnitView::from_world_handle(world, unit)?;
        let fields = view.rts_fields();
        if fields.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
            return None;
        }
        let (x, y) = at.unwrap_or((fields.mTileX as u32, fields.mTileY as u32));
        Some((Self::from_view(world, view), [x, y]))
    }

    fn from_view(world: &crate::World, view: crate::world::UnitView<'_>) -> Self {
        let class = view.class_in(world).expect("ee_units::sight: the unit's class");
        let stats: f32 = view.stats().map_or(0.0, |s| s.upgrade().fields.mLineOfSight);
        let player = view.player_in(world).and_then(|p| PlayerView::from_world_handle(world, p.handle()));
        let hit_points: i32 = view.hit_points() as i32;
        let wonder_bonus: i32 = class.unit_class().fields.mWonderBonus;
        let publication = crate::world::view::WorldPublication::for_player(player);
        let footprint_visible = if hit_points > 0 && view.is_built() {
            false
        } else {
            let current = publication.view_in(world).and_then(|v| v.current_player_handle()).unwrap_or(0);
            player.is_some_and(|p| {
                p.handle() == current
                    || PlayerView::from_world_handle(world, current).is_some_and(|a| {
                        a.enemy(p.id() as usize) == 0
                            && p.enemy(a.id() as usize) == 0
                            && a.shared_los()
                            && p.shared_los()
                    })
            })
        };
        let foundation = view.rts_fields().mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT
            && view.complex_fields().mIsFoundation;
        Self {
            source: EeUnitsSightUnit {
                footprint_visible,
                foundation,
                updates_enabled: world.sight_updates_enabled,
                line_of_sight: stats + view.sight(),
                player: player.map_or(0, |p| p.handle()),
                save_vis_map: u8::from(player.is_some_and(|p| p.save_vis_map())),
                hit_points,
                is_built: u8::from(view.is_built()),
                land_building: u8::from({
                    let cat = class.category();
                    crate::units::cls_dispatch::is_land_building(cat as usize)
                }),
                tile_size: class.tile_size() as i32,
                wonder_bonus,
                node_kind: player
                    .and_then(|p| p.tech_tree_in(world))
                    .and_then(|tree| tree.node(class.technology()))
                    .and_then(|node| node.data().map(|d| d.mKind))
                    .unwrap_or(-1),
            },
            publication,
        }
    }
    pub(crate) fn run(self, owner: &dyn GameWorld, [x, y]: [u32; 2], on: bool, sim_world: &mut crate::World) {
        let token = self.publication.read_for(owner);
        sight(self.source, &mut OwnedGame { owner, token: &token }, x, y, on, sim_world);
    }
}

struct NextSharer<'a> {
    building: &'a mut BuildingSight,
    current: u64,
}

impl super::player::PlayerQuery for NextSharer<'_> {
    type Output = Option<(u64, bool)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        use ee_data::world_constants::EEWorldConstant;
        let source = PlayerView::from_world_handle(world, player);
        self.building.advance(
            self.current,
            |_, wonder| {
                let sharers = source
                    .map(|p| (0..p.sight_sharers_len()).map(|i| p.sight_sharer_handle(i)).collect())
                    .unwrap_or_default();
                let radius =
                    wonder.then(|| world.data.entry(EEWorldConstant::kWorldWonderSightRadius as u32).mFloatValue);
                (sharers, radius)
            },
            |viewer| {
                let local = if viewer == PlayerHandle::opt_u64(player) {
                    source
                } else {
                    PlayerView::from_world_handle(world, viewer)
                };
                local.is_some_and(|p| p.shared_los())
            },
        )
    }
}

impl SightHost for OwnedGame<'_> {
    fn current_player(&mut self, world: &crate::World) -> u64 {
        self.token.view_in(world).map_or(0, |w| w.current_player_handle().unwrap_or(0))
    }
    fn next_sharer(&mut self, building: &mut BuildingSight, sim_world: &crate::World) -> Option<(u64, bool)> {
        let current = self.current_player(sim_world);
        let Some(player) = building.records_for(current).filter(|&p| p != 0) else {
            return building.next_remote();
        };
        // A footprint callback may update the remaining alliances.
        use super::player::PlayerQuery;
        NextSharer { building, current }.read(sim_world, PlayerHandle::from_u64(player))
    }
    fn circle(&mut self, on: bool, x: f32, y: f32, radius: f32, player: u64, sim_world: &mut crate::World) {
        // `EEAddSightCircle` / `EERemoveSightCircle` (kSightCircleAdd, kSightCircleRemove; units round 14: Rust's
        // entry, was the C++ forwarder)
        let scope = if on { Sight::CircleAdd } else { Sight::CircleRemove };
        ts::circle(self, scope, player, [x, y, 0., 0., radius], sim_world);
    }
    fn footprint(&mut self, area: Footprint, recipients: Recipients, sim_world: &mut crate::World) {
        if self.token.header().is_some() {
            area.published(self, recipients, sim_world);
        } else {
            self.installed_footprint(area, recipients, sim_world);
        }
    }
    fn tile(&mut self, x: i32, y: i32, world: &crate::World) -> u64 {
        // `gWorld.mMap->GetTile(x, y)`
        self.token.view_in(world).map_or(0, |w| {
            w.in_arena(world).map().and_then(|m| m.tile(i64::from(x), i64::from(y))).map_or(0, |t| t.handle())
        })
    }
    fn tile_sight(&mut self, on: bool, tile: u64, player: u64, sim_world: &mut crate::World) {
        // tile's `AddSight(player)` / `RemoveSight(player)` (kSightTileAdd, kSightTileRemove)
        ts::tile(self, on, tile, player, sim_world);
    }
    fn shared_sight(&mut self, on: bool, player: u64, tile: u64, x: i32, y: i32, sim_world: &mut crate::World) {
        ts::player_change(self, player, tile, [x, y], true, on, sim_world);
    }
    fn show(&mut self, on: bool, x: i32, y: i32, sim_world: &mut crate::World) {
        self.show_scope_tile(x, y, on, sim_world);
    }
    fn wonder_sight(&mut self, on: bool, player: u64, at: [f32; 2], radius: f32, sim_world: &mut crate::World) {
        ts::sight_near_in(self.owner, player, at, radius, false, on, sim_world);
    }
    fn num_players(&mut self, world: &crate::World) -> u32 {
        self.token.view_in(world).map_or(0, |w| w.num_players() as u32)
    }
    fn player_at(&mut self, i: u32, world: &crate::World) -> u64 {
        self.token.view_in(world).map_or(0, |w| w.player_handle(i as usize).unwrap_or(0))
    }
}

use super::cu_world::{SightChange, SightPlan};

enum SightDelivery {
    Circle { player: u64, path: [f32; 5], publication: crate::world::view::WorldPublication },
    Tiles { prepared: PreparedSight, point: [u32; 2], on: bool, remove: Option<(u32, u32)> },
}

impl SightChange {
    pub(super) fn run(self, owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) {
        use super::player::PlayerQuery;
        let source = super::unit_queries::UnitQueries { unit, class: None };
        let change = source.inspect_target_for(
            owner,
            |target| {
                let world = target.world;
                match self.plan(world, crate::ids::UnitHandle::from_u64(unit))? {
                    SightPlan::Circle { player, path } => Some(SightDelivery::Circle {
                        player: PlayerHandle::opt_u64(player),
                        path,
                        publication: ts::SightPublication.read(world, player),
                    }),
                    SightPlan::Footprint { at, on, remove } => {
                        let (prepared, point) = PreparedSight::complex(world, unit, at)?;
                        Some(SightDelivery::Tiles { prepared, point, on, remove })
                    }
                }
            },
            sim_world,
        );
        match change {
            Some(SightDelivery::Circle { player, path, publication }) => {
                let token = publication.read_for(owner);
                ts::circle(&mut OwnedGame { owner, token: &token }, Sight::CircleMove, player, path, sim_world);
            }
            Some(SightDelivery::Tiles { prepared, point, on, remove }) => {
                prepared.run(owner, point, on, sim_world);
                if let Some(old) = remove {
                    complex_sight(owner, unit, Some(old), false, sim_world);
                }
            }
            None => {}
        }
    }
}

pub(super) fn complex_sight(
    owner: &dyn GameWorld,
    unit: u64,
    at: Option<(u32, u32)>,
    on: bool,
    sim_world: &mut crate::World,
) {
    SightChange::Toggle { at, on }.run(owner, unit, sim_world);
}
