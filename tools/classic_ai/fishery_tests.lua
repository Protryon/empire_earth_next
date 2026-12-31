-- Exercise the purchase with the ordinary balance, epoch and queue checks.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local function purchase()
    for i = 1, math.huge do
        local k, v = debug.getupvalue(P.train_units, i)
        assert(k, "missing fishery purchase")
        if k == "first_raft" then return v end
    end
end
local pay = purchase()
local name = "s02_stone_frigate_war_raft"
local view, memory, price, waiting, ship, available, dock, train, count, stock
ai = {
    stock=function() return stock end,
    class=function(class) assert(class == name) return {cost=price} end,
    epoch=function(id) assert(id == 2) return {cost={iron=150}} end,
    units=function(q)
        assert(q.category == "ship")
        if ship then return {46} end
        return {}
    end,
    train=function(id, class, n)
        assert(id == 42 and class == name and n == 1)
        if not train then return "refused", "producer", 0 end
        count = count + 1
        stock = {food=stock.food, wood=stock.wood-price.wood, stone=stock.stone, gold=stock.gold,
            iron=stock.iron-price.iron}
        return "ok", "none", 1
    end,
}
U.workers = function() return 60 end
U.class_tech = function(_, class)
    assert(class == name)
    return {id=2001,epoch=1,producible=available,obsolete=false}
end
U.producers = function(_, class, built)
    assert(class == name and built)
    return dock and {dock} or {}
end
local function reset()
    count, train, available, ship = 0, true, true, false
    dock = {id=42, queue=0, queued={}}
    stock = {food=400,wood=175,iron=190,gold=25,stone=0}
    price = {wood=125,iron=125}
    view = {time=1000, epoch=1, era=ERA.stone, boats=4, army_count=8, threat_strength=0,
        income={wood=45,iron=25}, stock=stock, receipts={refused=0}}
    memory = {t={epoch_count=15,personality={demand_split=true},cheats={}},spears={},
        dispatch={time=1000}}
    local um = U.state(memory)
    waiting = {class=name, n=1, purpose="scout"}
    um.req[2][1], um.waiting[name] = waiting, 1
    R.begin_step(view)
end

-- A scout request is satisfied by the same training receipt.
reset()
assert(pay(view, memory, 1))
assert(count == 1 and view.receipts.fishery == 1 and waiting.n == 0 and memory.um.waiting[name] == 0)
assert(view.stock.wood == 50 and view.stock.iron == 65)
stock.wood, stock.iron = 500, 500
assert(not pay(view, memory, 1) and count == 1)
reset()
memory.um.req[2], memory.um.waiting = {}, {}
price.iron = 95
assert(pay(view, memory, 1) and view.stock.iron == 95 and memory.um.waiting[name] == 0)

-- A refusal does not consume either record or the priority.
reset()
train = false
assert(not pay(view, memory, 1) and count == 0 and not memory.spears.paid_raft)
assert(waiting.n == 1 and memory.um.waiting[name] == 1 and view.receipts.refused == 1)
train = true
assert(pay(view, memory, 1) and count == 1)

for _, skip in ipairs({
    function() view.era = ERA.copper end,
    function() view.boats = 3 end,
    function() view.army_count = 7 end,
    function() view.threat_strength = 1 end,
    function() memory.dispatch.alert = 1001 end,
    function() memory.t.island = true end,
    function() memory.t.deathmatch = true end,
    function() memory.t.planets = true end,
    function() ship = true end,
    function() available = false end,
    function() dock = nil end,
    function() dock.queue = 3 end,
    function() dock.producing = 2001 end,
    function() dock.queued = {2000,2001} end,
    function() memory.rs = {pending=2} end,
    function() view.irrigation_cost = {wood=100} end,
}) do
    reset()
    skip()
    assert(not pay(view, memory, 1))
    assert(not view.coast_price and count == 0 and waiting.n == 1)
end
reset()
assert(not pay(view, memory, 0) and not view.coast_price and count == 0)

-- Only protect the shortfall while income can cover it in four minutes.
reset()
stock.iron = 24
assert(not pay(view, memory, 1) and not view.coast_price)
stock.iron = 25
assert(not pay(view, memory, 1) and view.coast_price == price)
local ok, why = P.can_afford(view, memory, {wood=51}, 1, "building")
assert(not ok and why == "raft")
assert(P.can_afford(view, memory, {wood=50}, 1, "building"))
assert(P.can_afford(view, memory, {food=300}, 1, "soldier"))
assert(P.can_afford(view, memory, {wood=175}, 1, nil, true))
reset()
stock.iron, memory.rs = 25, {pending=2}
assert(not pay(view, memory, 1) and not view.coast_price)
reset()
stock.iron, view.income.iron = 25, 0
assert(not pay(view, memory, 1) and not view.coast_price)
print("Classic fishery purchase checks passed")
