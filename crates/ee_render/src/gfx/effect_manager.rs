//! Effect registration, persistence and record operations. The simulation
//! drives each update, including goal markers and queued destruction.
//! Only borrow the store for one operation at a time. A release or step
//! can enqueue work and create more effects in this same manager.

use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_state::EffectFile;
use crate::gfx::effect_state::SaveVersion;
use ee_sim::world::effect_store::tracer::Projectile;
use ee_sim::world::effect_store::{EffectAction, EffectKey as EffectPtr, EffectStore, EffectTick, EffectUpdate};

/// `kNoEffectHandle`.
const NO_HANDLE: u32 = 0;
/// `Step`'s and `RepairPointers`' "remove me".
const REMOVE: i32 = 7;
/// The store, borrowed for one operation at a time.
pub trait StoreAccess {
    fn with<R>(&mut self, f: impl FnOnce(&mut EffectStore) -> R) -> R;
}

/// The effects and the goal markers as the manager calls them (the C++'s).
pub trait ManagerHost {
    fn kind(&mut self, e: EffectPtr) -> EffectKind;
    fn handle(&mut self, e: EffectPtr) -> u32;
    fn loaded_registration(&mut self, e: EffectPtr) -> (u32, Option<Projectile>) {
        (self.handle(e), None)
    }
    fn set_handle(&mut self, e: EffectPtr, handle: u32);
    fn saved(&mut self, e: EffectPtr) -> bool;
    fn set_saved(&mut self, e: EffectPtr, saved: bool);
    /// `UReferenceCounter::Reference`
    fn reference(&mut self, e: EffectPtr);
    /// `EEEffect::Release` (may delete the effect)
    fn release(&mut self, e: EffectPtr, sim_world: &mut ee_sim::World);
    fn set_up(&mut self, e: EffectPtr, sim_world: &mut ee_sim::World) -> i32;
    fn step(&mut self, e: EffectPtr, tick: EffectTick, sim_world: &mut ee_sim::World) -> i32;
    fn repair(&mut self, e: EffectPtr, sim_world: &mut ee_sim::World) -> i32;
    /// the effect's graphic effect is above the detail setting
    fn above_detail(&mut self, e: EffectPtr) -> bool;
    /// a load-time effect of a saved kind (0: a kind that has none)
    fn new_loaded(&mut self, kind: EffectKind, _sim_world: &ee_sim::World) -> EffectPtr;
    fn load<F: EffectFile>(&mut self, e: EffectPtr, file: &mut F, sim_world: &mut ee_sim::World) -> i32;
    fn save<F: EffectFile>(&mut self, e: EffectPtr, file: &mut F, sim_world: &mut ee_sim::World) -> i32;
    fn goals_update(&mut self, sim_world: &mut ee_sim::World);
    fn goals_load<F: EffectFile>(&mut self, file: &mut F) -> i32;
    fn goals_repair(&mut self) -> i32;
}

/// `AddEffect`: the effect first in the list, indexed under a new handle (`new_handle`) or its own, referenced.
fn add_effect<S: StoreAccess, H: ManagerHost>(
    s: &mut S,
    h: &mut H,
    e: EffectPtr,
    new_handle: bool,
    (own, projectile): (u32, Option<Projectile>),
) {
    let handle = s.with(|s| s.admit(e, new_handle, own, projectile));
    h.set_handle(e, handle);
    h.reference(e);
}

/// `RemoveEffect`: unlinked and released.
pub fn remove_effect<S: StoreAccess, H: ManagerHost>(
    s: &mut S,
    h: &mut H,
    e: EffectPtr,
    sim_world: &mut ee_sim::World,
) {
    s.with(|s| s.unlink(e));
    h.release(e, sim_world);
}

