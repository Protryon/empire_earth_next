//! Exercise the real Lua wood finder without changing the engine's gathering or storage rules.
#[test]
fn ageofai_can_bootstrap_remote_wood_without_changing_other_ais() {
    let vm = ee_lua::Vm::new((), 8 * 1024 * 1024, 1);
    let lua = vm.context();
    lua.requiref(c"_G", ee_lua::Function::BASE, true);
    lua.pop(1);
    lua.requiref(c"table", ee_lua::Function::TABLE, true);
    lua.pop(1);
    let source = include_str!("../../../data/ai/lib/verbs.lua");
    let start = source.find("local function wood_target(view, unit)").expect("production wood finder");
    let end = source[start..].find("local function own_docks()").expect("next helper") + start;
    let finder = &source[start..end];
    let script = format!(
        r#"
        local M={{REMOTE_WOOD=false}}
        local stores={{{{id=1,x=0,y=0,half=1}}}}
        local trees={{[7]={{id=7,x=8,y=0}},[8]={{id=8,x=20,y=0}}}}
        local near_tree=false
        local near_home=false
        local ai={{resources=function(o) if o.near[3]==60 then return {{7}} end;return near_tree and {{8}} or {{}} end}}
        local function memo(_,fn) return fn() end
        local function town(_) return 0,0 end
        local function U(id) return trees[id] end
        local function drop_ready(...) return near_home end
        local function drops(...) return stores end
        local function d2(ax,ay,bx,by) return (ax-bx)^2+(ay-by)^2 end
        local function reaches(u,_) return u.reachable end
        local DROP_REACH,WOOD_SLACK=3,2
        {finder}
        assert(wood_target({{}},nil)==nil,"legacy nearby-only policy must remain the default")
        M.REMOTE_WOOD=true
        assert(wood_target({{}},nil)==trees[7],"Age of AI must accept the explored tree eight tiles from its store")
        assert(wood_target({{}},{{reachable=true}})==trees[7],"reachable citizen can gather")
        assert(wood_target({{}},{{reachable=false}})==nil,"keep per-citizen reachability")
        near_tree=true
        assert(wood_target({{}},nil)==trees[8],"prefer an existing short-haul forest before remote fallback")
        near_tree=false;near_home=true
        assert(wood_target({{}},nil)==trees[7],"keep the already served nearest forest")
        near_home=false;stores={{}}
        assert(wood_target({{}},nil)==nil,"remote fallback still needs a finished store")
        stores={{{{id=1,x=0,y=0,half=1}}}};trees[7]=nil
        assert(wood_target({{}},nil)==nil,"no valid explored tree cannot be gathered")
    "#
    );
    assert_eq!(lua.load_buffer_text(script.as_bytes(), c"remote-wood-regression"), ee_lua::LUA_OK);
    let code = lua.pcall(0, 0, 0);
    assert_eq!(
        code,
        ee_lua::LUA_OK,
        "{}",
        if code == ee_lua::LUA_OK {
            String::new()
        } else {
            String::from_utf8_lossy(lua.to_bytes(-1).unwrap_or_default()).into_owned()
        }
    );
}
