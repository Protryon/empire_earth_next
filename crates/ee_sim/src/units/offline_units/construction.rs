//! A build order retains its site. Only workers that have actually begun
//! work contribute to that site's builder count and second-tick adjustment.
use super::UnitArchive;
use crate::ids::TechnologyId;
use crate::ids::{PlayerHandle, TechNodeId, UnitClassHandle};
use crate::{
    ids::{ClassId, SavedUnitId},
    units::{
        build::{Build, BuilderChange},
        rust_goal::{building_node_in, building_technology_in, Held},
    },
    world::unit::UnitsById,
    World,
};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Construction {
    pub target: SavedUnitId,
    location: [f32; 3],
    center: [f32; 3],
    target_type: i32,
    scale: i32,
    technology: Option<TechnologyId>,
    build_time: i32,
    first_tick_amount: i32,
    pub counted: bool,
    adjusted: bool,
    repair: bool,
}

struct Site {
    player: PlayerHandle,
    class: UnitClassHandle,
    node: TechNodeId,
    time: i32,
}

impl Construction {
    // The class comes from the site, but the technology comes from the
    // worker's player. Never persist a class address or tech arena index.
    fn site(&self, w: &World, owner: SavedUnitId, id: ClassId) -> Result<Site, &'static str> {
        let player = w.player(owner.player().ok_or("invalid builder")?).ok_or("missing builder seat")?.handle();
        let class = w.class(id).ok_or("missing building class")?;
        if self.target_type != i32::from(class.fields.unit_type.raw())
            || self.scale != class.fields.tile_size
            || self.technology != building_technology_in(w, Some(player), class)
        {
            return Err("mismatched building class");
        }
        let node = self
            .technology
            .and_then(|id| building_node_in(w, Some(player), id))
            .ok_or("missing building technology")?;
        let data = &w.tech().node_data(node).ok_or("missing building data")?.fields;
        if Some(data.id) != self.technology || w.tech().node(node).is_none_or(|n| n.is_epoch()) {
            return Err("invalid building technology");
        }
        Ok(Site { player, class: class.as_handle(), node, time: data.build_time })
    }

    pub fn capture(w: &World, ids: &UnitsById, owner: SavedUnitId, g: Build) -> Result<Self, &'static str> {
        let Held::Object(handle) = g.target else { return Err("missing building") };
        let target = ids.saved(w, handle).map_err(|_| "unresolved building")?;
        let id = w.units().get_by_handle(handle).and_then(|u| u.unit.unit_class).ok_or("classless building")?;
        let mut order = Self {
            target,
            location: g.location,
            center: g.center,
            target_type: g.target_type.raw().into(),
            scale: g.scale,
            technology: g.technology,
            build_time: 0,
            first_tick_amount: g.first_tick_amount,
            counted: g.worker_counted,
            adjusted: g.first_tick_adjusted,
            repair: g.repair,
        };
        let site = order.site(w, owner, id)?;
        if (g.player, g.class, g.node) != (Some(site.player), Some(site.class), Some(site.node)) {
            return Err("stale building links");
        }
        order.build_time = site.time;
        Ok(order)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.location.into_iter().chain(self.center).all(f32::is_finite) || self.build_time < 0 {
            return Err("invalid construction order");
        }
        Ok(())
    }

    pub fn check_content(&self, world: &World, archive: &UnitArchive, owner: SavedUnitId) -> Result<(), &'static str> {
        let target = archive.rows.get(&self.target).ok_or("missing building target")?;
        let class = target.binding.class.as_ref().ok_or("classless building")?;
        if self.site(world, owner, class.id)?.time != self.build_time {
            return Err("mismatched construction time");
        }
        Ok(())
    }

    pub fn bind(self, w: &mut World, ids: &UnitsById, owner: SavedUnitId, fresh: bool) -> Build {
        let key = ids.resolve(self.target).expect("installed building");
        let target = w.units().get(key).unwrap();
        let handle = w.units().key_of(key).unwrap();
        let site = self.site(w, owner, target.unit.unit_class.unwrap()).expect("validated building");
        if fresh {
            w.units_mut().add_holder(key).expect("retained building");
        }
        // In-place restore preserves references but rewrites the site fields.
        if self.counted {
            BuilderChange::Join.update(w, Some(handle));
        }
        Build {
            location: self.location,
            center: self.center,
            player: Some(site.player),
            target: Held::Object(handle),
            class: Some(site.class),
            node: Some(site.node),
            technology: self.technology,
            target_type: ClassId::from_record(self.target_type).unwrap_or_default(),
            scale: self.scale,
            first_tick_amount: self.first_tick_amount,
            worker_counted: self.counted,
            first_tick_adjusted: self.adjusted,
            repair: self.repair,
        }
    }

    pub fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<u8> {
        f.write_u32(self.target.raw())?;
        for n in self.location.into_iter().chain(self.center) {
            f.write_f32(n)?;
        }
        for n in [
            self.target_type,
            self.scale,
            TechnologyId::to_record(self.technology),
            self.build_time,
            self.first_tick_amount,
        ] {
            f.write_i32(n)?;
        }
        Ok(u8::from(self.counted) << 3 | u8::from(self.adjusted) << 4 | u8::from(self.repair) << 5)
    }
    pub fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<(Self, u8)> {
        let target = SavedUnitId::new(f.read_u32()?);
        let location = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
        let center = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
        let target_type = f.read_i32()?;
        let scale = f.read_i32()?;
        let technology = TechnologyId::from_record(f.read_i32()?);
        let build_time = f.read_i32()?;
        let first_tick_amount = f.read_i32()?;
        let flags = f.read_u8()?;
        Ok((
            Self {
                target,
                location,
                center,
                target_type,
                scale,
                technology,
                build_time,
                first_tick_amount,
                counted: flags & 8 != 0,
                adjusted: flags & 16 != 0,
                repair: flags & 32 != 0,
            },
            flags,
        ))
    }
}