/// The registration of an entry point's new effect (null: none, 0): unsaved when the plan says so, set up, added
/// under a new handle even when the set-up fails; returns the set-up's result and the handle (`None`: no effect).
pub fn create<S: StoreAccess, H: ManagerHost>(
    s: &mut S,
    h: &mut H,
    e: EffectPtr,
    saved: bool,
    reserved: Option<u32>,
    projectile: Option<Projectile>,
    sim_world: &mut ee_sim::World,
) -> (i32, Option<u32>) {
    if e == 0 {
        return (0, None);
    }
    if !saved {
        h.set_saved(e, false);
    }
    let result = h.set_up(e, sim_world);
    if let Some(handle) = reserved {
        h.set_handle(e, handle);
    }
    let own = h.handle(e);
    add_effect(s, h, e, reserved.is_none(), (own, projectile));
    (result, Some(h.handle(e)))
}

/// `ClearEffects`: every indexed effect, in handle order, released, removed and unindexed.
pub fn clear<S: StoreAccess, H: ManagerHost>(s: &mut S, h: &mut H, sim_world: &mut ee_sim::World) {
    while let Some((handle, e)) = s.with(|s| s.at_or_after(0)) {
        h.release(e, sim_world);
        remove_effect(s, h, e, sim_world);
        s.with(|s| s.erase(handle));
    }
}

/// `RepairPointers`: each effect in handle order repairs its pointers; one whose unit is gone (7) or that is above
/// the detail setting is released, removed and unindexed; the walk stops at another error. Then the goal markers'.
pub fn repair<S: StoreAccess, H: ManagerHost>(s: &mut S, h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let mut result = 0;
    let mut cursor: u64 = 0;
    while result == 0 {
        let Some((handle, e)) = s.with(|s| s.at_or_after(cursor)) else { break };
        cursor = handle as u64 + 1;
        result = h.repair(e, sim_world);
        if result == REMOVE || h.above_detail(e) {
            h.release(e, sim_world);
            remove_effect(s, h, e, sim_world);
            s.with(|s| s.erase(handle));
            result = 0;
        }
    }
    if result == 0 {
        result = h.goals_repair();
    }
    result
}

