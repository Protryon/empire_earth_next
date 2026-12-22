use super::*;
use std::rc::Rc;

struct ReadJob;
impl Callback for ReadJob {
    fn invoke(ctx: Context<'_>) -> i32 {
        let value = ctx.with_job_data::<Rc<i64>, _>(|job| **job);
        if value < 0 {
            return ctx.error_msg(c"rejected");
        }
        ctx.push_integer(value);
        1
    }
}

#[test]
fn failed_call_releases_thread_local_borrow_before_vm_moves() {
    let vm = Vm::new((), usize::MAX, 1);
    let memory = vm.memory().clone();
    let rejected = Rc::new(-1i64);
    vm.context().push_cfunction(Function::new::<ReadJob>());
    assert_ne!(vm.pcall_with(&rejected, 0, 1, 0), LUA_OK);
    assert!(vm.data.job.get().is_none());
    assert_eq!(Rc::strong_count(&rejected), 1);
    vm.context().pop(1);
    std::thread::spawn(move || {
        let mut vm = vm;
        let l = vm.context();
        l.push_cfunction(Function::new::<ReadJob>());
        assert_eq!(vm.pcall_with(&Rc::new(37i64), 0, 1, 0), LUA_OK);
        assert_eq!(l.to_integer(-1), 37);
        assert!(vm.data.job.get().is_none());
        vm.close();
        vm.close();
    })
    .join()
    .unwrap();
    assert_eq!(memory.used(), 0);
}

#[test]
fn strings_outlive_the_stack_slot_and_collection() {
    let vm = Vm::new((), usize::MAX, 1);
    let l = vm.context();
    l.requiref(c"_G", Function::BASE, true);
    l.push_bytes(&[b'z'; 4096]);
    let bytes = l.to_bytes(-1).unwrap();
    l.pop(1);
    l.get_field(1, c"collectgarbage");
    assert_eq!(l.pcall(0, 0, 0), LUA_OK);
    assert_eq!(bytes, &[b'z'; 4096]);
}

#[test]
fn invalid_inputs_stop_before_the_c_api() {
    let vm = Vm::new((), usize::MAX, 1);
    let l = vm.context();
    for bad in [0i32, -1, i32::MIN, i32::MAX] {
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.push_value(bad))).is_err());
    }
    assert_eq!(l.get_top(), 0);
    assert!(std::panic::catch_unwind(|| check_format(c"%I", b"s")).is_err());
    assert!(std::panic::catch_unwind(|| check_format(c"%s%s", b"s")).is_err());
}

#[test]
fn failed_creation_keeps_a_closed_owner() {
    let vm = Vm::new((), 0, 1);
    assert!(!vm.is_open());
    assert_eq!(vm.memory().used(), 0);
}
