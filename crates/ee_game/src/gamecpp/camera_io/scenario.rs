//! Scenario camera transitions. The live camera can run follow logic between manager reads.
use ee_sim::{ids::ScenarioManagerId, scenario::store::SavedCamera, world::game_hooks::GameWorld};

/// Cinematic key operations borrow the actual source or destination field for one call.
pub(super) enum Command<'a> {
    ResetPath,
    ClearA,
    ClearB,
    TurnReset,
    SetMode(i32),
    GetMode(&'a mut i32),
    GetZoom(&'a mut f32),
    SetChanged,
    Update,
    SetZoom(f32),
    SetOffset(&'a ee_base::math::types::Ge3DPoint),
    SetLocation(&'a ee_base::math::types::Ge3DPoint),
    SetViewTurn(&'a ee_base::math::types::GeTransformation),
    SetOffsetTurn(&'a ee_base::math::types::GeTransformation),
    GetOffset(&'a mut ee_base::math::types::Ge3DPoint),
    GetLocation(&'a mut ee_base::math::types::Ge3DPoint),
    GetViewTurn(&'a mut ee_base::math::types::GeTransformation),
    GetOffsetTurn(&'a mut ee_base::math::types::GeTransformation),
}

fn save_key(key: &mut ee_sim::scenario::store::ScenarioCameraKey, mut call: impl FnMut(Command<'_>)) {
    use Command::*;
    call(GetOffset(&mut key.offset));
    call(GetLocation(&mut key.focus));
    call(GetViewTurn(&mut key.view_turn));
    call(GetOffsetTurn(&mut key.offset_turn));
}
fn restore_key(key: &ee_sim::scenario::store::ScenarioCameraKey, mut call: impl FnMut(Command<'_>)) {
    use Command::*;
    call(SetOffset(&key.offset));
    call(SetLocation(&key.focus));
    call(SetViewTurn(&key.view_turn));
    call(SetOffsetTurn(&key.offset_turn));
}

pub(super) struct Cinematic<'a> {
    pub owner: &'a dyn GameWorld,
    pub manager: ScenarioManagerId,
}
impl Cinematic<'_> {
    fn snapshot(&self) -> SavedCamera {
        self.owner.inspect(|world| world.scenario().manager(self.manager).expect("live manager").saved_camera())
    }
    pub(super) fn save(&self, mut call: impl FnMut(Command<'_>)) {
        // Keep the path metadata that the camera getters do not write.
        let mut saved = self.snapshot();
        save_key(&mut saved.key, &mut call);
        call(Command::GetMode(&mut saved.mode));
        call(Command::GetZoom(&mut saved.zoom));
        self.owner.update(|world| {
            if let Some(manager) = world.scenario_mut().manager_mut(self.manager) {
                manager.save_camera(saved);
            }
        });
        reset(call);
    }
    pub(super) fn restore(&self, mut call: impl FnMut(Command<'_>)) {
        reset(&mut call);
        call(Command::TurnReset);
        // Mode and zoom can each change the manager. Freeze the key only once both have run.
        call(Command::SetMode(self.snapshot().mode));
        call(Command::SetZoom(self.snapshot().zoom));
        restore_key(&self.snapshot().key, &mut call);
        call(Command::SetChanged);
        call(Command::Update);
    }
}

fn reset(mut call: impl FnMut(Command<'_>)) {
    call(Command::ResetPath);
    call(Command::ClearB);
    call(Command::ClearA);
}

#[test]
fn cinematic_commands_read_and_write_the_matching_key_fields() {
    use Command as Cmd;
    let mut key = ee_sim::scenario::store::ScenarioCameraKey::default();

    let mut order = Vec::new();
    save_key(&mut key, |cmd| {
        order.push(match cmd {
            Cmd::GetOffset(_) => 0,
            Cmd::GetLocation(pt) => {
                pt.x = 37.;
                1
            }
            Cmd::GetViewTurn(_) => 2,
            Cmd::GetOffsetTurn(turn) => {
                turn.m[0][1] = 0.75;
                3
            }
            _ => panic!(),
        })
    });
    restore_key(&key, |cmd| {
        order.push(match cmd {
            Cmd::SetOffset(pt) => {
                assert_eq!(pt.x, 0.);
                4
            }
            Cmd::SetLocation(pt) => {
                assert_eq!(pt.x, 37.);
                5
            }
            Cmd::SetViewTurn(turn) => {
                assert_eq!(turn.m[0][1], 0.);
                6
            }
            Cmd::SetOffsetTurn(turn) => {
                assert_eq!(turn.m[0][1], 0.75);
                7
            }
            _ => panic!(),
        })
    });
    assert_eq!(order, [0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn restore_samples_after_each_follow_callback_and_keeps_the_key_together() {
    use Command::*;
    let cell = crate::sim_world::WorldCell::isolated();
    let owner: &dyn GameWorld = &cell;
    let manager = owner.update(|world| {
        let store = world.scenario_mut();
        let id = store.new_manager();
        store.manager_mut(id).unwrap().camera_key.changed = true;
        id
    });
    let camera = Cinematic { owner, manager };
    let mut order = Vec::new();
    camera.save(|cmd| {
        order.push(match cmd {
            GetOffset(pt) => {
                pt.x = 1.;
                "offset"
            }
            GetLocation(pt) => {
                pt.x = 2.;
                "location"
            }
            GetViewTurn(t) => {
                t.m[0][1] = 3.;
                "view"
            }
            GetOffsetTurn(_) => "turn",
            GetMode(out) => {
                *out = 3;
                "mode"
            }
            GetZoom(out) => {
                *out = 1.;
                "zoom"
            }
            ResetPath => "reset",
            ClearB => "b",
            ClearA => "a",
            _ => panic!(),
        })
    });
    assert_eq!(order, ["offset", "location", "view", "turn", "mode", "zoom", "reset", "b", "a"]);
    assert!(camera.snapshot().key.changed);
    order.clear();
    camera.restore(|cmd| {
        order.push(match cmd {
            ResetPath => "reset",
            ClearB => "b",
            ClearA => "a",
            TurnReset => "turn-reset",
            SetMode(3) => {
                owner.update(|world| world.scenario_mut().manager_mut(manager).unwrap().fields.mSavedZoom = 7.);
                "mode"
            }
            SetZoom(level) => {
                assert_eq!(level, 7.);
                owner.update(|world| world.scenario_mut().manager_mut(manager).unwrap().camera_key.offset.x = 4.);
                "zoom"
            }
            SetOffset(pt) => {
                assert_eq!(pt.x, 4.);
                owner.update(|world| world.scenario_mut().manager_mut(manager).unwrap().camera_key.focus.x = 8.);
                "offset"
            }
            SetLocation(pt) => {
                assert_eq!(pt.x, 2.);
                "location"
            }
            SetViewTurn(t) => {
                assert_eq!(t.m[0][1], 3.);
                "view"
            }
            SetOffsetTurn(_) => "turn",
            SetChanged => "changed",
            Update => "update",
            _ => panic!(),
        })
    });
    assert_eq!(
        order,
        ["reset", "b", "a", "turn-reset", "mode", "zoom", "offset", "location", "view", "turn", "changed", "update"]
    );
    assert_eq!(camera.snapshot().key.focus.x, 8.);
}
