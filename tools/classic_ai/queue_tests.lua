-- Run from the repository root. Optional argument selects an earlier units.lua.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(arg[1] or (root .. "units.lua"))
package.loaded["classic_lua.units"] = U
local opening = dofile(root .. "spears.lua")
local P = require("classic_lua.purchasing")

local view = {time=4629257, epoch=2, era=ERA.copper, population=100, population_cap=500, boats=0}
local tech = {
    spear={epoch=1, id=2024, producers={"barracks"}},
    samson={epoch=1, id=2004, producers={"barracks"}},
    mace={epoch=2, id=3011, producers={"barracks"}},
}
local roster, queues, accepted, memory, reject
function U.class_tech(_, class) return tech[class] end
function U.cost() return {food=30, iron=30} end
function U.ledger_cost() return U.cost() end
function P.can_afford(_, _, _, n) return n < 44 end

-- Like the engine, return a snapshot. Changing a producer's actual
-- queue does not update any unit record Lua already holds.
ai = {get = dofile("tools/classic_ai/unit_columns.lua")}
function ai.units(filter)
    if filter.type == "barracks" or filter.type == T.C.dock or filter.category == "building" then return roster end
    return {}
end
function ai.unit(id)
    local list = queues[id]
    return {id=id, built=true, producing=list[1], queue=#list, queued={table.unpack(list, 2)}}
end
function ai.train(id, class, n)
    assert(n == 1)
    if reject == class then return "refused", "busy", 0 end
    accepted[#accepted + 1] = id
    local list = queues[id]
    list[#list + 1] = tech[class].id
    return "ok", nil, 1
end

local function start(ids)
    R.begin_step(view)
    roster, queues, accepted, reject = ids, {}, {}, nil
    memory = {t={epoch_count=ERA.space + 1, personality={demand_split=true}}}
    for _, id in ipairs(ids) do queues[id] = {} end
end

-- Both buildings are free on the playtest map at 77:09.257. The
-- second order can start immediately at the second Barracks.
start({33555325, 33554451})
P.request_unit(view, memory, "spear", 1)
P.request_unit(view, memory, "mace", 1)
P.train_units(view, memory)
assert(table.concat(accepted, ",") == "33554451,33555325", "second order missed the idle Barracks")
assert(R.unit(33555325).producing == 3011 and R.unit(33554451).producing == 2024)
assert(U.in_production(view, "mace") and U.in_production(view, "spear"))

-- Same pattern with five Barracks, a large unaffordable request
-- and two subsequent batches. Keep the original one-unit fallback.
start({5, 4, 3, 2, 1})
P.request_unit(view, memory, "spear", 44)
P.request_unit(view, memory, "samson", 7)
P.request_unit(view, memory, "mace", 14)
P.train_units(view, memory)
assert(#accepted == 22 and memory.um.waiting.spear == 43)
assert(table.concat(accepted, ",", 1, 8) == "1,2,3,4,5,1,2,3")
for id = 1, 5 do
    assert(#queues[id] == (id <= 2 and 5 or 4))
    assert(R.unit(id).queue == #queues[id])
end

-- A refusal leaves the order pending and the producer available.
start({2, 1})
reject = "spear"
P.request_unit(view, memory, "spear", 1)
P.request_unit(view, memory, "mace", 1)
P.train_units(view, memory)
assert(#accepted == 1 and accepted[1] == 1)
assert(memory.um.waiting.spear == 1 and not U.in_production(view, "spear"))

-- Without another producer the second order must still be visible
-- to callers checking the queue in this same update.
start({1})
P.request_unit(view, memory, "spear", 1)
P.request_unit(view, memory, "mace", 1)
P.train_units(view, memory)
assert(U.in_production(view, "mace") and R.unit(1).queue == 2)

-- The economy checks the dock just after the production pass. On
-- 504 p2 one new boat was in training when the opening checked
-- whether to fill the rest of the opening fleet.
view.epoch, view.era, view.boats = 1, ERA.stone, 1
local boat = T.fishing_boat_class(view.era)
tech[boat] = {epoch=1, id=2000, producers={T.C.dock}}
start({33554504})
memory.spears = {}
P.request_unit(view, memory, boat, 1)
P.train_units(view, memory)
local function coast() return 2 end
P.opening_boats(view, memory, coast)
assert(#accepted == 1 and U.in_production(view, boat))
assert(not U.is_requested(memory, boat), "already training a boat at this dock")

-- Once it is out, one shoal can take two more of the first four.
view.time, view.boats = view.time + 40000, 2
queues[33554504] = {}
R.begin_step(view)
P.opening_boats(view, memory, coast)
assert(memory.um.waiting[boat] == 2)

for _, n in ipairs({8, 10, 12}) do
    view.time, view.boats = view.time + 40000, n
    start({33554504})
    memory.spears = {}
    P.opening_boats(view, memory, function() return 8 end)
    assert((U.state(memory).waiting[boat] or 0) == math.min(3, 12 - n))
    assert(P.first_boats(view, boat) == (n < 12))
end
print("Classic same-step production queue checks passed")
