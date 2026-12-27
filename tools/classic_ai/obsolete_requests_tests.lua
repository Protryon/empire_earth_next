-- Pass a prepared overlay directory containing classic_lua or use the installed AI.
package.path = (arg[1] and arg[1] .. "/?.lua;" or "") .. "data/ai/?.lua;" .. package.path
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local P = require("classic_lua.purchasing")
local ERA = require("lib.era")
local view = {time = 8000, epoch = 2, era = ERA.copper, population = 50, population_cap = 500, boats = 0}
local memory, tech, paid, remaining
local ledger = {old = {wood = 50, iron = 25}, current = {iron = 30}, hut = {wood = 120}}
function U.ledger_cost(class) return assert(ledger[class]) end
function U.cost() return {iron = 5} end
function P.can_afford() return true end
function U.class_tech(_, class) return tech[class] end

ai = {
    get = dofile("tools/classic_ai/unit_columns.lua"),
    keys = function(t) assert(not next(t)) return {} end,
    units = function(f) return (f.type == "yard" or f.category == "building") and {7} or {} end,
    unit = function(id) return {id = id, built = true, queue = paid, producing = paid > 0 and 4000 or nil} end,
    train = function(id, class, n)
        assert(id == 7 and n == 1)
        if remaining == 0 then return "refused" end
        remaining = remaining - 1
        paid = paid + 1
        return "ok"
    end
}
local function setup()
    memory = {t = {personality = {}, epoch_count = ERA.space + 1}}
    tech = {
        old = {id = 4000, producers = {"yard"}, epoch = 1, obsolete_epoch = 2},
        current = {id = 4001, producers = {"yard"}, epoch = 2, obsolete_epoch = 3},
        hut = {id = 4002, epoch = 1, obsolete_epoch = 2},
    }
    paid, remaining = 0, 0
    R.begin_step(view)
end

-- Pre-advance pruning has to leave the next epoch's requests in place.
setup()
P.request_unit(view, memory, "old", 4)
P.request_unit(view, memory, "current", 2)
P.request_building(view, memory, "hut", true)
P.request_building(view, memory, "hut", true)
local needs = memory.rm.needs
assert(needs.wood == 440 and needs.iron == 160)
assert(P.cancel_units(memory, "old", 1) == 1 and needs.wood == 390)
for _ = 1, 2 do
    P.drop_units(view, memory, 3)
    P.drop_buildings(view, memory, 3)
    assert(#memory.bm.q[2] == 0 and not U.is_requested(memory, "old"))
    assert(memory.um.waiting.old == 0 and memory.um.waiting.current == 2)
    assert(needs.wood == 0 and needs.iron == 60)
    assert(P.cancel_units(memory, "old", 8) == 0)
end

-- A partial start followed by an upgrade keeps the paid portion in
-- the income ledger. Costs are the listed costs, not today's price.
setup()
remaining = 2
P.request_unit(view, memory, "old", 5)
P.train_units(view, memory)
assert(paid == 2 and memory.um.waiting.old == 3 and memory.rm.needs.wood == 250)
tech.old.obsolete = true
P.request_building(view, memory, "hut", true)
tech.hut.obsolete = true
P.train_units(view, memory)
P.construct(view, memory)
assert(paid == 2 and #memory.bm.q[2] == 0 and memory.um.waiting.old == 0)
assert(memory.rm.needs.wood == 100 and memory.rm.needs.iron == 50)
assert(P.cancel_units(memory, "old", 1) == 0)

-- An old save can name a unit no longer in the technology tree.
setup()
P.request_unit(view, memory, "old", 2)
tech.old = nil
P.train_units(view, memory)
assert(not U.is_requested(memory, "old") and memory.um.waiting.old == 0 and memory.rm.needs.wood == 0)

-- Several builders can report the same blocked foundation. Reopening
-- the job costs one building, and only after deletion succeeded.
local calls, result, site
function ai.units(filter) return filter.category == "citizen" and {3, 4} or {} end
function ai.get()
    return {target = {20, 20}, stalled = {true, true}}
end
function ai.unit(id)
    assert(id == 20)
    return site
end
function ai.delete(ids)
    assert(#ids == 1 and ids[1] == 20)
    calls = calls + 1
    return result
end
for _, accepted in ipairs({false, true}) do
    setup()
    site = {type = "hut", x = 20, y = 25}
    calls, result = 0, accepted and "ok" or "refused"
    tech.hut.producible = false
    P.construct(view, memory)
    assert(calls == 1 and #memory.bm.q[2] == (accepted and 1 or 0))
    assert(R.state(memory).needs.wood == (accepted and 120 or 0))
    assert((memory.bm.stalls ~= nil) == accepted)
    P.drop_buildings(view, memory, 3)
    assert(memory.rm.needs.wood == 0)
end

-- An abandoned storage order must go back to the patch search.
setup()
site = {type = require("classic_lua.tune").C.town_center, x = 22, y = 26}
calls, result = 0, "ok"
P.construct(view, memory)
assert(calls == 1 and R.state(memory).needs.wood == 0)
for _, queue in ipairs(memory.bm.q) do assert(#queue == 0) end
print("Classic obsolete production requests passed")
