-- Exercise target selection through a real attack assignment.
package.path = "data/ai/?.lua;" .. package.path
local A = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local R = require("classic_lua.resource")
local function binding(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local assign = binding(binding(A.step, "update_groups"), "assign_task")
local regions = binding(assign, "target_regions")
local view = {time=4500000, enemies={{player=2, town_x=70, town_y=80}}}
local memory, recalled
ai = {
    time = function() return view.time end,
    memory = function(o) assert(o.player == 2) return recalled end,
    keys = function(t)
        local out = {}
        for k in pairs(t) do out[#out+1] = k end
        table.sort(out)
        return out
    end,
    class = function(name)
        return {domain=name == "dock" and "sea" or "land", category="building",
                influence=name == "town" and 200 or 1}
    end,
}
local function setup(...)
    recalled = {...}
    memory = {army={files={}}, t={}}
    R.begin_step(view)
    R.bind_classes(memory)
end
local function site(id, name, x, y)
    return {id=id, type=name, x=x, y=y, building=true}
end
local function goal(x, y, opts)
    local g = {id=20, mission=2, units={1,2,3}, enemy=2, task="defend", state="forming"}
    for k,v in pairs(opts or {}) do g[k]=v end
    assign(view, memory, g)
    assert(g.task == "attack" and g.x == x and g.y == y, "wrong target "..g.x..","..g.y)
end

local wall = site(1,"b_wall_copper",45,81)
local gate = site(2,"b_gate_copper",45,77)
local town = site(3,"town",53,82)
local mill = site(4,"mill",91,90)
setup(wall, gate, town)
goal(53,82) -- the wall would win the lowest-ID tie within the town's region
local targets = regions(memory,2,true)
assert(#targets == 1 and targets[1].score == 202)
assert(#regions(memory,2) == 2) -- other consumers still see the fortifications
goal(45,81,{goto_x=45, goto_y=81})
setup(gate, site(7,"dock",65,70))
goal(45,77) -- no other land building is known
setup(wall,town,mill)
goal(91,90) -- retain the normal preference for the weaker known region
goal(53,82,{last_x=91, last_y=90})
setup(gate)
goal(45,77)
recalled = {gate, town}
view.time = view.time + 30000
goal(53,82)
-- Old saves lack the new flag. Keep the cached entry until the next scan.
setup(wall,town)
memory.army.files[2] = {next=view.time+1, military=0, gatherers=0,
    buildings={{x=45,y=81,id=1,influence=1}}}
goal(45,81)
view.time = view.time+1
goal(53,82)
print("Classic territory destination checks passed")
