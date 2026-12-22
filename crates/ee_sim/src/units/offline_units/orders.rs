//! Completed route data and owned queue timers. No arena goal or queue
//! address crosses this boundary. Pending searches require the server turn.
use crate::{
    units::{
        dop_save,
        goals::{grow_unit_goal_queues, EeUnitsGoalQueue, GoalTimer, QueueWriter},
        save_prim::{Primitive, SaveIo},
        waypoints::{EeUnitsWaypoint, EeUnitsWaypoints},
    },
    world::Unit,
};
use ee_base::{
    fs::{Error, FsFile, FsWrite, MemoryBuffer, ResultCode},
    math::types::Ge3DPoint,
};
use ee_data::value_codecs::{point_3d_load, point_3d_save};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Orders {
    points: Option<Vec<EeUnitsWaypoint>>,
    timers: Vec<GoalTimer>,
    pub(super) path_done: bool,
    pub(super) arrived: bool,
}

impl Orders {
    pub(super) fn queue_count(&self) -> usize {
        self.timers.len()
    }

    pub(super) fn capture(unit: &Unit) -> Result<Self, &'static str> {
        let mut timers = Vec::new();
        for (index, &address) in unit.goal_queues().iter().enumerate() {
            let q = unit.owned_goal_queue(index).ok_or("external goal queue")?;
            if std::ptr::from_ref(q).addr() != address || q.unit != unit.as_handle() {
                return Err("foreign goal queue");
            }
            timers.push(q.timer);
        }
        if unit.owned_goal_queue(timers.len()).is_some() || u32::try_from(timers.len()).is_err() {
            return Err("inconsistent goal queue count");
        }
        let points = unit.waypoints.as_ref().map(|route| (0..route.len()).map(|i| route[i]).collect());
        let orders = Self { points, timers, path_done: unit.complex.mIsPathDone, arrived: unit.complex.mHasArrived };
        orders.validate().map_err(|_| "invalid waypoint path")?;
        Ok(orders)
    }

    fn validate(&self) -> ee_base::fs::Result<()> {
        let Some(points) = &self.points else { return Ok(()) };
        if i32::try_from(points.len()).is_err() {
            return Err(Error::Failed);
        }
        let mut prior = None;
        for point in points {
            // The first segment can have a nonzero start after popping
            // completed points. Keep accumulated distances bit for bit.
            if !point.location.iter().all(|x| x.is_finite())
                || !point.distance.is_finite()
                || !point.start_distance.is_finite()
                || point.start_distance < 0.
                || point.distance < point.start_distance
                || prior.is_some_and(|last| point.start_distance != last)
            {
                return Err(Error::Failed);
            }
            prior = Some(point.distance);
        }
        Ok(())
    }

    pub(super) fn accepts(&self, current: &Self) -> bool {
        current.timers.len() <= self.timers.len() && (self.points.is_some() || current.points.is_none())
    }

    pub(super) fn apply(&self, unit: &mut Unit) {
        grow_unit_goal_queues(unit, self.timers.len());
        for (index, &timer) in self.timers.iter().enumerate() {
            unit.owned_goal_queue_mut(index).expect("installed queue").timer = timer;
        }
        if let Some(points) = &self.points {
            let route = unit.waypoints.get_or_insert_with(|| Box::new(EeUnitsWaypoints::default()));
            route.clear();
            for &point in points {
                route.push_back(point);
            }
        }
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        file.write_u8(u8::from(self.points.is_some()) | u8::from(self.path_done) << 1 | u8::from(self.arrived) << 2)?;
        let mut writer = Writer(file);
        if let Some(points) = &self.points {
            let status = dop_save::waypoints(&mut writer, points.len(), |writer, index| {
                let point = points[index];
                let [x, y, z] = point.location;
                (point_3d_save(&Ge3DPoint { x, y, z }, writer.0).code(), point)
            });
            if status != 0 {
                return Err(Error::Failed);
            }
        }
        let mut queues = dop_save::queues(&mut writer, self.timers.len()).map_err(|_| Error::Failed)?;
        match queues.advance(&mut writer, |index| EeUnitsGoalQueue { timer: self.timers[index], ..Default::default() })
        {
            Ok(None) => Ok(()),
            _ => Err(Error::Failed),
        }
    }

    pub(super) fn read(file: &mut MemoryBuffer) -> ee_base::fs::Result<Self> {
        let flags = file.read_u8()?;
        if flags > 7 {
            return Err(Error::Failed);
        }
        let points = if flags & 1 != 0 {
            let count = file.read_i32()?;
            if count < 0 {
                return Err(Error::Failed);
            }
            let mut points = Vec::new();
            for _ in 0..count {
                let Ge3DPoint { x, y, z } = point_3d_load(file)?;
                points.push(EeUnitsWaypoint {
                    location: [x, y, z],
                    distance: file.read_f32()?,
                    start_distance: file.read_f32()?,
                });
            }
            Some(points)
        } else {
            None
        };
        let mut timers = Vec::new();
        for _ in 0..file.read_u32()? {
            if file.read_u32()? != 0 {
                return Err(Error::Failed);
            }
            let start = file.read_u32()?;
            let time = file.read_u32()?;
            let started = match file.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(Error::Failed),
            };
            timers.push(GoalTimer { start, time, started });
        }
        let orders = Self { points, timers, path_done: flags & 2 != 0, arrived: flags & 4 != 0 };
        if orders == Self::default() {
            return Err(Error::Failed);
        }
        orders.validate()?;
        Ok(orders)
    }
}

/// Use the unit save routines for the waypoint deque and queue slots.
struct Writer<'a>(&'a mut MemoryBuffer);
impl SaveIo for Writer<'_> {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        match field {
            Primitive::WriteI32(v) => self.0.write_i32(v),
            Primitive::WriteF32(v) => self.0.write_f32(v),
            Primitive::WriteU32(v) => self.0.write_u32(v),
            _ => Err(Error::Failed),
        }
        .code()
    }
}
impl QueueWriter for Writer<'_> {
    type Entry = ();
    fn write_u32(&mut self, value: u32) -> i32 {
        self.0.write_u32(value).code()
    }
    fn write_u8(&mut self, value: u8) -> i32 {
        self.0.write_u8(value).code()
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.write_u8(u8::from(value))
    }
    fn prepare_entry(&self, _goal: Option<crate::ids::GoalId>) -> (u8, ()) {
        unreachable!("only timer records are offered")
    }
}
