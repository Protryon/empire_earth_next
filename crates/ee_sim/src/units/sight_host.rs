//! Sight transitions for complex units, using the shared tile and player visibility rules.

#![cfg(not(test))]

use crate::app::sight_capture::Sight;
use crate::units::sight::{sight, BuildingSight, EeUnitsSightUnit, SightHost};
use crate::units::tile_sight_host as ts;
use crate::world::game_hooks::GameWorld;
use crate::world::view::PlayerView;
use ts::OwnedGame;

pub(super) struct PreparedSight {
    source: EeUnitsSightUnit,
    publication: crate::world::view::WorldPublication,
}

impl PreparedSight {
    pub(super) fn read(world: &crate::World, u: u64) -> Self {
        let view = crate::world::UnitView::from_world_handle(world, u).expect("ee_units::sight: a unit");
        let class = view.class_in(world).expect("ee_units::sight: the unit's class");
        let stats: f32 = view.stats().map_or(0.0, |s| s.upgrade().fields.mLineOfSight);
        let player = view.player_in(world).and_then(|p| PlayerView::from_world_handle(world, p.handle()));
        let hit_points: i32 = view.hit_points() as i32;
        let wonder_bonus: i32 = class.unit_class().fields.mWonderBonus;
        let publication = crate::world::view::WorldPublication::for_player(player);
        let footprint_visible = if hit_points > 0 && view.is_built() {
            false
        } else {
            let current = publication.clone().read().view().and_then(|v| v.current_player()).map_or(0, |p| p.handle());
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
    pub(super) fn run(self, owner: &dyn GameWorld, [x, y]: [u32; 2], on: bool) {
        let token = self.publication.read_for(owner);
        sight(self.source, &mut OwnedGame { owner, token: &token }, x, y, on);
    }
}
impl SightHost for OwnedGame<'_> {
    fn current_player(&mut self) -> u64 {
        self.token.view().map_or(0, |w| w.current_player().map_or(0, |p| p.handle()))
    }
    fn next_sharer(&mut self, building: &mut BuildingSight) -> Option<(u64, bool)> {
        use ee_data::world_constants::EEWorldConstant;
        let current = self.current_player();
        if !building.needs_records(current) {
            return building.next_remote();
        }
        self.owner.inspect(|world| {
            building.advance(
                current,
                |player, wonder| {
                    let sharers = PlayerView::from_world_handle(world, player)
                        .map(|p| (0..p.sight_sharers_len()).map(|i| p.sight_sharer_handle(i)).collect())
                        .unwrap_or_default();
                    let radius =
                        wonder.then(|| world.data.entry(EEWorldConstant::kWorldWonderSightRadius as u32).mFloatValue);
                    (sharers, radius)
                },
                |player| PlayerView::from_world_handle(world, player).is_some_and(|p| p.shared_los()),
            )
        })
    }
    fn circle(&mut self, on: bool, x: f32, y: f32, radius: f32, player: u64) {
        // `EEAddSightCircle` / `EERemoveSightCircle` (kSightCircleAdd, kSightCircleRemove; units round 14: Rust's
        // entry, was the C++ forwarder)
        let scope = if on { Sight::CircleAdd } else { Sight::CircleRemove };
        ts::circle(self, scope, player, [x, y, 0., 0., radius]);
    }
    fn tile(&mut self, x: i32, y: i32) -> u64 {
        // `gWorld.mMap->GetTile(x, y)`
        self.token
            .view()
            .map_or(0, |w| w.map().and_then(|m| m.tile(i64::from(x), i64::from(y))).map_or(0, |t| t.handle()))
    }
    fn tile_sight(&mut self, on: bool, tile: u64, player: u64) {
        // tile's `AddSight(player)` / `RemoveSight(player)` (kSightTileAdd, kSightTileRemove)
        ts::tile(self, on, tile, player);
    }
    fn shared_sight(&mut self, on: bool, player: u64, tile: u64, x: i32, y: i32) {
        ts::player_change(self, player, tile, [x, y], true, on);
    }
    fn show(&mut self, on: bool, x: i32, y: i32) {
        self.show_scope_tile(x, y, on);
    }
    fn wonder_sight(&mut self, on: bool, player: u64, at: [f32; 2], radius: f32) {
        ts::sight_near_in(self.owner, player, at, radius, false, on);
    }
    fn num_players(&mut self) -> u32 {
        self.token.view().map_or(0, |w| w.num_players() as u32)
    }
    fn player_at(&mut self, i: u32) -> u64 {
        self.token.view().map_or(0, |w| w.player(i as usize).map_or(0, |p| p.handle()))
    }
}

/// `EEComplexUnit::SightOn(x, y)` (`on` 1) and `SightOff(x, y)` (0) of unit `unit`.
pub fn ee_units_sight(owner: &dyn GameWorld, unit: u64, x: u32, y: u32, on: bool) {
    sight_for(owner, unit, SightLocation::Known((x, y)), on)
}

pub(super) fn complex_sight(owner: &dyn GameWorld, unit: u64, at: Option<(u32, u32)>, on: bool) {
    sight_for(owner, unit, SightLocation::Complex(at), on)
}

enum SightLocation {
    Known((u32, u32)),
    Complex(Option<(u32, u32)>),
}

fn sight_for(owner: &dyn GameWorld, unit: u64, at: SightLocation, on: bool) {
    let Some((prepared, (x, y))) = owner.inspect(|w| {
        let point = match at {
            SightLocation::Known(point) => point,
            SightLocation::Complex(at) => {
                let u = super::rec::unit_in(w, unit)?;
                if u.rts.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
                    return None;
                }
                at.unwrap_or((u.rts.mTileX as u32, u.rts.mTileY as u32))
            }
        };
        Some((PreparedSight::read(w, unit), point))
    }) else {
        return;
    };
    prepared.run(owner, [x, y], on);
}
