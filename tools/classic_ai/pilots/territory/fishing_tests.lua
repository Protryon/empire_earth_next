-- Pass the policy and its extracted classic_lua directory.
local policy, dir = assert(arg[1]), assert(arg[2]) .. "/"
assert(policy == "coast_orders" or policy == "fish_slots" or policy == "clear_dock")
local T = dofile(dir .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(dir .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local E = dofile(dir .. "econ.lua")
local visited = {}
local function find(fn)
    if visited[fn] then return end
    visited[fn] = true
    for i = 1, math.huge do
        local name, v = debug.getupvalue(fn, i)
        if not name then return end
        if name == "request_boats" then return v end
        if type(v) == "function" then
            local found = find(v)
            if found then return found end
        end
    end
end
local request = assert(find(E.update))
local view = {epoch=2, town_x=50, town_y=50}
local memory = {t={personality={coast_fishing=true}}}
local data = {
    [1]={x=65,y=50,amount=1000}, [2]={x=50,y=72,amount=1000},
    [3]={x=30,y=50}, [4]={x=40,y=50}
}
local docks, fleet, danger, made = {3}, {9,10}, {}
R.state(memory).fish = {1,2}
ai = {}
function ai.class(t) return {category=t} end
function ai.unit(id) return data[id] end
function ai.units(t)
    if t.type == T.C.dock then return docks end
    assert(t.type == T.fishing_boat_class(view.epoch))
    return fleet
end
function ai.memory(q)
    assert(q.armed and q.enemy)
    return danger
end
package.loaded["classic_lua.ferry"] = {water_map=function() return false end}
package.loaded["classic_lua.units"] = {
    state=function() return {waiting={}} end,
    in_production=function() return false end,
    is_requested=function() return false end,
    request=function(v, m, name, n)
        assert(v == view and m == memory and name == T.fishing_boat_class(v.epoch) and n == 1)
        made = made + 1
    end
}
local function check(expected)
    R.begin_step(view)
    made = 0
    request(view, memory)
    assert(made == (expected and 1 or 0))
    assert(E.coast_boats_wanted(view, memory) == 4)  -- Other demand calculations stay unchanged.
end
check(true)
danger = {{type="ship",x=75,y=50}}
check(policy ~= "fish_slots")  -- Two boats already cover the remaining fish.
fleet = {9}
check(true)
danger[2] = {type="ship",x=50,y=72}
check(policy ~= "fish_slots")
danger = {{type="ship",x=23,y=50}}
check(policy ~= "clear_dock")
docks = {3,4}
check(true)
danger = {{type="soldier",x=30,y=50}, {type="ship",x=76,y=50}}
check(true)
danger = {{type="ship",x=65,y=50}, {type="ship",x=50,y=72}, {type="ship",x=33,y=50}}
view.epoch = 1
check(true)
view.epoch, memory.t.deathmatch = 2, true
check(true)
print("Classic fishing checks passed for " .. policy)
