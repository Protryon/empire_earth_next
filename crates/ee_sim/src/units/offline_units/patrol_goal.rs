//! Each patrol goal owns a reference to a shared route and optionally
//! another to its current point. Group and member goals can point at
//! different stops, even when they follow the same route.
use crate::{ids::SavedUnitId, units::patrol::Patrol, world::unit::UnitsById, World};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PatrolGoal {
    pub route: u32,
    pub target: Option<SavedUnitId>,
    pub forward: bool,
}

impl PatrolGoal {
    pub fn capture(w: &World, ids: &UnitsById, patrol: Patrol) -> Result<Self, &'static str> {
        let (route, point, forward) = patrol.live_handles().ok_or("unresolved patrol goal")?;
        let route = w.patrol_groups().get(route).ok_or("missing patrol route")?.id();
        let target =
            point.map(|handle| ids.saved(w, handle.raw_u64())).transpose().map_err(|_| "missing patrol target")?;
        Ok(Self { route, target, forward })
    }

    // The archive validates membership before allocating any goals. In-place
    // restoration keeps both links and may change only the travel direction.
    pub fn bind(self, w: &mut World, ids: &UnitsById, retain: bool) -> Patrol {
        let route = w.patrol_groups().by_id(self.route).expect("installed patrol route");
        let target = self.target.map(|saved| ids.resolve(saved).expect("installed patrol point"));
        Patrol::from_checkpoint(w, route, target, self.forward, retain)
    }

    pub fn write(self, f: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        f.write_u32(self.route)?;
        f.write_u32(self.target.map_or(u32::MAX, SavedUnitId::raw))?;
        f.write_u8(u8::from(self.forward))
    }

    pub fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<Self> {
        let route = f.read_u32()?;
        let target = match f.read_u32()? {
            u32::MAX => None,
            id => Some(SavedUnitId::new(id)),
        };
        let forward = match f.read_u8()? {
            0 => false,
            1 => true,
            _ => return Err(Error::Failed),
        };
        Ok(Self { route, target, forward })
    }
}
