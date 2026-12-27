-- Follow an actual Classic repair through the building pass and the death callback.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local CIV = require("classic_lua.civ")
local MIL = require("classic_lua.militia")
local P = require("classic_lua.purchasing")

local function helper(fn, key)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(fn, i)
        assert(k, key)
        if k == key then return v end
    end
end
local repair = helper(P.upkeep, "repair_buildings")
local builders = helper(P.construct, "assign_builders")
local start = helper(P.construct, "start_building")
local view, memory, worker, site, sent, attempts, allowed
ai = {
    unit=function(id)
        if id == site.id then return site end
        if worker and id == worker.id then return worker end
    end,
    units=function(q)
        if q.category == "building" then return {site.id} end
        if q.category == "citizen" then return {worker.id} end
        return {}
    end,
    keys=function(t)
        local keys = {}
        for key in pairs(t) do keys[#keys + 1] = key end
        table.sort(keys)
        return keys
    end,
    memory=function() return {} end,
    reach=function() return true end,
    gatherers=function() return {} end,
    gather=function() return "ok", "none", 1 end,
    repair=function(ids, target)
        assert(target == site.id)
        attempts = attempts + 1
        if not allowed then return "refused", "target", 0 end
        sent = sent + 1
        return "ok", "none", #ids
    end,
}

local function step(ms)
    view.time = ms
    R.begin_step(view)
end
local function reset()
    view = {epoch=3, era=ERA.bronze}
    memory = {t={personality={}}, cp={era=ERA.bronze}}
    worker = {id=25, x=42, y=59, action="idle", category="citizen"}
    site = {id=90, x=43, y=46, hp=1, hp_max=350, type=C.granary}
    attempts, sent, allowed = 0, 0, true
    step(1000)
end
local function dispatch()
    P.send_crew(nil, memory, {worker.id}, ai.repair, site.id)
end
local function sample(x, y, ms, action)
    worker.x, worker.y, worker.action = x, y, action or "move"
    step(ms or 4000)
    R.check_field_trips(memory, view.time)
end
local function lose(kind, killer, ms)
    local id = worker.id
    worker = nil
    step(ms or 8000)
    MIL.on_events(memory, {{kind=kind, unit=id, type="citizen", killer=killer}}, view.time)
end

-- A worker sent to (43,46) from (42,59) walked as far as (75,73)
-- around the obstacle on 2851. The first shot killed the worker.
reset()
repair(view, memory)
assert(sent == 1 and memory.field_trips[25].site == site.id)
R.check_field_trips(memory, view.time)
sample(75, 73)
assert(memory.field_trips[25].detour)
lose("died", 64)
assert(#memory.field_delays == 1)
worker = {id=31, x=39, y=74, action="idle"}
step(8100)
local saved, logs = print, {}
print = function(line) logs[#logs+1] = line end
repair(view, memory)
assert(attempts == 1)
site.id, site.type, site.x, site.y = 91, C.farm, 45, 48
function B.available_citizens_now() return {worker} end
function B.find_builder() return worker end
function B.find_site() return site.x, site.y, site.id end
builders(view, memory)
assert(not start(view, memory, {class=C.farm, x=0, y=0}, 1))
assert(attempts == 1 and #B.available_citizens() == 1)
print = saved
assert(#logs == 1 and logs[1]:find("lost=25 until=908000", 1, true))

-- A local helper can still build. Ordinary repairs, other buildings
-- and a second cluster five tiles away remain eligible.
assert(R.field_trip_clear(memory, {x=45, y=56}, site))
assert(R.field_trip_clear(memory, worker, {type=C.farm, hp=1, x=48, y=46}))
assert(R.field_trip_clear(memory, worker, {type=C.farm, hp=2, x=43, y=46}))
assert(R.field_trip_clear(memory, worker, {type=C.farm, hp=1, built=true, x=43, y=46}))
assert(R.field_trip_clear(memory, worker, {type=C.barracks, hp=1, x=43, y=46}))
assert(not R.field_trip_clear(memory, worker, {type=C.robotic_farm, hp=1, x=47, y=46}))
step(907999)
assert(not R.field_trip_clear(memory, worker, site))
step(908000)
assert(R.field_trip_clear(memory, worker, site))
R.check_field_trips(memory, view.time)
assert(not memory.field_delays and not memory.field_trips)
builders(view, memory)
assert(sent == 2)

for _, case in ipairs({"near", "started", "pending", "built", "war", "stone", "deathmatch", "refused", "partial"}) do
    reset()
    if case == "near" then worker.x, worker.y = 43, 54 end
    if case == "started" then site.hp = 2 end
    if case == "pending" then site.pending = true end
    if case == "built" then site.built = true end
    if case == "war" then site.type = C.barracks end
    if case == "stone" then memory.cp.era = ERA.stone end
    if case == "deathmatch" then memory.t.deathmatch = true end
    if case == "refused" then allowed = false end
    if case == "partial" then
        P.send_crew(nil, memory, {25, 26}, function() return "ok", "none", 1 end)
    else
        dispatch()
    end
    assert(not memory.field_trips, case)
end

for _, case in ipairs({"straight", "back", "busy", "old", "late", "swapped", "converted",
                       "no_killer", "gather", "retasked", "progress", "destroyed"}) do
    reset()
    site.type = C.robotic_farm
    dispatch()
    sample(75, 73)
    if case == "straight" then sample(43, 55, 7000) end
    if case == "back" then sample(43, 65, 7000) end
    if case == "busy" then sample(75, 73, 7000, "gather") end
    if case == "old" then sample(75, 73, 121001) end
    if case == "gather" then assert(R.send_to_gather(memory, worker.id, {id=4, kind="wood"})) end
    if case == "retasked" then P.send_crew(nil, memory, {25}, function() return "ok", "none", 1 end) end
    if case == "progress" then site.hp = 2 end
    if case == "destroyed" then site.id = 93 end
    local kind = (case == "swapped" or case == "converted") and case or "died"
    lose(kind, case ~= "no_killer" and 64 or nil, case == "late" and 121001 or math.max(view.time, 8000))
    assert(not memory.field_delays, case)
end
print("Classic detour and field replacement checks passed")
