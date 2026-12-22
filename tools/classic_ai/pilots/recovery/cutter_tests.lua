-- Run from the repository root. Pass the candidate econ.lua.
local root = "data/ai/classic_lua/"
local zones = arg[2] == "zonewood" or arg[2] == "homewood"
local nearby = arg[2] == "sidewood" or arg[2] == "firstwood" or arg[2] == "zonemark" or zones
local function module(name)
    local value = dofile(root .. name .. ".lua")
    package.loaded["classic_lua." .. name] = value
    return value
end
module("tune")
local R
if arg[2] == "firstwood" then
    R = dofile(assert(arg[3]))
    package.loaded["classic_lua.resource"] = R
else
    R = module("resource")
end
module("units")
package.loaded["classic_lua.ferry"] = {busy=function() return false end, due=function() return false end}
local E = dofile(assert(arg[1]))
local function helper(parent, name)
    for i=1,math.huge do
        local key, fn = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return fn end
    end
end
local assign = helper(E.update, "assign_gatherers")
local fallback = helper(assign, "assign_idle_gatherers")
local view, memory, counts, requests, visible, blocked, scans, refusal
local trees = {}
for id=101,105 do trees[id] = {id=id, kind="wood", x=id-90, y=12} end
ai = {
    gatherers=function() return counts end,
    gather=function(ids, target)
        requests[#requests+1] = target
        if refusal == ids[1] then return "failed" end
        return "ok"
    end,
    units=function(q) return q.category == "citizen" and {1,2,3,4} or {} end,
    get=function()
        return {action={"idle","idle","idle","idle"}, target={}, category={}, inside={}, waiting={},
            gathers={}, x={1,2,3,4}, y={8,8,8,8}}
    end,
    unit=function(id) return trees[id] end,
    resources=function(q)
        assert(q.kind == "wood" and q.limit == 12)
        if q.near[3] == 60 then return {101} end
        if nearby then
            assert(q.near[1] == 5 and q.near[2] == 9 and q.near[3] == 6)
            scans = scans + 1
            return {102,103,104,105}
        end
        assert(q.near[1] == 11 and q.near[2] == 12 and q.near[3] == 4)
        scans = scans + 1
        return {101,102,103,104,105}
    end,
    seen=function(q)
        assert(q.armed and q.enemy and q.near[3] == 8 and q.limit == 1)
        return visible[q.near[1]] and {901} or {}
    end,
    reach=function(x, y, tx, ty) return blocked[tx] ~= true and blocked[tx] ~= x end,
}
local function prepare()
    view = {time=100000, epoch=2, town_x=9, town_y=11}
    memory = {t={personality={demand_split=true, moves_per_cycle=0}, behavior={mining_limit=6}}}
    R.begin_step(view)
    R.state(memory).wanted.wood = 4
    counts, requests, visible, blocked, scans, refusal = {[101]=5, [102]=5}, {}, {}, {}, 0, nil
end
local function check(expected, searches)
    assign(view, memory)
    assert(table.concat(requests, ",") == expected, table.concat(requests, ","))
    assert(scans == searches)
end
if nearby then
    local function village()
        prepare()
        trees[101].x, trees[101].y = 35, 8
        for id=102,105 do trees[id].x, trees[id].y = id-96, 10 end
        memory.rm.danger = {{x=21, y=8, t=98000}}
        R.drops = function(food)
            assert(not food)
            return {{id=4, x=2, y=8, built=false}, {id=5, x=5, y=9, built=true}}
        end
    end
    local original = "101,101,101,101"
    village()
    if arg[2] == "zonemark" then
        check(original, 1)
        print("Classic wood observer checks passed")
        return
    end
    check("102,103,103,103", 1)
    if arg[2] == "homewood" then
        village()
        view.town_x, view.town_y = 17, 9
        check("102,103,103,103", 1)
        village()
        view.town_x, view.town_y = 18, 9
        check(original, 0)
        village()
        -- The drop is at home but the two trees with room are outside.
        view.town_x, view.town_y = 0, 19
        counts[102], counts[103] = 6, 6
        check(original, 1)
    end
    if arg[2] == "firstwood" then
        village()
        R.add_idle(memory.rm, 1)
        R.add_gatherer(memory.rm, 2, "gold")
        check("101,102,103,101", 1)
        village()
        R.refresh_lists(memory)
        check(original, 0)
    elseif zones then
        village()
        memory.rm.danger = {{x=21, y=13, t=99000, flee_radius2=16}}
        check(original, 0)
        village()
        memory.rm.danger = {{x=21, y=12, t=70000, flee_radius2=16}}
        check("102,103,103,103", 1)
        village()
        memory.rm.danger = {{x=21, y=12, t=69999}}
        check(original, 0)
    end
    village()
    blocked[6], visible[7] = 1, true
    check("104,102,104,104", 1)
    village()
    visible[1], visible[2] = true, true
    check("101,101,102,103", 1)
    village()
    visible[5] = true
    check(original, 0)
    village()
    memory.rm.danger = {{x=35, y=8, t=99000}}
    fallback(view, memory, {{id=3, x=3, y=8, new=true}, {id=4, x=4, y=8, new=true}})
    assert(table.concat(requests, ",") == "102,103" and scans == 1)
    village()
    visible[6], blocked[7], counts[104], counts[105] = true, true, 6, 6
    check(original, 1)
    for _, point in ipairs({{x=21, y=17}, {x=46, y=8}, {x=4, y=8}, {x=-9, y=8}}) do
        village()
        point.t = 99000
        memory.rm.danger = {point}
        check(original, 0)
    end
    village()
    trees[101].x, memory.rm.danger = 13, {{x=20, y=8, t=99000}}
    check(original, 0)
    village()
    view.epoch = 1
    check(original, 0)
    for _, key in ipairs({"deathmatch","island","planets"}) do
        village()
        memory.t[key] = true
        check(original, 0)
    end
    village()
    memory.rm.danger = nil
    check(original, 0)
    print("Classic local timber checks passed")
    return
end
prepare()
check("101,102,103,103", 1)
assert(counts[101] == 6 and counts[102] == 6 and counts[103] == 2)
prepare()
refusal = 2
check("101,102,102,103", 1)
assert(counts[102] == 6 and #memory.rm.lists.wood == 3)
prepare()
-- Share the search, but check access again from each worker's tile.
counts[101], blocked[12] = 6, 1
check("103,102,103,103", 1)
prepare()
memory.t.behavior.mining_limit = 4
check("103,103,103,103", 1)
prepare()
-- Consider enemy visibility, reachability, prior tower hits and danger
-- separately. Keep the ordinary order when no alternative qualifies.
visible[12], blocked[13] = true, true
memory.worker_towers = {{x=14, y=12, radius=0, until_ms=110000}}
memory.rm.danger = {{x=25, y=12, t=98000}}
check("101,101,101,101", 1)
prepare()
counts[101] = 6
fallback(view, memory, {{id=3, x=3, y=8}, {id=4, x=4, y=8}})
assert(table.concat(requests, ",") == "102,103" and scans == 1)
prepare()
view.epoch = 1
check("101,101,101,101", 0)
for _, key in ipairs({"deathmatch","island","planets"}) do
    prepare()
    memory.t[key] = true
    check("101,101,101,101", 0)
end
prepare()
memory.t.personality.demand_split = false
check("101,101,101,101", 0)
print("Classic wood assignment checks passed")
