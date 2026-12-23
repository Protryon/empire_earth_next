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

#[test]
fn plain_data_walk_leaves_the_stack_as_it_was() {
    let vm = Vm::new((), usize::MAX, 1);
    let l = vm.context();
    l.push_bool_table(3);
    l.push_bytes(b"below");
    for (index, max_depth, plain) in [(1, 3, true), (-2, 3, true), (1, 2, false), (2, 0, true), (9, 3, false)] {
        assert_eq!(l.is_plain_data(index, max_depth), plain, "{index} {max_depth}");
        assert_eq!(l.get_top(), 2);
    }
    // the innermost table holds the outermost
    l.get_field(1, c"a");
    l.get_field(-1, c"a");
    l.push_value(1);
    l.raw_seti(-2, 1);
    assert!(!l.is_plain_data(1, 100));
    assert!(!l.is_plain_data(-1, 100));
    assert_eq!(l.get_top(), 4);
}

impl Context<'_> {
    /// `depth` tables, each the last one's `a` beside a boolean.
    fn push_bool_table(self, depth: i32) {
        self.new_table();
        self.push_boolean(true);
        self.set_field(-2, c"flag");
        if depth > 1 {
            self.push_bool_table(depth - 1);
            self.set_field(-2, c"a");
        }
    }
}

#[test]
fn a_handle_gives_its_words_back_and_nothing_else_does() {
    let vm = Vm::new((), usize::MAX, 1);
    let l = vm.context();
    l.push_handle([7, u64::MAX]);
    l.new_table();
    l.push_integer(5);
    l.set_field(-2, c"__metatable");
    l.set_metatable(-2);
    assert_eq!(l.to_handle(-1), Some([7, u64::MAX]));
    assert_eq!(l.get_metafield(-1, c"__metatable"), LUA_TNUMBER);
    l.set_top(1);
    l.reserve_userdata(16);
    l.new_table();
    l.push_integer(7);
    for other in 2..=4 {
        assert_eq!(l.to_handle(other), None);
    }
    assert_eq!(l.get_top(), 4);
}

/// A job that borrows the caller's data for writing, as a mod's handler has the game's world.
struct Lent<'a>(std::cell::RefCell<&'a mut Vec<i64>>);
struct LentVec;
impl JobType for LentVec {
    type Of<'a> = Lent<'a>;
}
struct Append;
impl Callback for Append {
    fn invoke(ctx: Context<'_>) -> i32 {
        let value = ctx.to_integer(1);
        let count = ctx.with_lent_job::<LentVec, _>(|job| {
            job.0.borrow_mut().push(value);
            job.0.borrow().len()
        });
        ctx.push_integer(count as i64);
        1
    }
}

#[test]
fn a_job_may_borrow_from_the_caller_and_a_nested_call_has_its_own() {
    let vm = Vm::new((), usize::MAX, 1);
    let l = vm.context();
    let mut list = vec![7];
    for value in [8, 9] {
        l.push_cfunction(Function::new::<Append>());
        l.push_integer(value);
        let job = Lent(std::cell::RefCell::new(&mut list));
        assert_eq!(vm.pcall_lending::<LentVec>(&job, 1, 1), LUA_OK);
    }
    assert_eq!(l.to_integer(-1), 3);
    assert_eq!(list, [7, 8, 9]);
    // another type of job is told apart
    l.push_cfunction(Function::new::<Append>());
    l.push_integer(1);
    let call = std::panic::AssertUnwindSafe(|| vm.pcall_with(&0i64, 1, 1, 0));
    assert!(std::panic::catch_unwind(call).is_err() && list.len() == 3);
}

struct ReadText;
impl Callback for ReadText {
    fn invoke(ctx: Context<'_>) -> i32 {
        ctx.check_bytes(1);
        0
    }
}

/// What a job's functions copied counts for the memory limit as the state's own memory does.
#[test]
fn copies_of_strings_are_limited_too() {
    let mut vm = Vm::new((), 1 << 20, 1);
    let run = |vm: &Vm<()>| {
        let l = vm.context();
        l.requiref(c"_G", Function::BASE, true);
        l.requiref(c"string", Function::STRING, true);
        l.push_cfunction(Function::new::<ReadText>());
        l.set_field(1, c"read");
        let chunk = b"local s, n = ('x'):rep(1 << 16), 0 while pcall(read, s) do n = n + 1 end return n";
        assert_eq!(l.load_buffer_text(chunk, c"=t"), LUA_OK);
        assert_eq!(vm.pcall_with(&0i64, 0, 1, 0), LUA_OK);
        let count = l.to_integer(-1);
        l.set_top(0);
        count
    };
    assert_eq!(run(&vm), 17);
    assert!(vm.memory().failed());
    vm.start_job();
    assert_eq!(run(&vm), 17);
}

/// (Lua itself does not collect for a buffer.)
#[test]
fn garbage_is_no_reason_to_refuse_memory() {
    let run = |chunk: &str| {
        let mut vm = Vm::new((), 1 << 20, 1);
        vm.start_job();
        let l = vm.context();
        l.requiref(c"_G", Function::BASE, true);
        l.requiref(c"string", Function::STRING, true);
        l.requiref(c"table", Function::TABLE, true);
        l.set_gc_pause(1000);
        assert_eq!(l.load_buffer_text(chunk.as_bytes(), c"=t"), LUA_OK);
        let status = vm.pcall_with(&0i64, 0, 0, 0);
        (status, vm.memory().failed(), vm.memory().used(), vm.memory().peak())
    };
    for cured in [
        // (small garbage, then a buffer that has no room beside it; what is kept puts the next cycle past the limit)
        "local kept = {} for i = 1, 5000 do kept[i] = {} end for i = 1, 120 do
            for j = 1, i do local s = ('x'):rep(5000 + j) end
            local s = ('y'):rep(300000)
        end",
        "local t = {} for i = 1, 90 do t[i] = ('x'):rep(3000) end for i = 1, 300 do local s = table.concat(t, i) end",
        "for i = 1, 300 do local s = ('x'):rep(20000):gsub('x', { x = 'yy' }) end",
        "for i = 1, 20000 do local t = { i, i, i, i, i, i, i, i, i, i } end",
    ] {
        let (status, failed, used, peak) = run(cured);
        assert!(status == LUA_OK && !failed, "{cured}: {status} {used} {peak}");
        assert_eq!(run(cured), (status, failed, used, peak), "{cured}");
    }
    for greedy in [
        "local s = ('x'):rep(3 << 20)",
        "local t = {} for i = 1, 100 do t[i] = ('x'):rep(20000) .. i end",
        "local t = {} while true do t[#t + 1] = { #t } end",
        "pcall(string.rep, 'x', 3 << 20) error('caught')",
    ] {
        let (status, failed, ..) = run(greedy);
        assert!(status != LUA_OK && failed, "{greedy}: {status}");
    }
}
