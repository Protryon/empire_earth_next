use super::*;

/// A value a host writes into a table's field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar<'a> {
    Bool(bool),
    Int(i64),
    Str(&'a [u8]),
}

macro_rules! lua_methods {
    ($this:ident,
        $(
            $(#[$attr:meta])*
            fn $name:ident($($arg:ident : $ty:ty),* $(,)?) $(-> $ret:ty)? [$($guard:stmt;)*] => |$l:ident| $body:expr;
        )*
    ) => {
        $(
            $(#[$attr])*
            #[inline(always)]
            pub fn $name($this, $($arg: $ty),*) $(-> $ret)? {
                $($guard)*
                let $l = $this.state;
                // SAFETY: the private context borrows a live state. The checks
                // above validate stack indices, operand counts and capacity.
                unsafe { $body }
            }
        )*
    };
}

impl Context<'_> {
    fn need(self, n: i32) {
        assert!(self.get_top() >= n, "Lua stack underflow");
    }
    fn room(self, n: i32) {
        if !self.check_stack(n) {
            self.error_msg(c"stack overflow");
        }
    }
    fn slot(self, idx: i32) {
        let top = self.get_top();
        assert!(idx != 0 && (-top..=top).contains(&idx), "invalid Lua stack slot");
    }
    fn index(self, idx: i32) {
        self.index_at(idx, self.get_top())
    }
    /// An acceptable index of a stack with `top` slots: a slot, a free one past them, or a pseudo-index.
    fn index_at(self, idx: i32, top: i32) {
        if idx > 0 {
            if idx > top {
                self.room(idx - top)
            }
        } else if idx > LUA_REGISTRYINDEX {
            assert!(idx != 0 && idx >= -top, "invalid Lua stack slot");
        } else {
            assert!(idx >= LUA_REGISTRYINDEX - 255);
        }
    }
    /// `index` for a call that also takes `n` operands from the stack: one look at its top.
    fn operands(self, idx: i32, n: i32) {
        let top = self.get_top();
        assert!(top >= n, "Lua stack underflow");
        self.index_at(idx, top)
    }
    fn check_top(self, idx: i32) {
        let top = self.get_top();
        assert!(idx >= -top - 1, "Lua stack underflow");
        if idx > top {
            self.room(idx - top)
        }
    }
    fn check_call(self, args: i32, results: i32) {
        assert!((0..self.get_top()).contains(&args) && results >= 0);
        if results > args + 1 {
            self.room(results - args - 1)
        }
    }
}

impl<'a> Context<'a> {
    lua_methods! {self,
        fn reserve_userdata(bytes: usize) [self.room(1);] => |l| { lua_newuserdatauv(l, bytes, 0); };
        /// A handle: a userdata that holds `words`, a host's own numbers for a thing of its own. A script can only pass
        /// it on. `to_handle` knows one by its user value slot, which no other userdata of this crate has.
        fn push_handle(words: [u64; 2]) [self.room(1);] => |l| {
            lua_newuserdatauv(l, std::mem::size_of::<[u64; 2]>(), 1).cast::<[u64; 2]>().write(words);
        };
        /// The words of the handle at `idx`; None for any other value.
        fn to_handle(idx: i32) -> Option<[u64; 2]> [self.index(idx); self.room(1);] => |l| {
            if lua_type(l, idx) != LUA_TUSERDATA {
                return None;
            }
            let idx = lua_absindex(l, idx);
            let is_handle = lua_getiuservalue(l, idx, 1) != -1; // LUA_TNONE: it has no such slot
            lua_settop(l, -2);
            is_handle.then(|| lua_touserdata(l, idx).cast::<[u64; 2]>().read())
        };
        /// Takes the table or nil on the top of the stack as the metatable of the table or userdata at `idx`.
        fn set_metatable(idx: i32) [self.operands(idx, 1);] => |l| {
            assert!(matches!(lua_type(l, idx), LUA_TTABLE | LUA_TUSERDATA));
            assert!(matches!(lua_type(l, -1), LUA_TNIL | LUA_TTABLE));
            lua_setmetatable(l, idx);
        };
        fn at_panic(f: Function) [] => |l| { lua_atpanic(l, f.0); };
        fn set_hook(func: Option<Hook>, mask: i32, count: i32) [assert!(mask == 0 || (mask == LUA_MASKCOUNT && count > 0));] => |l| lua_sethook(l, func.map(|h| h.0), mask, count);
        /// The collector starts a cycle when the memory has grown to `percent` of what the last one left (Lua: 250).
        /// Returns the setting before.
        fn set_gc_pause(percent: i32) -> i32 [assert!((100..=1000).contains(&percent));] => |l| lua_gc(l, LUA_GCPARAM, LUA_GCPPAUSE, percent);
        /// Each collection runs to its end at once. In Lua's steps, what is freed follows the order in which a cycle finds
        /// the objects, and that their addresses: a script at its memory limit could fail on one machine only.
        fn collect_whole_cycles() [] => |l| { lua_gc(l, LUA_GCPARAM, LUA_GCPSTEPMUL, 0); };
        fn abs_index(idx: i32) -> i32 [self.index(idx);] => |l| lua_absindex(l, idx);
        fn get_top() -> i32 [] => |l| lua_gettop(l);
        fn set_top(idx: i32) [self.check_top(idx);] => |l| lua_settop(l, idx);
        fn push_value(idx: i32) [self.index(idx); self.room(1);] => |l| lua_pushvalue(l, idx);
        fn insert(idx: i32) [self.slot(idx);] => |l| lua_rotate(l, idx, 1);
        fn replace(idx: i32) [assert!(idx != LUA_REGISTRYINDEX && self.type_of(idx) != -1); self.need(1);] => |l| {
            lua_copy(l, -1, idx);
            lua_settop(l, -2);
        };
        fn check_stack(extra: i32) -> bool [assert!((0..=1_000_000).contains(&extra));] => |l| lua_checkstack(l, extra) != 0;
        fn check_stack_msg(sz: i32, msg: &CStr) [assert!((0..=1_000_000).contains(&sz));] => |l| luaL_checkstack(l, sz, msg.as_ptr());
        fn type_of(idx: i32) -> i32 [self.index(idx);] => |l| lua_type(l, idx);
        fn type_name(tp: i32) -> &'a CStr [] => |l| { assert!((-1..=LUA_TTHREAD).contains(&tp)); CStr::from_ptr(lua_typename(l, tp)) };
        fn is_integer(idx: i32) -> bool [self.index(idx);] => |l| lua_isinteger(l, idx) != 0;
        fn to_boolean(idx: i32) -> bool [self.index(idx);] => |l| lua_toboolean(l, idx) != 0;
        fn to_integer(idx: i32) -> i64 [self.index(idx);] => |l| lua_tointegerx(l, idx, std::ptr::null_mut());
        fn to_number(idx: i32) -> f64 [self.index(idx);] => |l| lua_tonumberx(l, idx, std::ptr::null_mut());
        fn to_bytes(idx: i32) -> Option<&'a [u8]> [self.index(idx);] => |l| {
            let mut len = 0usize;
            let p = lua_tolstring(l, idx, &mut len);
            if p.is_null() {
                None
            } else if len == 0 {
                Some(&[])
            } else {
                Some(self.copy_bytes(std::slice::from_raw_parts(p.cast::<u8>(), len)))
            }
        };
        fn to_cstr(idx: i32) -> Option<&'a CStr> [self.index(idx);] => |l| {
            let p = lua_tolstring(l, idx, std::ptr::null_mut());
            if p.is_null() {
                None
            } else {
                Some(self.copy_str(CStr::from_ptr(p)))
            }
        };
        fn raw_len(idx: i32) -> u64 [self.index(idx);] => |l| lua_rawlen(l, idx);
        fn to_pointer(idx: i32) -> *const c_void [self.index(idx);] => |l| lua_topointer(l, idx);
        fn upvalue_userdata(n: i32) -> *mut c_void [assert!((1..=255).contains(&n));] => |l| lua_touserdata(l, lua_upvalueindex(n));
        fn push_nil() [self.room(1);] => |l| lua_pushnil(l);
        fn push_boolean(b: bool) [self.room(1);] => |l| lua_pushboolean(l, i32::from(b));
        fn push_number(n: f64) [self.room(1);] => |l| lua_pushnumber(l, n);
        fn push_integer(n: i64) [self.room(1);] => |l| lua_pushinteger(l, n);
        fn push_bytes(s: &[u8]) [self.room(1);] => |l| {
            lua_pushlstring(l, s.as_ptr().cast(), s.len());
        };
        fn push_cstr(s: &CStr) [self.room(1);] => |l| {
            lua_pushlstring(l, s.as_ptr(), s.to_bytes().len());
        };
        fn push_cclosure(f: Function, n: i32) [assert!((0..=255).contains(&n) && n <= self.get_top()); self.room(1);] => |l| lua_pushcclosure(l, f.0, n);
        fn create_table(narr: i32, nrec: i32) [assert!(narr >= 0 && nrec >= 0); self.room(1);] => |l| lua_createtable(l, narr, nrec);
        fn get_metatable(idx: i32) -> bool [self.index(idx); self.room(1);] => |l| lua_getmetatable(l, idx) != 0;
        fn get_field(idx: i32, key: &CStr) -> i32 [self.index(idx); self.room(1);] => |l| lua_getfield(l, idx, key.as_ptr());
        fn set_field(idx: i32, key: &CStr) [self.operands(idx, 1);] => |l| lua_setfield(l, idx, key.as_ptr());
        /// `t[key] = value` for each field in turn, on the table on the top of the stack. The stack is checked once.
        fn set_fields(fields: &[(&CStr, Scalar<'_>)]) [assert_eq!(self.type_of(-1), LUA_TTABLE); self.room(1);] => |l| {
            for &(key, value) in fields {
                match value {
                    Scalar::Bool(b) => lua_pushboolean(l, i32::from(b)),
                    Scalar::Int(n) => lua_pushinteger(l, n),
                    Scalar::Str(s) => {
                        lua_pushlstring(l, s.as_ptr().cast(), s.len());
                    }
                }
                lua_setfield(l, -2, key.as_ptr());
            }
        };
        fn get_table(idx: i32) -> i32 [self.operands(idx, 1);] => |l| lua_gettable(l, idx);
        fn set_table(idx: i32) [self.operands(idx, 2);] => |l| lua_settable(l, idx);
        fn raw_get(idx: i32) -> i32 [self.operands(idx, 1);] => |l| { assert_eq!(lua_type(l, idx), LUA_TTABLE); lua_rawget(l, idx) };
        fn raw_set(idx: i32) [self.operands(idx, 2);] => |l| { assert_eq!(lua_type(l, idx), LUA_TTABLE); lua_rawset(l, idx) };
        fn raw_geti(idx: i32, n: i64) -> i32 [self.index(idx); self.room(1);] => |l| { assert_eq!(lua_type(l, idx), LUA_TTABLE); lua_rawgeti(l, idx, n) };
        fn raw_seti(idx: i32, n: i64) [self.operands(idx, 1);] => |l| { assert_eq!(lua_type(l, idx), LUA_TTABLE); lua_rawseti(l, idx, n) };
        fn geti(idx: i32, n: i64) -> i32 [self.index(idx); self.room(1);] => |l| lua_geti(l, idx, n);
        fn seti(idx: i32, n: i64) [self.operands(idx, 1);] => |l| lua_seti(l, idx, n);
        fn compare_lt(idx1: i32, idx2: i32) -> bool [self.index(idx1); self.index(idx2);] => |l| lua_compare(l, idx1, idx2, LUA_OPLT) != 0;
        fn next(idx: i32) -> bool [self.operands(idx, 1); self.room(1);] => |l| { assert_eq!(lua_type(l, idx), LUA_TTABLE); lua_next(l, idx) != 0 };
        /// Whether the value is what a [`Context::next`] walk could copy out as data: nil, a boolean, an integer, a
        /// string, or a table of such values under integer or string keys, with no metatable, no cycle and at most
        /// `max_depth` tables on a path. The operands are checked once: past `idx` the walk reads only the keys and
        /// values it pushed. It raises nothing, and grows the Lua stack as that walk does (4 slots a table).
        fn is_plain_data(idx: i32, max_depth: usize) -> bool [self.index(idx);] => |l| {
            let base = lua_gettop(l);
            let root = lua_absindex(l, idx);
            // the open tables: the outermost at `root`, each inner one above its key and its outer table's
            let slot = |depth: usize| if depth == 1 { root } else { base + 2 * (depth as i32 - 1) };
            let mut depth = 0;
            let mut deepest = 0;
            let mut value = root;
            let plain = loop {
                match lua_type(l, value) {
                    LUA_TNIL | LUA_TBOOLEAN | LUA_TSTRING => {}
                    LUA_TNUMBER if lua_isinteger(l, value) != 0 => {}
                    LUA_TTABLE => {
                        // a cycle ends here too: its path has no end
                        if depth >= max_depth || lua_getmetatable(l, value) != 0 {
                            break false;
                        }
                        depth += 1;
                        if depth > deepest {
                            if lua_checkstack(l, 4) == 0 {
                                break false;
                            }
                            deepest = depth;
                        }
                        lua_pushnil(l);
                        value = 0; // nothing above the key yet
                    }
                    _ => break false,
                }
                if depth == 0 {
                    break true;
                }
                // pop the finished value, keep its key; leave each table that has no entry left
                if value != 0 {
                    lua_settop(l, -2);
                }
                while lua_next(l, slot(depth)) == 0 {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    lua_settop(l, -2);
                }
                if depth == 0 {
                    break true;
                }
                match lua_type(l, -2) {
                    LUA_TSTRING => {}
                    LUA_TNUMBER if lua_isinteger(l, -2) != 0 => {}
                    _ => break false,
                }
                value = -1;
            };
            lua_settop(l, base);
            plain
        };
        fn call(nargs: i32, nresults: i32) [self.check_call(nargs, nresults);] => |l| lua_callk(l, nargs, nresults, 0, None);
        /// Calls the function below its arguments, which are all that is above it, and leaves all it returns
        /// -> how many values the stack holds then.
        fn call_for_all(nargs: i32) -> i32 [self.check_call(nargs, 0);] => |l| {
            lua_callk(l, nargs, -1, 0, None); // LUA_MULTRET
            lua_gettop(l)
        };
        /// The steps of a search in the strings (or numbers) at 1 and 2, read where they are.
        fn search_steps(start: i64, search: crate::limits::Search) -> u64 [self.index(1); self.index(2);] => |l| {
            let text = |idx| {
                let mut len = 0usize;
                let p = lua_tolstring(l, idx, &mut len);
                if p.is_null() || len == 0 { &[][..] } else { std::slice::from_raw_parts(p.cast::<u8>(), len) }
            };
            crate::limits::steps(text(1), text(2), start, search)
        };
        fn pcall(nargs: i32, nresults: i32, errfunc: i32) -> i32 [self.check_call(nargs, nresults); if errfunc != 0 { self.slot(errfunc); assert_eq!(self.type_of(errfunc), LUA_TFUNCTION) };] => |l| lua_pcallk(l, nargs, nresults, errfunc, 0, None);
        fn error() -> i32 [self.need(1);] => |l| lua_error(l);
        fn get_metafield(obj: i32, key: &CStr) -> i32 [self.index(obj); self.room(1);] => |l| luaL_getmetafield(l, obj, key.as_ptr());
        fn tolstring_aux(idx: i32) -> Option<&'a CStr> [self.index(idx); self.room(1);] => |l| {
            let p = luaL_tolstring(l, idx, std::ptr::null_mut());
            if p.is_null() {
                None
            } else {
                Some(self.copy_str(CStr::from_ptr(p)))
            }
        };
        fn arg_error(arg: i32, msg: &CStr) -> i32 [assert!(arg > 0); self.index(arg);] => |l| luaL_argerror(l, arg, msg.as_ptr());
        fn check_bytes(arg: i32) -> &'a [u8] [assert!(arg > 0); self.index(arg);] => |l| {
            let mut len = 0usize;
            let p = luaL_checklstring(l, arg, &mut len);
            if len == 0 || p.is_null() {
                &[]
            } else {
                self.copy_bytes(std::slice::from_raw_parts(p.cast::<u8>(), len))
            }
        };
        fn check_cstr(arg: i32) -> &'a CStr [assert!(arg > 0); self.index(arg);] => |l| self.copy_str(CStr::from_ptr(luaL_checklstring(l, arg, std::ptr::null_mut())));
        fn check_integer(arg: i32) -> i64 [assert!(arg > 0); self.index(arg);] => |l| luaL_checkinteger(l, arg);
        fn check_type(arg: i32, t: i32) [assert!(arg > 0); self.index(arg); assert!((0..=LUA_TTHREAD).contains(&t));] => |l| luaL_checktype(l, arg, t);
        fn check_any(arg: i32) [assert!(arg > 0); self.index(arg);] => |l| luaL_checkany(l, arg);
        fn len_aux(idx: i32) -> i64 [self.index(idx); self.room(1);] => |l| luaL_len(l, idx);
        fn ref_registry() -> i32 [self.need(1); self.room(1);] => |l| luaL_ref(l, LUA_REGISTRYINDEX);
        fn unref_registry(r: i32) [self.room(1);] => |l| luaL_unref(l, LUA_REGISTRYINDEX, r);
        fn load_buffer_text(buff: &[u8], name: &CStr) -> i32 [self.room(1);] => |l| {
            luaL_loadbufferx(l, buff.as_ptr().cast(), buff.len(), name.as_ptr(), c"t".as_ptr())
        };
        fn traceback_self(msg: Option<&CStr>, level: i32) [self.room(1);] => |l| {
            luaL_traceback(l, l, msg.map_or(std::ptr::null(), CStr::as_ptr), level);
        };
        fn requiref(modname: &CStr, openf: Function, glb: bool) [self.room(1);] => |l| {
            luaL_requiref(l, modname.as_ptr(), openf.0, i32::from(glb));
        };
        fn error_msg(msg: &CStr) -> i32 [] => |l| luaL_error(l, c"%s".as_ptr(), msg.as_ptr());
        fn error_cstr(fmt: &CStr, s: &CStr) -> i32 [] => |l| { check_format(fmt, b"s"); luaL_error(l, fmt.as_ptr(), s.as_ptr()) };
        fn error_cstr2(fmt: &CStr, a: &CStr, b: &CStr) -> i32 [] => |l| { check_format(fmt, b"ss"); luaL_error(l, fmt.as_ptr(), a.as_ptr(), b.as_ptr()) };
        fn error_int(fmt: &CStr, v: i64) -> i32 [] => |l| { check_format(fmt, b"I"); luaL_error(l, fmt.as_ptr(), v) };
        fn error_char(fmt: &CStr, ch: u8) -> i32 [] => |l| { check_format(fmt, b"c"); luaL_error(l, fmt.as_ptr(), i32::from(ch)) };
    }

    #[inline(always)]
    pub fn pop(self, n: i32) {
        assert!(n >= 0);
        self.set_top(-n - 1)
    }

    #[inline(always)]
    pub fn is_nil(self, idx: i32) -> bool {
        self.type_of(idx) == LUA_TNIL
    }

    #[inline(always)]
    pub fn is_table(self, idx: i32) -> bool {
        self.type_of(idx) == LUA_TTABLE
    }

    #[inline(always)]
    pub fn str_eq(self, idx: i32, expected: &CStr) -> bool {
        self.to_cstr(idx) == Some(expected)
    }

    #[inline(always)]
    pub fn push_cfunction(self, f: Function) {
        self.push_cclosure(f, 0)
    }

    #[inline(always)]
    pub fn push_global_table(self) {
        self.raw_geti(LUA_REGISTRYINDEX, LUA_RIDX_GLOBALS);
    }

    #[inline(always)]
    pub fn new_table(self) {
        self.create_table(0, 0)
    }
}
