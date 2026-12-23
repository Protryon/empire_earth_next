//! A gather order owns two independent references, even when a farm is
//! both resource and storage. Neither reference is the worker's claim.
use crate::{
    ids::{SavedUnitId, UnitHandle},
    units::{gather::Gather, rust_goal::Held},
    world::unit::UnitsById,
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GatherOrder {
    pub links: [Option<SavedUnitId>; 2],
    waiting_area: [f32; 3],
    destination: [f32; 3],
    gathering: bool,
    waiting: bool,
}

impl GatherOrder {
    pub fn capture(world: &World, ids: &UnitsById, g: Gather) -> Result<Self, &'static str> {
        let link = |held| match held {
            Held::None => Ok(None),
            Held::Object(h) => ids.saved(world, UnitHandle::raw_u64(h)).map(Some).map_err(|_| "missing gather target"),
            Held::Saved(_) => Err("unresolved gather target"),
        };
        Ok(Self {
            links: [link(g.resource)?, link(g.storage)?],
            waiting_area: g.waiting_area,
            destination: g.destination,
            gathering: g.gathering,
            waiting: g.waiting,
        })
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if (self.gathering && self.waiting)
            || !self.destination.into_iter().chain(self.waiting_area).all(f32::is_finite)
        {
            return Err("invalid gather order");
        }
        Ok(())
    }
    pub fn bind(self, world: &mut World, ids: &UnitsById, fresh: bool) -> Gather {
        let [resource, storage] = self.links.map(|saved| {
            let Some(saved) = saved else { return Held::None };
            let key = ids.resolve(saved).expect("installed gather target");
            if fresh {
                world.units_mut().add_holder(key).expect("retained gather target");
            }
            Held::Object(world.units().key_of(key).unwrap())
        });
        Gather {
            resource,
            storage,
            waiting_area: self.waiting_area,
            destination: self.destination,
            gathering: self.gathering,
            waiting: self.waiting,
        }
    }
    pub fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<u8> {
        for link in self.links {
            f.write_u32(link.map_or(u32::MAX, SavedUnitId::raw))?;
        }
        for n in self.waiting_area.into_iter().chain(self.destination) {
            f.write_f32(n)?;
        }
        Ok(u8::from(self.gathering) << 3 | u8::from(self.waiting) << 4)
    }
    pub fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<(Self, u8)> {
        let links = [f.read_u32()?, f.read_u32()?].map(|n| (n != u32::MAX).then_some(SavedUnitId::new(n)));
        let waiting_area = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
        let destination = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
        let flags = f.read_u8()?;
        if flags & 32 != 0 {
            return Err(Error::Failed);
        }
        Ok((Self { links, waiting_area, destination, gathering: flags & 8 != 0, waiting: flags & 16 != 0 }, flags))
    }
}
