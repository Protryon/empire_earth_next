-- Test recruitment through the normal request, accounting and production pass.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = dofile(arg[1] or "data/ai/classic_lua/units.lua")
package.loaded["classic_lua.units"] = U
local P = require("classic_lua.purchasing")
local C = T.C

local view = {time=7210010, epoch=3, era=ERA.bronze, population=100, population_cap=500,
              army_count=1, army_strength=10, threat_strength=11, boats=0}
local tech = {[C.citizen]={epoch=0, id=1074, producers={C.town_center}},
              spear={epoch=1, id=2024, producers={C.town_center}}}
local queues, threats, accepted, memory, queries
function U.class_tech(_, name) return tech[name] end
function P.can_afford() return true end
function U.cost() return {food=50} end
function U.ledger_cost() return {food=50} end
function P.wanted_citizens() return 100 end
function U.workers() return 6 end
function R.class_of(name)
    assert(name == C.town_center)
    return {size=4}
end
ai = {get=dofile("tools/classic_ai/unit_columns.lua")}
function ai.units(q)
    if q.type == C.town_center or q.category == "building" then
        local ids = {}
        for i=#queues,1,-1 do ids[#ids+1] = i end
        return ids
    end
    return {}
end
function ai.unit(id)
    local q = queues[id]
    return {type=C.town_center, x=id*25-2, y=8, id=id, built=true, queue=#q,
            producing=q[1], queued={table.unpack(q, 2)}}
end
function ai.seen(q)
    assert(q.armed and q.enemy and q.near[2] == 10 and q.near[3] == 8 and q.limit == 1)
    queries = queries + 1
    return threats[q.near[1] // 25] and {81} or {}
end
function ai.train(id, name, n)
    assert(n == 1)
    accepted[#accepted+1] = id
    table.insert(queues[id],tech[name].id)
    return "ok", nil, 1
end

local function run(n, expected, lengths, visible, warning, options)
    options = options or {}
    view.era = options.era or ERA.bronze
    R.begin_step(view)
    queues, threats, accepted, queries = {}, visible or {}, {}, 0
    memory = {t={epoch_count=ERA.space+1, personality={demand_split=not options.legacy},
                 deathmatch=options.deathmatch, island=options.island, planets=options.planets}}
    for id, length in ipairs(lengths) do
        queues[id] = {}
        for _=1,length do table.insert(queues[id],1074) end
    end
    if warning then
        R.state(memory).danger = {{x=warning*25, y=10, t=view.time}}
    end
    local name = options.name or C.citizen
    P.request_unit(view, memory, name, n)
    P.train_units(view, memory)
    assert(table.concat(accepted, ",") == expected, table.concat(accepted, ",") .. " expected " .. expected)
    assert(not U.is_requested(memory, name))
    for id, q in ipairs(queues) do assert(R.unit(id).queue == #q) end
    return queries
end

-- Only visible armed enemies change a choice. A warning may be stale.
run(1, "2", {0,0}, {true})
run(1, "1", {0,0}, nil, 1)
run(1, "1", {0,0}, {true,true})
assert(run(1, "1", {0,1}, {true}) == 0)
run(1, "3", {0,0,0}, {true,true})
assert(run(1, "1", {1,1}, {true}) == 0)
run(1, "1", {0}, {true})
-- A complete round, or a larger order, keeps its original order.
assert(run(3, "1,2,3", {0,0,0}, {true}) == 0)
assert(run(4, "1,2,3,1", {0,0,0}, {true}) == 0)
run(2, "4,3", {0,0,0,0}, {true,true})
run(2, "1,3", {0,0,0,1}, {true,true})
run(2, "1,2", {0,0,0,1}, {true,true,true})
run(2, "4,3", {1,0,0,0}, {false,true})
run(2, "2,1", {1,0,2}, {true,true})
-- Keep earlier openings, special games and military orders untouched.
assert(run(1, "1", {0,0}, {true}, nil, {era=ERA.copper}) == 0)
for _, flag in ipairs({"deathmatch", "island", "planets", "legacy"}) do
    assert(run(1, "1", {0,0}, {true}, nil, {[flag]=true}) == 0)
end
assert(run(1, "1", {0,0}, {true}, nil, {name="spear"}) == 0)
print("Classic hiring center checks passed")
