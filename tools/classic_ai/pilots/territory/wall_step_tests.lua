-- Exercise the cost and location checks used by both wall searches.
local root = "data/ai/classic_lua/"
package.loaded["classic_lua.tune"] = dofile(root .. "tune.lua")
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local walls = dofile(assert(arg[1]))
local function helper(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local next_wall = helper(walls.update, "next_wall")
local affordable = helper(helper(next_wall, "plan_wall"), "line_cost_ok")
assert(helper(helper(next_wall, "run_near_gates"), "line_cost_ok") == affordable)

local view = {time = 0, epoch = 2, town_x = 10, town_y = 10}
local memory = {t = {}}
local budget = 5
package.loaded["classic_lua.units"] = {
    cost = function() return {} end,
    can_afford = function(_, _, _, n) return n <= budget end,
}
local tower = {x = 40, y = 10, type = "b_guard_tower_copper", attack = 8, range = 500}
local built = false
ai = {}
function ai.class() return {size = 1} end
function ai.unit() return tower end
function ai.units(filter)
    assert(filter.category == "building" and filter.built)
    return built and {17} or {}
end
function ai.wall_line() return {1, 2, 3, 4, 5} end
local function check(x)
    view.time = view.time + 1000
    R.begin_step(view)
    return affordable(view, memory, x, 8, x, 12)
end
assert(check(34) and not check(35))
built = true
assert(check(35) and check(45) and not check(46))
tower.attack = 0
assert(not check(35))
memory.t.deathmatch = true
assert(check(35))
memory.t.deathmatch, view.epoch = false, 3
assert(check(35))
budget = 4
assert(not check(34))
print("Classic Copper wall trial checks passed")
