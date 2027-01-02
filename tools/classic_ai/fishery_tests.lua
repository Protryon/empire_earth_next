-- Exercise the purchase with the ordinary balance, epoch and queue checks.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local function closure(fn, name)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(fn, i)
        assert(k, "missing " .. name)
        if k == name then return v end
    end
end
local pay = closure(P.train_units, "first_raft")
local name = "s02_stone_frigate_war_raft"
local view, memory, price, waiting, ship, available, dock, train, count, stock
ai = {
    stock=function() return stock end,
    class=function(class) assert(class == name) return {cost=price, data_cost={wood=125,iron=125}} end,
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
local needs = R.state(memory).needs
needs.iron, needs.wood = 125, 125
assert(pay(view, memory, 1))
assert(needs.iron == 125 and needs.wood == 125)
assert(count == 1 and view.receipts.fishery == 1 and waiting.n == 0 and memory.um.waiting[name] == 0)
assert(view.stock.wood == 50 and view.stock.iron == 65)
stock.wood, stock.iron = 500, 500
assert(not pay(view, memory, 1) and count == 1)
reset()
memory.um.req[2], memory.um.waiting = {}, {}
price.iron = 95
needs = R.state(memory).needs
train = false
assert(not pay(view, memory, 1) and needs.iron == 0 and needs.wood == 0)
train = true
assert(pay(view, memory, 1) and view.stock.iron == 95 and memory.um.waiting[name] == 0)
assert(needs.iron == 125 and needs.wood == 125)
assert(not pay(view, memory, 1) and needs.iron == 125 and needs.wood == 125)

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
-- 64022. An enemy raft can raid the fishing boats while the land
-- army is rebuilding. Keep the normal price and the one-ship limit.
do
    local units, seen, unit, can_hurt, tile = ai.units, ai.seen, ai.unit, ai.can_hurt, ai.tile
    local visible, hit, water, nearby = true, true, 4, true
    function ai.units(q)
        if q.category ~= "boat" then return units(q) end
        assert(q.near[1]==71 and q.near[2]==16 and q.near[3]==12)
        return nearby and {100} or {}
    end
    function ai.seen(q)
        assert(q.armed and q.enemy and q.category=="ship")
        return visible and {99} or {}
    end
    function ai.unit(id)
        if id==99 then return {x=71,y=16,type="warship"} end
        if id==100 then return {x=65,y=13,type="boat"} end
    end
    function ai.can_hurt(a, b) return a=="warship" and b=="boat" and hit end
    function ai.tile(x) return {sea=x==71 and 4 or water} end
    reset()
    view.army_count, view.threat_strength, memory.dispatch.alert = 1, 800, 2000
    visible=false
    assert(not pay(view,memory,1))
    visible, nearby=true,false
    assert(not pay(view,memory,1))
    nearby, hit=true,false
    assert(not pay(view,memory,1))
    hit, water=true,7
    assert(not pay(view,memory,1))
    water=4
    stock.wood=55
    assert(not pay(view,memory,1) and view.coast_price and count==0)
    local civ = memory.civ
    memory.civ, view.coast_price = {advancing=true}, nil
    assert(not pay(view,memory,1) and not view.coast_price and count==0)
    stock.wood=175
    view.coast_price=nil
    assert(pay(view,memory,1) and count==1 and stock.wood==50 and stock.iron==65)
    memory.civ=civ
    assert(not pay(view,memory,1) and waiting.n==0)
    ai.units, ai.seen, ai.unit, ai.can_hurt, ai.tile = units, seen, unit, can_hurt, tile
end

-- The regular producer path handles payments and waiting counts.
-- Warships can still launch at either dock.
local start = closure(closure(pay, "pay_priority_unit"), "start_production")
local T = require("classic_lua.tune")
local danger, paid, probes = {}, {}, 0
ai.seen = function(q)
    assert(q.enemy and q.armed and q.category == "ship" and q.limit == 1)
    assert(q.near[2] == 12 and q.near[3] == 14)
    probes = probes + 1
    return danger[q.near[1]] and {230} or {}
end
U.producers = function()
    return {{id=47, x=81, y=12, queue=1}, {id=42, x=8, y=12, queue=0}}
end
ai.train = function(id, class, n)
    assert(n == 1)
    paid[#paid+1] = id
    return "ok", "none", 1
end
for _, era in ipairs({ERA.stone, ERA.copper, ERA.bronze}) do
    reset()
    view.era = era
    local boat = T.boat(view)
    local order, um = {class=boat, n=4}, U.state(memory)
    um.waiting[boat] = 4
    danger, paid, probes = {[8]=true, [81]=true}, {}, 0
    assert(start(view, memory, order, 1, false) == 1 and paid[1] == 42)
    assert(um.waiting[boat] == 3 and view.receipts.ordinary == 1)
    assert(start(view, memory, waiting, 1, true) == 1 and paid[2] == 42 and probes == 2)
    danger[81] = nil
    assert(start(view, memory, order, 1, true) == 0)
    assert(um.waiting[boat] == 3 and view.receipts.ordinary == 1)
    assert(start(view, memory, order, 2, false) == 2 and paid[3] == 47 and paid[4] == 47)
    assert(um.waiting[boat] == 1 and view.receipts.ordinary == 3)
    danger[8] = nil
    assert(start(view, memory, order, 1, true) == 1 and paid[5] == 42)
    assert(um.waiting[boat] == 0 and view.receipts.ordinary == 4)
end
for _, case in ipairs({"deathmatch", "later", "other"}) do
    reset()
    if case == "deathmatch" then memory.t.deathmatch = true
    elseif case == "later" then view.era = ERA.dark
    else memory.spears = nil end
    danger, paid, probes = {[8]=true, [81]=true}, {}, 0
    assert(start(view, memory, {class=T.boat(view)}, 1, false) == 1)
    assert(probes == 0 and paid[1] == 42)
end
reset()
danger, paid, probes = {[8]=true}, {}, 0
U.producers = function() return {{id=42, x=8, y=12, queue=0}} end
assert(start(view, memory, {class=T.boat(view)}, 1, false) == 1)
assert(paid[1] == 42 and probes == 0)
-- The total can stay the same when the risk changes shores.
local plan = {}
local docks = {{id=47, x=81, y=12}, {id=42, x=8, y=12}}
local saved, records = print, {}
print = function(msg) records[#records+1] = msg end
assert(P.fishing_docks(view, plan, docks)[1].id == 47)
assert(P.fishing_docks(view, plan, docks)[1].id == 47 and #records == 1)
danger = {[81]=true}
assert(P.fishing_docks(view, plan, docks)[1].id == 42 and #records == 2)
assert(records[2]:find("first=47 ") and records[2]:find("alternative=42"))
docks[3] = {id=93, x=41, y=12}
assert(#P.fishing_docks(view, plan, docks) == 2 and #records == 3)
danger = {}
assert(#P.fishing_docks(view, plan, docks) == 3 and #records == 4)
assert(records[4]:find("blocked=0 "))
print = saved
-- A ship order must still have a job when the dock is available.
-- A temporary shortage keeps the unpaid order for the next pass.
reset()
memory.t.island, view.era, view.boats = true, ERA.dark, 2
local jobs = {}
local hull, book = T.boat(view), U.state(memory)
book.waiting[hull] = 3
local request = {class=hull, n=3}
R.fishing_job = function(player, dock, class, scout)
    assert(player == memory and class == hull and scout == (view.boats < 2))
    return jobs[dock.id]
end
danger, paid, probes = {}, {}, 0
assert(start(view, memory, request, 1, false) == 0)
assert(book.waiting[hull] == 3 and #paid == 0)
U.producers = function()
    return {{id=47, x=81, y=12, queue=1}, {id=42, x=8, y=12, queue=0}}
end
jobs[47] = true
assert(start(view, memory, request, 1, true) == 0)
assert(start(view, memory, request, 1, false) == 1 and paid[1] == 47)
assert(book.waiting[hull] == 2 and not memory.spears.fishery_closed)
jobs, view.boats = {}, 1
assert(start(view, memory, request, 1, true) == 0 and book.waiting[hull] == 2)
jobs[42] = true
assert(start(view, memory, request, 1, true) == 1 and paid[2] == 42)
jobs = {}
view.boats, memory.t.island = 2, false
assert(start(view, memory, request, 1, true) == 1 and paid[3] == 42)
print("Classic fishery purchase checks passed")
