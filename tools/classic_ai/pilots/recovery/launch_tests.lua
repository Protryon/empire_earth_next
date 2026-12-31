-- Run from the repository root. Supply the overlay directory and
-- the minimum delay in milliseconds for each launch experiment.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local root = assert(arg[1]) .. "/"
local wait = assert(tonumber(arg[2]))
local S, E = dofile(root .. "spears.lua"), dofile(root .. "econ.lua")
local function upvalue(fn, wanted)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, wanted)
        if name == wanted then return value end
    end
end
local assign = upvalue(E.update, "assign_gatherers")
local boat_type = T.fishing_boat_class(ERA.stone)
local view, memory, dock, boat, second, tech, refuse, launches, returned
local function fresh()
    view = {time=10, era=ERA.stone, population=15, population_cap=200, boats=1}
    memory = {spears={}, t={personality={}}}
    dock = {id=9, x=22, y=37, built=true, producing=2000, queue=2}
    boat = {id=8, x=21, y=36, action="gather", target=25, category="boat"}
    second = {id=16, x=22, y=36, action="idle", category="boat"}
    tech, refuse, launches, returned = {id=2000}, false, 0, {}
    R.state(memory).lists.food = {boat.id}
end
ai = {get=dofile("tools/classic_ai/unit_columns.lua")}
function ai.unit(id)
    if dock and id == dock.id then return dock end
    if boat and id == boat.id then return boat end
    if second and id == second.id then return second end
end
function ai.units(q)
    if q.type == boat_type then return boat and {boat.id} or {} end
    assert(q.type == T.C.dock and q.built)
    return dock and {dock.id} or {}
end
function ai.explore(ids)
    assert(#ids == 1 and ids[1] == boat.id)
    launches = launches + 1
    if refuse then return "failed" end
    boat.action = "explore"
    return "ok"
end
function U.class_tech(_, name)
    assert(name == boat_type)
    return tech
end
function R.refresh_lists() return {boat.id, second.id} end
function R.find_fish() return {id=25} end
function R.send_to_gather(_, id, fish)
    assert(fish.id == 25)
    returned[id] = (returned[id] or 0) + 1
end
local function step(ms, reassign)
    view.time = ms
    R.begin_step(view)
    if reassign then
        assign(view, memory)
    else
        if S.clear_launch then
            S.clear_launch(view, memory.spears)
        else
            -- Historical overlays still combine launching and purchasing.
            S.boats(view, memory, function() return 0 end)
        end
    end
end

-- A paid boat still in production, a single active fisher and
-- population room must all persist between checks.
for _, change in ipairs({
    function() view.boats = 2 end,
    function() view.population = 198 end,
    function() boat = nil end,
    function() boat.action = "move" end,
    function() dock = nil end,
    function() boat.x = 15 end,
    function() tech = nil end,
    function() dock.producing = 2001 end,
    function() dock.producing = nil end,
}) do
    fresh()
    step(10)
    change()
    step(10 + wait)
    assert(launches == 0 and not memory.spears.launch)
end
for _, changed in ipairs({"dock", "boat"}) do
    fresh()
    step(10)
    if changed == "dock" then dock.id = 12 else boat.id = 4 end
    step(10 + wait)
    assert(launches == 0 and memory.spears.launch.since == 10 + wait)
end

fresh()
for t = 10, wait - 9990, 10000 do step(t) end
assert(launches == 0)
step(10 + wait)
assert(launches == 1 and boat.action == "explore")
view.boats = 2
R.add_gatherer(R.state(memory), second.id, "idle")
step(10 + wait + 14999, true)
assert(not returned[boat.id] and returned[second.id] == 1)
step(10 + wait + 15000, true)
assert(returned[boat.id] == 1)
view.boats, boat.action = 1, "gather"
step(10 + wait * 3)
step(10 + wait * 6)
assert(launches == 1, "never interrupt the same opening twice")

fresh()
refuse = true
step(10)
step(10 + wait)
assert(launches == 1 and memory.spears.launch.resume <= view.time)
boat.action = "idle"
step(10 + wait, true)
assert(returned[boat.id] == 1, "a refused departure must allow immediate assignment")
step(10 + wait * 3)
assert(launches == 1)
print("Checked the blocked launch, identity changes, single attempt and reassignment at " .. wait .. " ms")
