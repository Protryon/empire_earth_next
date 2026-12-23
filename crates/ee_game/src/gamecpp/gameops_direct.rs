//! Unit queries, projectile setup and sound playback for the game host.
//! Test hosts supply recorded answers. Reject accidental live calls in those builds.

#[cfg(not(test))]
pub(crate) use imp::*;
#[cfg(test)]
pub(crate) use stubs::*;

/// cbindgen:ignore
#[cfg(test)]
mod stubs {
    use super::super::P;
    pub(crate) fn unit_position(_: P, _: &ee_sim::World) -> ee_base::math::types::Ge3DPoint {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn unit_model_in(_: P, _: &ee_sim::World) -> ee_sim::world::unit_class_fields::GraphicObjectHandle {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn verify(_: bool, _: i64) {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn has_tile_node(_: P, _: &ee_sim::World) -> bool {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn pw_gather_goal(
        _: &dyn ee_sim::world::game_hooks::GameWorld,
        _: Option<ee_sim::ids::GoalId>,
        _: &ee_sim::World,
    ) -> Option<ee_sim::ids::GoalId> {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn pw_gather_units(
        _: &dyn ee_sim::world::game_hooks::GameWorld,
        _: ee_sim::ids::GoalId,
        _: &ee_sim::World,
    ) -> (P, P) {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn cx_num_goal_queues(_: P, _: &ee_sim::World) -> usize {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn cx_set_launcher_class(_: P, _: P, _: &mut ee_sim::World) {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn cx_set_velocity(_: P, _: f32, _: &mut ee_sim::World) {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn sound_object_get(_: u32) -> ee_sim::world::unit_class_fields::SoundObjectHandle {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn so_play_node(_: ee_sim::world::unit_class_fields::SoundObjectHandle, _: [f32; 3]) -> P {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn so_play(
        _: ee_sim::world::unit_class_fields::SoundObjectHandle,
        _: [f32; 3],
    ) -> Option<ee_audio::sound::managerobj::InstanceId> {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn so_play_once(
        _: ee_sim::world::unit_class_fields::SoundObjectHandle,
        _: [f32; 3],
    ) -> Option<ee_audio::sound::managerobj::InstanceId> {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn sound_unload_sample(_: ee_sim::world::unit_class_fields::SoundObjectHandle) {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn sound_stop(_: P) {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn so_set_params(_: P, _: [f32; 3]) {
        unreachable!("no C++ in the tests")
    }
    pub(crate) fn so_volume(_: ee_sim::world::unit_class_fields::SoundObjectHandle) -> f32 {
        unreachable!("no C++ in the tests")
    }
}

#[cfg(not(test))]
mod imp {
    use ee_base::math::types::Ge3DPoint;
    use ee_sim::world::unit_class_fields::SoundObjectHandle;

    use super::super::records as rec;
    use super::super::{map, P};

    /// `EEUnitCast<EEComplexUnit>(unit)`.
    fn complex_cast(u: P, sim_world: &ee_sim::World) -> P {
        if u == 0 {
            return 0;
        }
        let kind = crate::gamecpp::records::with_unit(u, |rec| rec.rts.mObjectKind.mValue, sim_world) as usize;
        if ee_sim::units::kinds::EE_UNIT_OBJECT_KINDS[kind] & ee_sim::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0 {
            u
        } else {
            0
        }
    }

    /// `EEUnit::GetPosition`: a complex unit's model's location, else the centre of its tile at ground height.
    pub(crate) fn unit_position(u: P, sim_world: &ee_sim::World) -> Ge3DPoint {
        if complex_cast(u, sim_world) != 0 {
            let t = rec::with_unit(u, |unit| unit.physical_model.location, sim_world);
            return Ge3DPoint { x: t.x(), y: t.y(), z: t.z() };
        }
        let r = rec::with_unit(u, |rec| rec.rts, sim_world);
        Ge3DPoint {
            x: r.mTileX as f32 + 0.5,
            y: r.mTileY as f32 + 0.5,
            z: map::tile_height(rec::unit_tile(u, sim_world), sim_world),
        }
    }

    /// `EEUnit::GetModel`: a complex foundation's is its player's foundation graphic, else its upgrade's model.
    pub(crate) fn unit_model_in(
        u: P,
        sim_world: &ee_sim::World,
    ) -> ee_sim::world::unit_class_fields::GraphicObjectHandle {
        let cx = complex_cast(u, sim_world);
        if cx != 0 && crate::gamecpp::records::with_unit(cx, |rec| rec.complex.mIsFoundation, sim_world) {
            return rec::read_unit_in(
                rec::UnitKey::Handle(u),
                |world, unit| {
                    let class = unit.unit.mUnitClass.and_then(|id| world.class(id));
                    Some(ee_sim::units::uu_body::foundation_graphic(world, unit.rts.mPlayer, class))
                },
                sim_world,
            )
            .unwrap_or_default();
        }
        crate::gamecpp::records::with_upgrade(
            ee_sim::ids::StatsHandle::opt_raw(crate::gamecpp::records::with_unit(u, |rec| rec.unit.mStats, sim_world)),
            |rec| rec.links.mModel,
            sim_world,
        )
    }

    fn sound_manager() -> Option<ee_audio::sound::managerobj::SoundManagerId> {
        ee_audio::sound::managerobj::current()
    }

    /// The manager and the node `p` (`None` without either).
    fn sound_instance(
        p: P,
    ) -> Option<(ee_audio::sound::managerobj::SoundManagerId, ee_audio::sound::managerobj::Node)> {
        sound_manager().zip(ee_audio::sound::managerobj::Node::from_raw(p))
    }

    /// `ESVERIFY_AT(ok, line)`.
    pub(crate) fn verify(ok: bool, line: i64) {
        if !ok {
            ee_base::error::verify("C:\\EEX\\Empire Earth\\Empire Earth\\EEGameOps.cpp", line as u32, "a[0] != 0");
        }
    }

    pub(crate) fn has_tile_node(unit: P, sim_world: &ee_sim::World) -> bool {
        rec::with_unit(unit, |unit| unit.rts.mTileNode.is_some(), sim_world)
    }

    /// `EEGatherGoalCast(goal)`: the goal when it is a gather goal (`kGoalGather`), else 0.
    pub(crate) fn pw_gather_goal(
        _owner: &dyn ee_sim::world::game_hooks::GameWorld,
        goal: Option<ee_sim::ids::GoalId>,
        sim_world: &ee_sim::World,
    ) -> Option<ee_sim::ids::GoalId> {
        goal.filter(|&goal| crate::gamecpp::goal_kind(goal, sim_world) == 6)
    }

    /// A gather goal's resource and storage (`GetGatherResource()`, `GetGatherStorage()`).
    pub(crate) fn pw_gather_units(
        _owner: &dyn ee_sim::world::game_hooks::GameWorld,
        goal: ee_sim::ids::GoalId,
        sim_world: &ee_sim::World,
    ) -> (P, P) {
        let (resource, storage) = ee_sim::units::goal_obj::gather_units_in(sim_world, goal);
        (ee_sim::ids::UnitHandle::opt_raw(resource), ee_sim::ids::UnitHandle::opt_raw(storage))
    }

    /// Count live queues without copying their handles.
    pub(crate) fn cx_num_goal_queues(p: P, sim_world: &ee_sim::World) -> usize {
        rec::try_with_unit_in(
            p,
            |unit| {
                if unit.rts.mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT {
                    unit.goal_queue_count()
                } else {
                    0
                }
            },
            sim_world,
        )
        .unwrap_or(0)
    }

    pub(crate) fn cx_set_launcher_class(unit: P, class: P, sim_world: &mut ee_sim::World) {
        let id = rec::try_with_class_in(sim_world, class, ee_sim::world::UnitClass::id);
        crate::gamecpp::records::with_unit_mut(unit, |rec| rec.complex.mLauncherClass = id, sim_world);
    }

    pub(crate) fn cx_set_velocity(p: P, velocity: f32, sim_world: &mut ee_sim::World) {
        let stats = rec::with_unit(p, |rec| rec.unit.mStats, sim_world);
        let bc = stats.map_or(0.0, |s| {
            rec::with_upgrade(ee_sim::ids::StatsHandle::opt_raw(Some(s)), |u| u.fields.mBC, sim_world)
        });
        rec::with_unit_mut(p, |rec| ee_sim::units::cu_inline::set_velocity(&mut rec.complex, bc, velocity), sim_world);
    }
    pub(crate) fn sound_object_get(index: u32) -> SoundObjectHandle {
        crate::preload_media::sound_get(index)
    }
    pub(crate) fn so_play_node(sound: SoundObjectHandle, [volume, pan, pitch]: [f32; 3]) -> P {
        let Some(row) = crate::preload_media::sound_obj(sound) else { return 0 };
        sound_manager()
            .zip(row.sample())
            .and_then(|(m, sample)| m.play_node(sample, volume, pan, pitch, row.fields().mLooping))
            .map_or(0, |n| n.0 as P)
    }
    fn play_sample(
        sound: SoundObjectHandle,
        [volume, pan, pitch]: [f32; 3],
        once: bool,
    ) -> Option<ee_audio::sound::managerobj::InstanceId> {
        let row = crate::preload_media::sound_obj(sound)?;
        sound_manager()?.play(row.sample()?, volume, pan, pitch, !once && row.fields().mLooping)
    }
    pub(crate) fn so_play(
        sound: SoundObjectHandle,
        params: [f32; 3],
    ) -> Option<ee_audio::sound::managerobj::InstanceId> {
        play_sample(sound, params, false)
    }
    pub(crate) fn so_play_once(
        sound: SoundObjectHandle,
        params: [f32; 3],
    ) -> Option<ee_audio::sound::managerobj::InstanceId> {
        play_sample(sound, params, true)
    }
    pub(crate) fn sound_unload_sample(sound: SoundObjectHandle) {
        if let Some(row) = crate::preload_media::sound_obj(sound) {
            if let (Some(m), Some(sample)) = (sound_manager(), row.sample()) {
                let _ = m.unload(sample);
            }
        }
    }
    pub(crate) fn sound_stop(p: P) {
        if let Some((m, n)) = sound_instance(p) {
            m.stop_node(n, false);
        }
    }
    pub(crate) fn so_set_params(p: P, [volume, pan, pitch]: [f32; 3]) {
        if let Some((m, n)) = sound_instance(p) {
            let _ = m.node_set_parameters(n, volume, pan, pitch);
        }
    }
    pub(crate) fn so_volume(sound: SoundObjectHandle) -> f32 {
        crate::preload_media::sound_fields(sound).mVolume
    }
}
