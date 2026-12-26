//! Run the same VM job on desktop and in a dedicated browser worker (tools/wasm).
//! Keep this example independent of ee_game and its platform dependencies.
#![forbid(unsafe_code)]

use ee_lua::{Callback, Context, Function, Hook, Vm, LUA_MASKCOUNT, LUA_OK};
use std::cell::Cell;

const KEY: i64 = 0x0f000100000001;

struct ReadKey;
impl Callback for ReadKey {
    fn invoke(l: Context<'_>) -> i32 {
        let key = l.with_job_data::<i64, _>(|v| *v);
        if key < 0 {
            return l.error_msg(c"invalid key");
        }
        l.push_integer(key);
        1
    }
}

struct Sort;
impl Callback for Sort {
    fn invoke(l: Context<'_>) -> i32 {
        ee_lua::sort::table_sort(l)
    }
}

struct Budget;
impl Callback for Budget {
    fn invoke(l: Context<'_>) -> i32 {
        let steps = l.host::<Cell<u32>>();
        steps.set(steps.get() + 1);
        if steps.get() >= 3 {
            return l.error_msg(c"instruction limit");
        }
        0
    }
}

struct TooLarge;
impl Callback for TooLarge {
    fn invoke(l: Context<'_>) -> i32 {
        l.reserve_userdata(4 * 1024 * 1024);
        1
    }
}

fn run() -> i64 {
    let mut vm = Vm::new(Cell::new(0_u32), 1024 * 1024, 0x5eed_5eed);
    assert!(vm.is_open());
    let l = vm.context();
    l.requiref(c"_G", Function::BASE, true);
    l.push_cfunction(Function::new::<ReadKey>());
    l.set_field(1, c"key");
    l.push_cfunction(Function::new::<Sort>());
    l.set_field(1, c"sort");
    l.set_top(0);

    // Error paths go back through Rust callbacks to Lua's protected call.
    assert_eq!(l.load_buffer_text(b"return key()", c"=reject"), LUA_OK);
    assert_ne!(vm.pcall_with(&-1_i64, 0, 1, 0), LUA_OK);
    assert!(l.to_bytes(-1).unwrap().ends_with(b"invalid key"));
    l.pop(1);
    assert_eq!(l.load_buffer_text(b"for i=1,5000 do end", c"=budget"), LUA_OK);
    l.set_hook(Some(Hook::new::<Budget>()), LUA_MASKCOUNT, 100);
    let status = l.pcall(0, 0, 0);
    l.set_hook(None, 0, 0);
    assert_ne!(status, LUA_OK);
    assert!(l.to_bytes(-1).unwrap().ends_with(b"instruction limit"));
    assert_eq!(vm.get(), 3);
    l.pop(1);
    l.push_cfunction(Function::new::<TooLarge>());
    assert_ne!(l.pcall(0, 0, 0), LUA_OK);
    assert!(vm.memory().failed());
    l.pop(1);
    assert_eq!(l.get_top(), 0);

    // Reuse the VM after all three failures. Compare against an independent Rust sort.
    vm.start_job();
    let l = vm.context();
    let script = br#"
        local values, seed = {}, 12345
        for i = 1, 4096 do
            seed = (seed * 1103515245 + 12345) % 2147483648
            values[i] = seed % 1000000
        end
        sort(values)
        local total = 0
        for i, v in ipairs(values) do total = total + i * v end
        return key(), total
    "#;
    assert_eq!(l.load_buffer_text(script, c"=sort"), LUA_OK);
    assert_eq!(vm.pcall_with(&KEY, 0, 2, 0), LUA_OK);
    assert!(l.is_integer(1) && l.is_integer(2));
    assert_eq!(l.to_integer(1), KEY);
    let result = l.to_integer(2);
    let mut seed = 12345_i64;
    let mut values = Vec::with_capacity(4096);
    for _ in 0..4096 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        values.push(seed % 1000000);
    }
    values.sort();
    assert_eq!(result, values.iter().zip(1_i64..).map(|(v, i)| i * v).sum::<i64>());
    assert!(!vm.memory().failed());
    vm.close();
    assert_eq!(vm.memory().used(), 0);
    result
}

fn main() {
    let checksum = run();
    assert_eq!(run(), checksum);
    println!("LUA PASS key={KEY:014x} sorted={checksum} protected=ok budget=ok memory=ok restart=ok");
}
