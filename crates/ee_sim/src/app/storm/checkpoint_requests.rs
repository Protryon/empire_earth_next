//! External route ownership in the standalone checkpoint. A caller key
//! survives a reload. Path request IDs and arena handles are session-local.
use crate::astar::kinds::MachineType;
use crate::astar::{
    cm::{EeAStarCmFree, EeAStarCmTable},
    graph_search::GraphSearch,
    kinds::TileKind,
    pm, request,
    world_view::search_terrain,
};
use crate::ids::PathRequestId;
use crate::world::game_hooks::WorldStore;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};

pub(super) struct External {
    pub key: u32,
    record: pm::RequestRecord,
    active: Option<Plan>,
}
struct Plan {
    kind: MachineType,
    revs: i32,
    passes: i32,
}

impl External {
    pub fn capture(
        key: u32,
        source: &request::PathRequest,
        node: Option<&pm::Node>,
        world: &crate::World,
    ) -> Result<Self> {
        let active = if let Some(node) = node {
            let machine = node.graph_machine.ok_or(Error::Failed)?;
            let (kind, revs) = GraphSearch::plain_budget(world, machine).ok_or(Error::Failed)?;
            Some(Plan { kind, revs, passes: node.passes })
        } else {
            None
        };
        let route = Self { key, record: source.record(), active };
        route.validate(world)?;
        Ok(route)
    }

    pub fn pending(&self) -> bool {
        self.active.is_some()
    }

    pub fn validate(&self, world: &crate::World) -> Result<()> {
        let r = self.record.r;
        let map = world.map().ok_or(Error::Failed)?;
        if ![r.from, r.to].iter().chain(&self.record.path).all(|&[x, y]| map.tile(i64::from(x), i64::from(y)).is_some())
        {
            return Err(Error::Failed);
        }
        if let Some(plan) = &self.active {
            if r.done || plan.revs < 1 || !(1..=plan.revs).contains(&plan.passes) || !self.record.path.is_empty() {
                return Err(Error::Failed);
            }
            let terrain = search_terrain(world).ok_or(Error::Failed)?;
            if !terrain.valid_free_ids(EeAStarCmFree::SubSectors) {
                return Err(Error::Failed);
            }
            for &handle in terrain.table(EeAStarCmTable::PathSubSectors).iter().skip(1) {
                if handle.is_none() {
                    continue;
                }
                let sub = world.areas().sub(handle).ok_or(Error::Failed)?;
                // AcceptNeighbor only looks up changing gate owners when
                // the path mask itself does not already permit gates.
                if sub.kind == Some(TileKind::Gate) && !r.flags[TileKind::Gate as usize] {
                    return Err(Error::Failed);
                }
            }
        } else if !r.done {
            return Err(Error::Failed);
        }
        Ok(())
    }

    pub fn write(&self, file: &mut MemoryBuffer) -> Result<()> {
        let r = self.record.r;
        file.write_u32(self.key)?;
        for v in [r.from[0], r.from[1], r.to[0], r.to[1], r.player] {
            file.write_i32(v)?;
        }
        for flag in r.flags {
            file.write_bool(flag)?;
        }
        if let Some(plan) = &self.active {
            file.write_i32(plan.passes)?;
            file.write_i32(plan.kind.raw())?;
            file.write_i32(plan.revs)?;
        } else {
            file.write_i32(0)?;
            file.write_i32(r.length)?;
            file.write_u32(u32::try_from(self.record.path.len()).map_err(|_| Error::Failed)?)?;
            for &[x, y] in &self.record.path {
                file.write_i32(x)?;
                file.write_i32(y)?;
            }
        }
        Ok(())
    }

    pub fn read(file: &mut MemoryBuffer) -> Result<Self> {
        let key = file.read_u32()?;
        let mut record = pm::RequestRecord::default();
        let r = &mut record.r;
        r.from = [file.read_i32()?, file.read_i32()?];
        r.to = [file.read_i32()?, file.read_i32()?];
        r.player = file.read_i32()?;
        for flag in &mut r.flags {
            *flag = match file.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(Error::Failed),
            };
        }
        let passes = file.read_i32()?;
        let active = if passes == 0 {
            r.done = true;
            r.length = file.read_i32()?;
            for _ in 0..file.read_u32()? {
                record.path.push([file.read_i32()?, file.read_i32()?]);
            }
            None
        } else {
            Some(Plan { passes, kind: MachineType::new(file.read_i32()?), revs: file.read_i32()? })
        };
        Ok(Self { key, record, active })
    }

    pub fn issue(self, store: &WorldStore, sim_world: &mut crate::World) -> Result<PathRequestId> {
        let Some(plan) = self.active else {
            return pm::restore_completed(store, self.record, sim_world).ok_or(Error::Failed);
        };
        let r = self.record.r;
        let handle = pm::call(
            store,
            pm::PathCall::RequestPath {
                player: crate::ids::RecordedPlayer::from_record(r.player as u32),
                from: r.from.into(),
                to: r.to.into(),
                flags: request::EePathAsgFlags { player: 0, flags: r.flags },
                kind: plan.kind,
                revs: i64::from(plan.revs),
                modifier: None,
                unlimited: false,
            },
            sim_world,
        )
        .request()
        .ok_or(Error::Failed)?;
        if !pm::replay_graph(store, handle, Some(plan.passes), sim_world) {
            request::cancel_and_release(store, handle, sim_world);
            return Err(Error::Failed);
        }
        Ok(handle)
    }
}
