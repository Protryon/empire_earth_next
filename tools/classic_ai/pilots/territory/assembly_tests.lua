-- Run from the repository root with a staged copy of army.lua.
local root = "data/ai/classic_lua/"
for _, name in ipairs({"classic_lua.units", "classic_lua.ferry", "lib.navy", "lib.groups", "lib.tactics"}) do
    package.loaded[name] = {}
end
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local A = dofile(assert(arg[1]))
local function helper(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local stage = helper(helper(A.step, "pool_step"), "stage_pool")
local view = {town_x = 10, town_y = 10, epoch = 2, time = 70000, threat_strength = 0}
local memory = {militia = {}, t = {}}
local site = {id = 123, x = 30, y = 10, built = true}
local g = {task = "defend", units = {1, 2, 3, 4, 5, 6, 7, 8}}
local tower = {type = "b_guard_tower_copper", attack = 3}
local workers = {100, 101, 102, 103}
local land, connected, danger, enemy = true, true, false, false
ai = {}
function ai.units(q)
    if q.category == "building" then return {1} end
    return workers
end
function ai.unit(id)
    if id == 1 then return tower end
    return {id = id, action = "gather"}
end
function ai.reach() return connected end
function ai.tile() return {explored = true, continent = land and 1 or 0} end
function ai.seen() return enemy and {200} or {} end
function R.danger_at() return danger end
function R.drops() return {site} end
local function muster()
    R.begin_step(view)
    g.x, g.y, g.radius = 10, 10, 25
    local post = stage(view, memory, g, g.radius)
    if post then
        assert(post.id == site.id and post.workers == 4)
        assert(g.x == 20 and g.y == 10 and g.radius == 12)
    else
        assert(g.x == 10 and g.y == 10 and g.radius == 25)
    end
    return post
end
assert(muster())
view.epoch = 1
assert(not muster())
view.epoch = 2
memory.t.deathmatch = true
assert(not muster())
memory.t.deathmatch = false
view.threat_strength = 1
assert(not muster())
view.threat_strength = 0
memory.militia.home_evacuation = 10001
assert(not muster())
memory.militia.home_evacuation = 10000
assert(muster())
land = false
assert(not muster())
land, connected = true, false
assert(not muster())
connected, danger = true, true
assert(not muster())
danger, enemy = false, true
assert(not muster())
enemy, tower.attack = false, 0
assert(not muster())
tower.attack, workers[4] = 3, nil
assert(not muster())
workers[4], g.units[8] = 103, nil
assert(not muster())
g.units[8], site.x = 8, 37
assert(not muster())
print("Classic assembly tests passed")
