-- Run from the repository root. Compare the same paid jobs on maps
-- with different population limits and spare room for the army.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local memory = {spears={}, army={}, t={epoch_count=15, behavior={citizen_percentage_k=450},
    personality={demand_split=true, max_citizen_share_k=700}}}
local view = {time=1000, population_cap=360, population=360, era=ERA.copper, boats=12}
local jobs = 210
function R.land_jobs() return jobs, 0, 0, 0 end
local function want(n)
    R.begin_step(view)
    assert(P.wanted_citizens(view, memory) == n)
end
want(216)
view.era = ERA.stone
want(162)
view.era = ERA.dark
want(216)
jobs = 40
want(64) -- Jobs, boats and twelve residents for nearby construction and repairs.
view.boats = 0
want(52)
jobs, view.boats = 210, 12
memory.t.personality.max_citizen_share_k = 500
want(180)
memory.t.personality.max_citizen_share_k = 0
want(162)
memory.t.personality.max_citizen_share_k = 700
memory.spears = nil
want(162)
memory.spears = {}
view.population_cap = 540
want(234)
view.population_cap = 360

local land, retired = 204, 0
local function roster(n, start)
    local ids = {}
    for i = 1, n do ids[i] = start + i end
    return ids
end
ai = {
    units=function(q)
        if q.category == "boat" then return roster(view.boats, 1000) end
        assert(q.category == "citizen")
        return roster(land, 0)
    end,
    get=dofile("tools/classic_ai/unit_columns.lua"),
    unit=function(id) return {id=id, action="idle"} end,
    delete=function(ids) retired = retired + #ids return "ok" end,
}
local function retire(n)
    view.time = view.time + 30000
    R.begin_step(view)
    P.population(view, memory)
    assert(retired == n)
end
retire(0) -- Do not immediately delete workers hired at the higher ceiling.
land = 205
view.population = 359
retire(0)
view.population = 360
retire(1)
view.population, view.population_cap = 361, 361
retire(1) -- Round the retirement threshold up.
print("Classic growth, job and military population checks passed")
