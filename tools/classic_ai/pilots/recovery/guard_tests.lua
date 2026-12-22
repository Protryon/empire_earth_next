-- From the repository root, supply the latefour overlay. Use live group ownership code.
local root = "data/ai/"
local T = dofile(root .. "classic_lua/tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "classic_lua/resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(root .. "classic_lua/units.lua")
package.loaded["classic_lua.units"] = U
for _, name in ipairs({"lib.units", "lib.navy", "lib.tactics", "classic_lua.ferry"}) do
    package.loaded[name] = {}
end
local G = dofile(root .. "lib/groups.lua")
package.loaded["lib.groups"] = G
local army = dofile(assert(arg[1], "pass the path to the latefour overlay army.lua"))

local function upvalue(fn, name, replace)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then
            if replace then debug.setupvalue(fn, i, replace) end
            return value
        end
    end
end
local update = upvalue(army.step, "update_groups")
local sent, taken, released, now
-- Skip target selection. Capture the roster at the moment it leaves.
upvalue(update, "assign_task", function(_, _, g) sent = table.concat(g.units, ",") end)

ai = {}
function ai.time() return now end
function ai.keys(t)
    local keys = {}
    for id in pairs(t) do keys[#keys + 1] = id end
    table.sort(keys)
    return keys
end
function ai.take(ids) taken = table.concat(ids, ",") end
function ai.release(ids) released = table.concat(ids, ",") end
function ai.move(ids) assert(table.concat(ids, ",") == taken) end
function ai.stop() error("the watch keeps its last orders on expiry") end

local function check(count, cover, expect, opts)
    opts = opts or {}
    sent, taken, released, now = nil, nil, nil, 600000
    local view = {time=now, town_x=32, town_y=24, epoch=opts.epoch or 2}
    local memory = {t={deathmatch=opts.deathmatch}, civ={advancing=not opts.paid}, army={}}
    local g = {id=1, role="army", phase="gather", phase_t=now, deadline=now + (opts.left or 0),
               kind=opts.kind or 0, mission=opts.mission or 2, sea=opts.sea, air=false,
               goto_x=opts.goto_x, wonder_id=opts.wonder, units={}, aims={}, lost=0}
    memory.army.groups, memory.army.group_next = {[1]=g}, 2
    local soldiers, nearby = {}, {}
    for id = 1, count + cover + 2 do
        soldiers[id] = {id=id, x=32, y=24, attack=10, hp=50}
        if id <= count then
            -- Roster order is the reverse of distance order.
            table.insert(g.units, 1, id)
            g.aims[id] = 23
        end
        if id > count or id <= (opts.near or count) then nearby[#nearby + 1] = id end
    end
    soldiers[count + cover + 1].inside = 60
    soldiers[count + cover + 2].attack = 0
    function ai.unit(id) return soldiers[id] end
    function ai.units(q)
        assert(q.category == "soldier" and table.concat(q.near, ",") == "32,24,18")
        return nearby
    end
    function U.reserve_share()
        if opts.no_cost then return 1000, nil end
        return opts.share or 1000, {food=400}
    end
    R.begin_step(view)
    update(view, memory)
    local remaining = {}
    for i = count, expect + 1, -1 do remaining[#remaining + 1] = i end
    assert(sent == table.concat(remaining, ",") and g.phase == "task")
    local watch = G.get(memory.army, 2)
    if expect == 0 then
        assert(not watch and not taken)
        return
    end
    assert(watch.role == "watch" and watch.task == "defend" and watch.radius == 12)
    assert(watch.x == view.town_x and watch.y == view.town_y)
    assert(#watch.units == expect and taken == table.concat(watch.units, ","))
    for i = 1, expect do assert(watch.units[i] == i and not g.aims[i]) end
    assert(watch.until_ms == now + 180000)
    memory.army.groups[1] = nil
    view.time = watch.until_ms - 1
    update(view, memory)
    assert(G.get(memory.army, 2) == watch and not released)
    view.time = watch.until_ms
    update(view, memory)
    assert(not G.get(memory.army, 2) and released == taken)
end

check(10, 0, 4)
check(10, 3, 1, {left=-30000})
check(10, 0, 2, {near=2})
check(5, 0, 2)
check(4, 0, 1)
check(3, 0, 0)
check(12, 0, 0)
check(10, 4, 0)
for _, opts in ipairs({{left=1}, {paid=true}, {no_cost=true}, {share=999}, {epoch=1},
        {deathmatch=true}, {kind=1}, {mission=1}, {sea=true}, {goto_x=0}, {wonder=4}, {near=0}}) do
    check(10, 0, 0, opts)
end
print("Classic home guard checks passed")
