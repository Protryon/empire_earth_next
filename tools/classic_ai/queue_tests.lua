-- Run from the repository root. Optional argument selects an earlier units.lua.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(arg[1] or (root .. "units.lua"))

local view = {time=4629257, epoch=2, population=100, population_cap=500, boats=0}
local tech = {
    spear={epoch=1, id=2024, producers={"barracks"}},
    samson={epoch=1, id=2004, producers={"barracks"}},
    mace={epoch=2, id=3011, producers={"barracks"}},
}
local roster, queues, accepted, memory, reject
function U.class_tech(_, class) return tech[class] end
function U.cost() return {food=30, iron=30} end
function U.ledger_cost() return U.cost() end
function U.can_afford(_, _, _, n) return n < 44 end

-- Like the engine, return a snapshot. Changing a producer's actual
-- queue does not update any unit record Lua already holds.
ai = {}
function ai.units(filter)
    if filter.type == "barracks" or filter.category == "building" then return roster end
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
    roster, queues, accepted, memory, reject = ids, {}, {}, {}, nil
    for _, id in ipairs(ids) do queues[id] = {} end
end

-- Both buildings are free on the playtest map at 77:09.257. The
-- second order can start immediately at the second Barracks.
start({33555325, 33554451})
U.request(view, memory, "spear", 1)
U.request(view, memory, "mace", 1)
U.update(view, memory)
assert(table.concat(accepted, ",") == "33554451,33555325", "second order missed the idle Barracks")
assert(R.unit(33555325).producing == 3011 and R.unit(33554451).producing == 2024)
assert(U.in_production(view, "mace") and U.in_production(view, "spear"))

-- Same pattern with five Barracks, a large unaffordable request
-- and two subsequent batches. Keep the original one-unit fallback.
start({5, 4, 3, 2, 1})
U.request(view, memory, "spear", 44)
U.request(view, memory, "samson", 7)
U.request(view, memory, "mace", 14)
U.update(view, memory)
assert(#accepted == 22 and memory.um.waiting.spear == 43)
assert(table.concat(accepted, ",", 1, 8) == "1,2,3,4,5,1,2,3")
for id = 1, 5 do
    assert(#queues[id] == (id <= 2 and 5 or 4))
    assert(R.unit(id).queue == #queues[id])
end

-- A refusal leaves the order pending and the producer available.
start({2, 1})
reject = "spear"
U.request(view, memory, "spear", 1)
U.request(view, memory, "mace", 1)
U.update(view, memory)
assert(#accepted == 1 and accepted[1] == 1)
assert(memory.um.waiting.spear == 1 and not U.in_production(view, "spear"))

-- Without another producer the second order must still be visible
-- to callers checking the queue in this same update.
start({1})
U.request(view, memory, "spear", 1)
U.request(view, memory, "mace", 1)
U.update(view, memory)
assert(U.in_production(view, "mace") and R.unit(1).queue == 2)
print("Classic same-step production queue checks passed")