/// `Load`: the handle counter, the effect count, each effect's kind and its own load (a kind without a load-time
/// effect reads nothing more); an effect is added even when its load fails, under its own handle unless a save
/// before 0.200 has none or one past the counter; then the goal markers and the destruction queue. Returns the
/// first error.
pub fn load<S: StoreAccess, H: ManagerHost, F: EffectFile>(
    s: &mut S,
    h: &mut H,
    file: &mut F,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> i32 {
    // the original's local starts uninitialized (the counter of a failed read is garbage there)
    let mut last: u32 = 0;
    let mut result = file.read_u32(&mut last);
    s.with(|s| s.set_last_handle(last));
    if result != 0 {
        return result;
    }
    let mut count: i32 = 0;
    result = file.read_i32(&mut count);
    if result != 0 {
        return result;
    }
    let mut i: i32 = 0;
    while i < count {
        if result != 0 {
            return result;
        }
        let mut kind: u32 = 0;
        result = file.read_u32(&mut kind);
        if result != 0 {
            return result;
        }
        let e = h.new_loaded(EffectKind(kind as i32), sim_world);
        if e != 0 {
            result = h.load(e, file, sim_world);
            let handle = h.handle(e);
            let new_handle = version <= SaveVersion::minor(0xc8) && (handle == NO_HANDLE || handle > last);
            let registration = h.loaded_registration(e);
            add_effect(s, h, e, new_handle, registration);
        }
        i += 1;
    }
    if result == 0 {
        result = h.goals_load(file);
        if result == 0 {
            let mut queued: u32 = 0;
            result = file.read_u32(&mut queued);
            let mut j: u32 = 0;
            while j < queued && result == 0 {
                let mut handle: u32 = 0;
                result = file.read_u32(&mut handle);
                if result == 0 && handle != NO_HANDLE {
                    s.with(|s| s.queue_destroy(handle));
                }
                j += 1;
            }
        }
    }
    result
}

/// `Save`: the handle counter, the saved effects' count, each saved effect in handle order (its kind, then its own
/// save: a write error can be overwritten by the next effect's result), the destruction queue.
pub fn save<S: StoreAccess, H: ManagerHost, F: EffectFile>(
    s: &mut S,
    h: &mut H,
    file: &mut F,
    mut absent: Vec<super::effect_storm::ArchivedStorm>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let last = s.with(|s| s.last_handle());
    let mut result = file.write_u32(last);
    if result != 0 {
        return result;
    }
    let mut effects = Vec::new();
    let mut cursor: u64 = 0;
    while let Some((handle, e)) = s.with(|s| s.at_or_after(cursor)) {
        cursor = handle as u64 + 1;
        effects.push((handle, e));
    }
    let mut count = absent.len() as i32;
    for &(_, e) in &effects {
        if h.saved(e) {
            count = count.wrapping_add(1);
        }
    }
    result = file.write_i32(count);
    if result != 0 {
        return result;
    }
    absent.sort_by_key(|storm| std::cmp::Reverse(storm.handle));
    for (handle, e) in effects {
        while absent.last().is_some_and(|storm| storm.handle < handle) {
            result = absent.pop().unwrap().save(file);
        }
        if !h.saved(e) {
            continue;
        }
        let kind = h.kind(e).0 as u32;
        result = file.write_u32(kind);
        if result == 0 {
            result = h.save(e, file, sim_world);
        }
    }
    for storm in absent.into_iter().rev() {
        result = storm.save(file);
    }
    if result == 0 {
        let queued = s.with(|s| s.destroyed_len()) as u32;
        result = file.write_u32(queued);
        let mut i: u32 = 0;
        while i < queued && result == 0 {
            let handle = s.with(|s| s.destroyed_at(i as usize));
            result = file.write_u32(handle);
            i += 1;
        }
    }
    result
}

/// Drive the simulation's plan without holding store references across
/// callbacks. The current record is live until both releases complete.
pub fn update<S: StoreAccess, H: ManagerHost>(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    s: &mut S,
    h: &mut H,
    tick: EffectTick,
    sim_world: &mut ee_sim::World,
) {
    let mut update = EffectUpdate::new(tick);
    while let Some(action) = s.with(|store| update.advance(store)) {
        match action {
            EffectAction::UpdateGoals => h.goals_update(sim_world),
            EffectAction::Release(effect) => h.release(effect, sim_world),
            EffectAction::AreaIcon(effect) => {
                // Presentation cannot extend or shorten this lifetime.
                h.step(effect, update.step_icon(owner, sim_world), sim_world);
            }
            EffectAction::Step(effect, time) => {
                let finished = (h.step(effect, time, sim_world) == REMOVE).then(|| h.handle(effect));
                update.finish_step(owner, finished, sim_world);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn destroy_queued(s: &mut Plain, h: &mut Host, sim_world: &mut ee_sim::World) -> i32 {
        let mut queue = ee_sim::world::effect_store::DestroyQueue::default();
        while let Some(effect) = queue.next_release(&mut s.0) {
            h.release(effect, sim_world);
        }
        queue.result()
    }

    struct Plain(EffectStore);

    impl StoreAccess for Plain {
        fn with<R>(&mut self, f: impl FnOnce(&mut EffectStore) -> R) -> R {
            f(&mut self.0)
        }
    }

    #[derive(Clone, Debug, Default)]
    struct Fx {
        kind: i32,
        handle: u32,
        saved: bool,
        refs: i32,
        data: u32,
        /// step results to give, front first (then 0)
        steps: Vec<i32>,
        repair: i32,
        above: bool,
        /// a step creates an effect of this kind
        spawns: Option<i32>,
    }

    /// Effects by address; a log of every call, in order.
    #[derive(Default)]
    struct Host {
        fx: BTreeMap<EffectPtr, Fx>,
        next_ptr: EffectPtr,
        log: Vec<String>,
        goals: i32,
        /// the effects steps made (registered by the test)
        spawned: Vec<EffectPtr>,
    }

    impl Host {
        fn new_fx(&mut self, fx: Fx) -> EffectPtr {
            self.next_ptr += 16;
            self.fx.insert(self.next_ptr, Fx { refs: 1, ..fx });
            self.next_ptr
        }
    }

    impl ManagerHost for Host {
        fn kind(&mut self, e: EffectPtr) -> EffectKind {
            EffectKind(self.fx[&e].kind)
        }
        fn handle(&mut self, e: EffectPtr) -> u32 {
            self.fx[&e].handle
        }
        fn set_handle(&mut self, e: EffectPtr, handle: u32) {
            self.fx.get_mut(&e).unwrap().handle = handle;
        }
        fn saved(&mut self, e: EffectPtr) -> bool {
            self.fx[&e].saved
        }
        fn set_saved(&mut self, e: EffectPtr, saved: bool) {
            self.log.push(format!("unsaved {e}"));
            self.fx.get_mut(&e).unwrap().saved = saved;
        }
        fn reference(&mut self, e: EffectPtr) {
            self.fx.get_mut(&e).unwrap().refs += 1;
        }
        fn release(&mut self, e: EffectPtr, _sim_world: &mut ee_sim::World) {
            self.log.push(format!("release {e}"));
            let f = self.fx.get_mut(&e).expect("released after delete");
            f.refs -= 1;
            if f.refs == 0 {
                self.fx.remove(&e);
                self.log.push(format!("delete {e}"));
            }
        }
        fn set_up(&mut self, e: EffectPtr, _sim_world: &mut ee_sim::World) -> i32 {
            self.log.push(format!("setup {e}"));
            self.fx[&e].kind
        }
        fn step(&mut self, e: EffectPtr, _: EffectTick, _sim_world: &mut ee_sim::World) -> i32 {
            self.log.push(format!("step {e}"));
            let f = self.fx.get_mut(&e).unwrap();
            let spawn = f.spawns.take();
            let r = if f.steps.is_empty() { 0 } else { f.steps.remove(0) };
            if let Some(kind) = spawn {
                let n = self.new_fx(Fx { kind, saved: true, ..Fx::default() });
                self.spawned.push(n);
            }
            r
        }
        fn repair(&mut self, e: EffectPtr, _sim_world: &mut ee_sim::World) -> i32 {
            self.log.push(format!("repair {e}"));
            self.fx[&e].repair
        }
        fn above_detail(&mut self, e: EffectPtr) -> bool {
            self.fx[&e].above
        }
        fn new_loaded(&mut self, kind: EffectKind, _sim_world: &ee_sim::World) -> EffectPtr {
            if kind.0 == 0x11 || kind.0 as u32 > 0x47 {
                return 0;
            }
            self.new_fx(Fx { kind: kind.0, saved: true, ..Fx::default() })
        }
        fn load<F: EffectFile>(&mut self, e: EffectPtr, file: &mut F, _sim_world: &mut ee_sim::World) -> i32 {
            let mut handle = 0;
            let mut r = file.read_u32(&mut handle);
            let mut data = 0;
            if r == 0 {
                r = file.read_u32(&mut data);
            }
            let f = self.fx.get_mut(&e).unwrap();
            f.handle = handle;
            f.data = data;
            r
        }
        fn save<F: EffectFile>(&mut self, e: EffectPtr, file: &mut F, _sim_world: &mut ee_sim::World) -> i32 {
            let f = self.fx[&e].clone();
            let r = file.write_u32(f.handle);
            if r != 0 {
                return r;
            }
            file.write_u32(f.data)
        }
        fn goals_update(&mut self, _sim_world: &mut ee_sim::World) {
            self.log.push("goals".into());
        }
        fn goals_load<F: EffectFile>(&mut self, file: &mut F) -> i32 {
            let mut g = 0;
            let r = file.read_i32(&mut g);
            self.goals = g;
            r
        }
        fn goals_repair(&mut self) -> i32 {
            self.log.push("goals repair".into());
            self.goals
        }
    }

    #[derive(Default)]
    struct Mem {
        items: Vec<(char, u32)>,
        at: usize,
        fail_at: Option<usize>,
    }

    impl Mem {
        fn read(&mut self, ty: char) -> Result<u32, i32> {
            if self.fail_at == Some(self.at) || self.at >= self.items.len() {
                return Err(5);
            }
            let (t, v) = self.items[self.at];
            assert_eq!(t, ty, "item {}", self.at);
            self.at += 1;
            Ok(v)
        }
        fn write(&mut self, ty: char, v: u32) -> i32 {
            if self.fail_at == Some(self.items.len()) {
                // one failure: the next write goes through
                self.fail_at = None;
                return 5;
            }
            self.items.push((ty, v));
            0
        }
    }

    impl EffectFile for Mem {
        fn is_open(&mut self) -> bool {
            true
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            self.read('u').map(|x| *v = x).err().unwrap_or(0)
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            self.read('i').map(|x| *v = x as i32).err().unwrap_or(0)
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            self.read('f').map(|x| *v = f32::from_bits(x)).err().unwrap_or(0)
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            self.read('b').map(|x| *v = x != 0).err().unwrap_or(0)
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.write('u', v)
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.write('i', v as u32)
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.write('f', v.to_bits())
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.write('b', v as u32)
        }
    }

    fn list(s: &Plain) -> Vec<EffectPtr> {
        let mut v = Vec::new();
        let mut e = s.0.head();
        while e != 0 {
            v.push(e);
            e = s.0.next(e);
        }
        v
    }

    fn made(s: &mut Plain, h: &mut Host, kind: i32, sim_world: &mut ee_sim::World) -> EffectPtr {
        let e = h.new_fx(Fx { kind, saved: true, ..Fx::default() });
        let p = ee_sim::world::effect_store::plan(
            ee_sim::world::effect_store::EffectEntry::Placed,
            ee_sim::world::graphic_effects::GraphicKind(kind),
            true,
            false,
            false,
        );
        create(s, h, e, p.saved, None, None, sim_world);
        e
    }

    #[test]
    fn creation_sets_up_then_adds_under_a_new_handle() {
        let sim_world = &mut ee_sim::World::new();
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        assert_eq!(create(&mut s, &mut h, 0, true, None, None, sim_world), (0, None));
        let a = h.new_fx(Fx { kind: 0x3b, saved: true, handle: 77, ..Fx::default() });
        assert_eq!(create(&mut s, &mut h, a, false, None, None, sim_world), (0x3b, Some(1)));
        assert_eq!(h.log, vec![format!("unsaved {a}"), format!("setup {a}")]);
        assert!(!h.fx[&a].saved);
        assert_eq!(h.fx[&a].refs, 2);
        let b = made(&mut s, &mut h, 6, sim_world);
        assert_eq!(h.fx[&b].handle, 2);
        assert_eq!(list(&s), vec![b, a]);
    }

    #[test]
    fn a_failed_visual_setup_does_not_change_a_projectile_deadline() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::world::effect_store::tracer::{ProjectileClock, ShotFlight};
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        let e = h.new_fx(Fx { kind: 0x21, ..Fx::default() });
        let shot = ProjectileClock::Shot(ShotFlight { position: 0., speed: 0.5 }).bind(None, None);
        assert_eq!(create(&mut s, &mut h, e, true, None, Some(shot), sim_world), (0x21, Some(1)));
        let owner = &crate::gfx::effect_obj::tests::MockUnits;
        for count in [1, 1, 0] {
            update(owner, &mut s, &mut h, EffectTick { tick_time: 1., ..Default::default() }, sim_world);
            assert_eq!(s.0.count(), count);
        }
        assert!(!h.fx.contains_key(&e));
    }

    #[test]
    fn a_reserved_effect_keeps_its_handle_even_on_setup_failure() {
        let sim_world = &mut ee_sim::World::new();
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        s.0.set_last_handle(12);
        let fx = h.new_fx(Fx { kind: 3, ..Fx::default() });
        assert_eq!(create(&mut s, &mut h, fx, true, Some(12), None, sim_world), (3, Some(12)));
        assert_eq!(s.0.find(12), fx);
        let next = made(&mut s, &mut h, 5, sim_world);
        assert_eq!(h.fx[&next].handle, 13);
        s.0.queue_destroy(12);
        assert_eq!(destroy_queued(&mut s, &mut h, sim_world), 3);
        assert_eq!(s.0.find(12), 0);
        assert_eq!(list(&s), vec![next]);
    }

    #[test]
    fn update_steps_newest_first_and_removes_finished_effects() {
        let sim_world = &mut ee_sim::World::new();
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        let a = made(&mut s, &mut h, 4, sim_world);
        let b = made(&mut s, &mut h, 5, sim_world);
        let c = made(&mut s, &mut h, 6, sim_world);
        h.fx.get_mut(&b).unwrap().steps = vec![7];
        h.fx.get_mut(&c).unwrap().spawns = Some(8);
        // the queue: a's handle, a handle with no effect, no handle
        s.0.queue_destroy(1);
        s.0.queue_destroy(40);
        s.0.queue_destroy(0);
        h.log.clear();
        update(&crate::gfx::effect_obj::tests::MockUnits, &mut s, &mut h, EffectTick::default(), sim_world);
        // the effect c's step made, registered after the walk
        for e in std::mem::take(&mut h.spawned) {
            create(&mut s, &mut h, e, true, None, None, sim_world);
        }
        assert_eq!(
            h.log,
            vec![
                "goals".to_string(),
                format!("release {a}"),
                format!("release {a}"),
                format!("delete {a}"),
                format!("step {c}"),
                format!("step {b}"),
                format!("release {b}"),
                format!("release {b}"),
                format!("delete {b}"),
                format!("setup {}", h.next_ptr),
            ]
        );
        assert_eq!(list(&s), vec![h.next_ptr, c]);
        assert_eq!(s.0.count(), 2);
        assert_eq!(s.0.destroyed_len(), 0);
        // the queue's result: the last handle looked at
        s.0.queue_destroy(3);
        assert_eq!(destroy_queued(&mut s, &mut h, sim_world), 3);
        s.0.queue_destroy(0);
        assert_eq!(destroy_queued(&mut s, &mut h, sim_world), 9);
        assert_eq!(destroy_queued(&mut s, &mut h, sim_world), 0);
    }

    #[test]
    fn repair_drops_lost_and_detailed_effects_and_stops_at_errors() {
        let sim_world = &mut ee_sim::World::new();
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        let a = made(&mut s, &mut h, 4, sim_world);
        let b = made(&mut s, &mut h, 5, sim_world);
        let c = made(&mut s, &mut h, 6, sim_world);
        let d = made(&mut s, &mut h, 7, sim_world);
        h.fx.get_mut(&a).unwrap().repair = 7;
        h.fx.get_mut(&b).unwrap().above = true;
        h.fx.get_mut(&c).unwrap().repair = 3;
        h.log.clear();
        assert_eq!(repair(&mut s, &mut h, sim_world), 3);
        assert_eq!(
            h.log,
            vec![
                format!("repair {a}"),
                format!("release {a}"),
                format!("release {a}"),
                format!("delete {a}"),
                format!("repair {b}"),
                format!("release {b}"),
                format!("release {b}"),
                format!("delete {b}"),
                format!("repair {c}"),
            ]
        );
        assert_eq!(list(&s), vec![d, c]);
        h.fx.get_mut(&c).unwrap().repair = 0;
        h.goals = 4;
        h.log.clear();
        assert_eq!(repair(&mut s, &mut h, sim_world), 4);
        assert_eq!(h.log, vec![format!("repair {c}"), format!("repair {d}"), "goals repair".to_string()]);
        clear(&mut s, &mut h, sim_world);
        assert_eq!((s.0.count(), s.0.list_len()), (0, 0));
        assert!(h.fx.is_empty());
    }

    #[test]
    fn invisible_storm_preserves_archive_order_and_round_trips_in_the_existing_codec() {
        let sim_world = &mut ee_sim::World::new();
        use crate::gfx::{effect_state as state, effect_storm as storm};
        let mut store = Plain(EffectStore::new());
        let mut host = Host::default();
        made(&mut store, &mut host, 4, sim_world);
        store.0.set_last_handle(2);
        made(&mut store, &mut host, 6, sim_world);
        store.0.queue_destroy(1);
        let tiles = vec![[1, 2], [3, 4], [1, 2]];
        for (rain, graphic_id, kind) in
            [(true, 0x54, storm::EE_GFX_EFFECT_KIND_RAIN), (false, 0xac, storm::EE_GFX_EFFECT_KIND_SNOW)]
        {
            let archive = storm::ArchivedStorm {
                handle: 2,
                graphic_id,
                rain,
                tiles: tiles.clone(),
                center: [1, 2],
                radius: 3.,
                intensity: 0.5,
            };
            let mut file = Mem::default();
            assert_eq!(save(&mut store, &mut host, &mut file, vec![archive], sim_world), 0);
            // The original serializer writes the graphic ID as signed
            // and the reader consumes exactly those four bytes unsigned.
            assert_eq!(
                &file.items[..7],
                &[('u', 3), ('i', 3), ('u', 4), ('u', 1), ('u', 0), ('u', kind.0 as u32), ('i', graphic_id as u32)]
            );
            file.items[6].0 = 'u';
            file.at = 6;
            let mut record = state::EeGfxEffectRecord::new(kind);
            let mut base = state::EeGfxEffectLoaded::default();
            assert_eq!(state::load_base(&mut record, &mut file, &mut base), 0);
            assert_eq!((record.handle, base.graphic_effect_id, base.unit_id), (2, graphic_id as u32, u32::MAX));
            assert_eq!(state::load_3d(&mut record, &mut file), 0);
            let mut lists = storm::EeGfxStormLists::default();
            assert_eq!(storm::load_storm(&mut record, &mut lists, &mut file), 0);
            assert_eq!(lists.tiles, tiles);
            assert_eq!((record.storm.center_x, record.storm.center_y, record.storm.intensity), (1, 2, 0.5));
            assert_eq!(&file.items[file.at..], &[('u', 6), ('u', 3), ('u', 0), ('u', 1), ('u', 1)]);
            assert_eq!(store.0.find(2), 0);
        }
    }

    #[test]
    fn save_and_load_round_trip() {
        let sim_world = &mut ee_sim::World::new();
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        let a = made(&mut s, &mut h, 4, sim_world);
        let b = made(&mut s, &mut h, 0x3b, sim_world);
        let c = made(&mut s, &mut h, 6, sim_world);
        assert!(!h.fx[&b].saved);
        h.fx.get_mut(&a).unwrap().data = 11;
        h.fx.get_mut(&c).unwrap().data = 33;
        s.0.queue_destroy(9);
        s.0.queue_destroy(2);
        let mut f = Mem::default();
        assert_eq!(save(&mut s, &mut h, &mut f, Vec::new(), sim_world), 0);
        assert_eq!(
            f.items,
            vec![
                ('u', 3),
                ('i', 2),
                ('u', 4),
                ('u', 1),
                ('u', 11),
                ('u', 6),
                ('u', 3),
                ('u', 33),
                ('u', 2),
                ('u', 9),
                ('u', 2)
            ]
        );
        // the goal markers' read sits before the queue
        f.items.insert(8, ('i', 0));
        let mut t = Plain(EffectStore::new());
        let mut g = Host::default();
        assert_eq!(load(&mut t, &mut g, &mut f, SaveVersion::minor(0x10c), sim_world), 0);
        assert_eq!(t.0.last_handle(), 3);
        let l = list(&t);
        assert_eq!(
            l.iter().map(|e| (g.fx[e].kind, g.fx[e].handle, g.fx[e].data)).collect::<Vec<_>>(),
            vec![(6, 3, 33), (4, 1, 11)]
        );
        assert_eq!((t.0.find(1), t.0.find(3)), (l[1], l[0]));
        assert_eq!((t.0.destroyed_len(), t.0.destroyed_at(0), t.0.destroyed_at(1)), (2, 9, 2));
    }

    #[test]
    fn old_saves_give_handles_anew_and_errors_stop_the_load() {
        let sim_world = &mut ee_sim::World::new();
        // 0.200 and before: an effect without a handle or past the counter takes a new one
        let file = |items: Vec<(char, u32)>| Mem { items, ..Mem::default() };
        // two effects (no handle; handle 9 past the counter 5), then kind 0x11, which has no load-time effect and
        // reads nothing more, then the goal markers and a queue of one handle 0 (not queued)
        let items2 = vec![
            ('u', 5),
            ('i', 3),
            ('u', 4),
            ('u', 0),
            ('u', 1),
            ('u', 4),
            ('u', 9),
            ('u', 2),
            ('u', 0x11),
            ('i', 0),
            ('u', 1),
            ('u', 0),
        ];
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        assert_eq!(load(&mut s, &mut h, &mut file(items2.clone()), SaveVersion::minor(0xc8), sim_world), 0);
        let got: Vec<_> = list(&s).iter().map(|e| (h.fx[e].kind, h.fx[e].handle)).collect();
        assert_eq!(got, vec![(4, 7), (4, 6)]);
        assert_eq!(s.0.last_handle(), 7);
        assert_eq!(s.0.destroyed_len(), 0);
        // later saves keep the handles
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        assert_eq!(load(&mut s, &mut h, &mut file(items2), SaveVersion::minor(0xc9), sim_world), 0);
        let got: Vec<_> = list(&s).iter().map(|e| (h.fx[e].kind, h.fx[e].handle)).collect();
        assert_eq!(got, vec![(4, 9), (4, 0)]);
        // an effect's failed load: it is still added, and the load stops there
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        let mut f = file(vec![('u', 5), ('i', 2), ('u', 4), ('u', 3)]);
        assert_eq!(load(&mut s, &mut h, &mut f, SaveVersion::minor(0x10c), sim_world), 5);
        assert_eq!(s.0.list_len(), 1);
        // a failed counter read still sets the counter (to the local's value)
        let mut s = Plain(EffectStore::new());
        s.0.set_last_handle(9);
        assert_eq!(load(&mut s, &mut h, &mut file(vec![]), SaveVersion::minor(0x10c), sim_world), 5);
        assert_eq!(s.0.last_handle(), 0);
        // a negative count loads nothing and goes on to the goals
        let mut s = Plain(EffectStore::new());
        assert_eq!(
            load(
                &mut s,
                &mut h,
                &mut file(vec![('u', 1), ('i', (-2i32) as u32), ('i', 0), ('u', 0)]),
                SaveVersion::minor(0x10c),
                sim_world
            ),
            0
        );
    }

    #[test]
    fn a_save_error_can_be_overwritten_by_the_next_effect() {
        let sim_world = &mut ee_sim::World::new();
        let mut s = Plain(EffectStore::new());
        let mut h = Host::default();
        made(&mut s, &mut h, 4, sim_world);
        made(&mut s, &mut h, 5, sim_world);
        // the first effect's kind write fails; the second's succeed: the save goes on to the queue
        let mut f = Mem { fail_at: Some(2), ..Mem::default() };
        assert_eq!(save(&mut s, &mut h, &mut f, Vec::new(), sim_world), 0);
        assert_eq!(f.items, vec![('u', 2), ('i', 2), ('u', 5), ('u', 2), ('u', 0), ('u', 0)]);
        // the last effect's error stops it before the queue
        let mut f = Mem { fail_at: Some(5), ..Mem::default() };
        assert_eq!(save(&mut s, &mut h, &mut f, Vec::new(), sim_world), 5);
        assert_eq!(f.items.len(), 5);
    }
}
