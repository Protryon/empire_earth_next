-- Run from the repository root. An optional argument selects an earlier build.lua.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local B = dofile(arg[1] or (root .. "build.lua"))
package.loaded["classic_lua.build"] = B
local P = require("classic_lua.purchasing")
local C = T.C
local view, memory, site, team, near, busy, deleted, refused

ai = {}
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys + 1] = k end
    table.sort(keys)
    return keys
end
function ai.units(filter)
    if filter.category == "citizen" then return team end
    if filter.type and filter.built == false and site then
        for _, kind in ipairs(filter.type) do
            if kind == site.type then return {site.id} end
        end
    end
    return {}
end
function ai.unit(id)
    if site and id == site.id then return site end
end
function ai.get(ids)
    local data = {target={}, stalled={}, action={}, x={}, y={}}
    for k, id in ipairs(ids) do
        data.target[k] = site and site.id
        data.x[k], data.y[k] = id <= near and 38 or 39, 74
        data.action[k] = id <= busy and "build" or "attack"
    end
    return data
end
function ai.delete(ids)
    assert(site and #ids == 1 and ids[1] == site.id)
    if refused then return "refused" end
    deleted, site = deleted + 1, nil
    return "ok"
end

local function start(kind)
    view = {time=5153543, epoch=3, era=ERA.bronze}
    memory = {t={epoch_count=ERA.space + 1}}
    site = {id=33556247, x=35, y=74, hp=1, type=kind or C.settlement, built=false}
    team, near, busy, deleted, refused = {1,2,3,4,5,6,7,8,9}, 8, 8, 0, false
end
local function step()
    R.begin_step(view)
    P.construct(view, memory)
    view.time = view.time + 3078
end
local function run(count)
    for _ = 1, count do step() end
end

-- The first qualifying check on 503 p2 is followed by 61.56 seconds
-- without progress. Other workers reporting the same target don't count.
for _, kind in ipairs({C.settlement, C.town_center}) do
    start(kind)
    run(20)
    assert(deleted == 0)
    step()
    assert(deleted == 1, "crew still tied to an unstarted drop site")
    assert(B.stalled_site(view, memory, kind, 35, 74))
    assert(not B.stalled_site(view, memory, kind, 38, 74))
    view.time = view.time + 600000
    assert(not B.stalled_site(view, memory, kind, 35, 74))
end

-- Progress, a distant crew, an unrelated order, a missing site or
-- losing the workforce breaks the timer, even for the same target ID.
for _, change in ipairs({"hp", "near", "busy", "site", "team", "pending", "built"}) do
    start()
    run(18)
    local old, workers = site, team
    if change == "hp" then site.hp = 2
    elseif change == "near" then near = 7
    elseif change == "busy" then busy = 7
    elseif change == "site" then site = nil
    elseif change == "team" then team = {}
    else site[change] = true end
    step()
    site, team, near, busy = old, workers, 8, 8
    site.hp, site.pending, site.built = 1, false, false
    run(4)
    assert(deleted == 0, change)
end

start(C.granary)
run(22)
assert(deleted == 0)
start()
refused = true
run(22)
assert(deleted == 0 and not B.stalled_site(view, memory, C.settlement, 35, 74))
print("Classic blocked drop site checks passed")
