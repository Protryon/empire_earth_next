//! Sight transitions for complex units, using the shared tile and player visibility rules.

#![cfg(not(test))]

use crate::app::sight_capture::Sight;
use crate::units::sight::{sight, EeUnitsSightUnit, SightHost};
use crate::units::tile_sight_host as ts;
use crate::world::game_hooks::GameWorld;
use crate::world::view::PlayerView;
use ts::OwnedGame;

fn unit_sight(world: &crate::World, u: u64) -> EeUnitsSightUnit {
    let view = crate::world::UnitView::from_world_handle(world, u).expect("ee_units::sight: a unit");
    let class = view.class_in(world).expect("ee_units::sight: the unit's class");
    let stats: f32 = view.stats().map_or(0.0, |s| s.upgrade().fields.mLineOfSight);
    let player = view.player_in(world).and_then(|p| PlayerView::from_world_handle(world, p.handle()));
    let hit_points: i32 = view.hit_points() as i32;
    let wonder_bonus: i32 = class.unit_class().fields.mWonderBonus;
    EeUnitsSightUnit {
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
    }
}
impl SightHost for OwnedGame<'_> {
    fn updates_enabled(&mut self) -> bool {
        crate::units::uu_cases::sight_updates_enabled_in(self.owner)
    }
    fn is_foundation(&mut self, u: u64) -> bool {
        crate::units::rec::with_unit_in(self.owner, u, |u| {
            u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation
        })
        .unwrap_or(false)
    }
    fn center_offset(&mut self, u: u64, x: f32, y: f32) -> (f32, f32) {
        crate::units::cu_more::add_center_offset(&mut crate::units::cu_body::game::Game::for_owner(self.owner), u, x, y)
    }
    fn current_player(&mut self) -> u64 {
        self.token.view().map_or(0, |w| w.current_player().map_or(0, |p| p.handle()))
    }
    fn shared_los(&mut self, player: u64) -> bool {
        self.owner.inspect(|world| PlayerView::from_world_handle(world, player).is_some_and(|p| p.shared_los()))
    }
    fn allied(&mut self, a: u64, b: u64) -> bool {
        a == b
            || self.owner.inspect(|world| {
                let Some(pa) = PlayerView::from_world_handle(world, a) else { return false };
                let Some(pb) = PlayerView::from_world_handle(world, b) else { return false };
                pa.enemy(pb.id() as usize) == 0 && pb.enemy(pa.id() as usize) == 0
            })
    }
    fn sharers(&mut self, player: u64) -> Vec<u64> {
        self.owner.inspect(|world| {
            PlayerView::from_world_handle(world, player)
                .map(|p| (0..p.sight_sharers_len()).map(|i| p.sight_sharer_handle(i)).collect())
                .unwrap_or_default()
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
    fn wonder_sight(&mut self, on: bool, player: u64, x: f32, y: f32) {
        use ee_data::world_constants::EEWorldConstant;
        let radius =
            self.owner.inspect(|world| world.data.entry(EEWorldConstant::kWorldWonderSightRadius as u32).mFloatValue);
        ts::sight_near_in(self.owner, player, [x, y], radius, false, on);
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
    let Some((source, (x, y))) = owner.inspect(|w| {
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
        Some((unit_sight(w, unit), point))
    }) else {
        return;
    };
    ts::with_player_in(owner, source.player, |game| sight(source, game, unit, x, y, on));
}
