//! Run Classic's far resource search (data/ai/classic_lua/resource.lua) in the game's Lua VM: a seat whose only known
//! food is unsafe looks farther out, ring by ring, before its citizens are given to the wood.
#[test]
fn classic_looks_farther_for_safe_food_and_minerals() {
    let vm = ee_lua::Vm::new((), 16 * 1024 * 1024, 1);
    let lua = vm.context();
    for (name, f) in [
        (c"_G", ee_lua::Function::BASE),
        (c"table", ee_lua::Function::TABLE),
        (c"string", ee_lua::Function::STRING),
        (c"math", ee_lua::Function::MATH),
    ] {
        lua.requiref(name, f, true);
        lua.pop(1);
    }
    let tune = include_str!("../../../data/ai/classic_lua/tune.lua");
    let resource = include_str!("../../../data/ai/classic_lua/resource.lua");
    assert!(!tune.contains("]=====]") && !resource.contains("]=====]"));
    let script = format!(
        r#"
        local sources = {{["classic_lua.tune"] = [=====[{tune}]=====], ["classic_lua.resource"] = [=====[{resource}]=====]}}
        local loaded = {{}}
        function require(key)
            if loaded[key] == nil then loaded[key] = assert(load(sources[key], "=" .. key))() end
            return loaded[key]
        end
        local records, known, enemy = {{}}, {{}}, {{}}
        local classes = {{deer = {{family = 0x11, attack = 0}}, boar = {{family = 0x11, attack = 4}}}}
        ai = {{}}
        function ai.class(name) return classes[name] or {{}} end
        function ai.unit(id) return records[id] end
        function ai.reach() return true end
        function ai.gatherers() return {{}} end
        local function d2(ax, ay, bx, by) return (ax - bx) ^ 2 + (ay - by) ^ 2 end
        function ai.resources(q)
            local out = {{}}
            for _, id in ipairs(known) do
                local u = records[id]
                if u.kind == q.kind and d2(u.x, u.y, q.near[1], q.near[2]) <= q.near[3] ^ 2 then out[#out + 1] = id end
            end
            table.sort(out, function(a, b)
                return d2(records[a].x, records[a].y, q.near[1], q.near[2]) < d2(records[b].x, records[b].y, q.near[1], q.near[2])
            end)
            return out
        end
        local T = require("classic_lua.tune")
        local R = require("classic_lua.resource")
        local C = T.C
        function R.enemy_near(x, y) return enemy[x .. "," .. y] == true end
        local function place(id, kind, type, x, y)
            records[id] = {{id = id, kind = kind, type = type, x = x, y = y, amount = 300}}
            known[#known + 1] = id
        end
        local view = {{time = 60000, epoch = 0, town_x = 20, town_y = 20}}
        local m = {{cp = {{}}, t = {{personality = {{}}, behavior = {{drop_off_distance = 6, mining_limit = 6}}}}}}
        local function far(kind)
            R.begin_step(view)
            local u = R.find_far_target(view, m, kind, records[1])
            return u and u.id
        end
        -- the home patch is watched by an enemy; game that fights back and fish do not count
        place(1, "food", C.forage_bush, 26, 20)
        enemy["26,20"] = true
        place(2, "food", "boar", 30, 20)
        place(3, "food", C.fish, 22, 24)
        place(4, "food", C.forage_bush, 20, 75)
        assert(far("food") == nil, "nothing safe within the first radius")
        assert(R.state(m).far.food == R.FAR_START + R.FAR_STEP, "the radius grows after an empty pass")
        assert(far("food") == nil)
        assert(far("food") == 4, "the far patch is found once the radius reaches it")
        place(5, "food", "deer", 20, 30)
        assert(far("food") == 5, "the nearest safe source comes first")
        R.far_reset(m, "food")
        assert(R.state(m).far.food == nil)
        enemy["26,20"] = nil
        assert(far("food") == 1, "a home patch that is safe again is the nearest")
        place(6, "stone", "mine", 20, 100)
        for _ = 1, 4 do assert(far("stone") == nil) end
        assert(far("stone") == 6, "minerals use the same search")
        view.town_x = -1
        assert(far("food") == nil, "no town, no search")
    "#
    );
    assert_eq!(lua.load_buffer_text(script.as_bytes(), c"classic-far-resources"), ee_lua::LUA_OK);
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
