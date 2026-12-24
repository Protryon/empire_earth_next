-- Test guard assignment in the shipping Classic army or in a candidate overlay.
package.path = "data/ai/?.lua;" .. package.path
local A = dofile(arg[1] or "data/ai/classic_lua/army.lua")

local function get(fn, name)
    for i = 1, math.huge do
        local n, v = debug.getupvalue(fn, i)
        assert(n, name)
        if n == name then return v end
    end
end
local update = get(A.step, "update_groups")
local assign = get(update, "assign_task")
local guard = get(assign, "guard_town")
assert(get(get(assign, "defence_task"), "guard_town") == guard)
local town = {l=51, r=103, t=31, b=69, cx=77, cy=50, id=944}

local function run(sample, goal, centre, fallback)
    local calls, tiles, units = 0, 0, 0
    ai = {
        random=function(low, high)
            calls = calls+1
            if calls == 1 then assert(low == town.l and high == town.r)
            else assert(calls == 2 and low == town.t and high == town.b) end
            return sample[calls]
        end,
        tile=function(x, y)
            tiles = tiles+1
            if x == 101 and y == 33 then return nil end
            if x == town.cx and y == town.cy and not centre then return nil end
            return {explored=false}
        end,
        time=function() return 100 end,
        unit=function(id)
            assert(id == town.id)
            units = units+1
            return {x=76, y=57}
        end,
    }
    local g = {id=40, mission=3, state="arrived", way_t=20, aims={[1]=8}, units={1,2}}
    guard(g, town)
    assert(g.x == goal[1] and g.y == goal[2] and calls == 2)
    assert(g.task == "defend" and g.radius == 12 and g.target == 0)
    assert(g.state == "moving" and g.state_t == 100 and g.way_t == 0)
    assert(g.mission == 3 and #g.units == 2 and not next(g.aims))
    assert(tiles == (sample[1] == goal[1] and 1 or 2))
    assert(units == (fallback and 1 or 0))
end
run({89,46}, {89,46}, true)
run({101,33}, {77,50}, true)
run({101,33}, {76,57}, false, true)
print("town guard destination checks passed")
