-- A paid land order can use spare metal, leaving one actual order for a space dock.
package.path = "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local B = require("classic_lua.build")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local P = require("classic_lua.purchasing")

local corvette, capital = "sp15_space_corvette", "sp15_capital_ship"
local fleet, stock, built, paid, output, view, memory
local prices = {infantry={gold=60}, [corvette]={gold=200, iron=200},
                [capital]={gold=500, iron=500}, [C.space_carrier]={gold=200, iron=200}}
ai = {units=function() return {} end, get=function() return {} end, stock=function() return stock end}
function ai.train(_, name, count)
    assert(count == 1)
    for k, amount in pairs(prices[name]) do
        assert(stock[k] >= amount)
        stock[k] = stock[k] - amount
    end
    output[#output+1] = name
    return "ok", "none", count
end
function U.workers() return 25 end
function U.production(_, name) return name == paid and 1 or 0 end
function U.count(name) return (name == fleet or name == C.space_dock and built) and 1 or 0 end
function U.cost(name) return assert(prices[name], name) end
function U.class_tech() return {epoch=14} end
function U.producers(_, name)
    if name == "infantry" or built then return {{id=9, queue=0}} end
    return {}
end
function R.touch() end

local function reset(name)
    fleet, built, paid, output = nil, false, nil, {}
    stock = {food=1000, wood=500, stone=0, gold=260, iron=200}
    memory = {t={epoch_count=15, space=true, deathmatch=true, personality={}, cheats={}}}
    view = {era=ERA.space, epoch=14, time=5000, population=25, population_cap=150,
            stock=stock, receipts={}, deferred={}, army_count=0, threat_strength=0}
    local um = U.state(memory)
    um.req[15] = {{class="infantry", n=4, purpose="defense"}}
    um.waiting.infantry = 4
    if name then
        um.req[15][2] = {class=name, n=1}
        um.waiting[name] = 1
    end
    B.state(memory).q[15] = {{class=C.space_dock}}
end
local function step()
    view.time = view.time + 1026
    P.train_units(view, memory)
end

reset(corvette)
step()
assert(#output == 1 and stock.gold == 200, "one spare land recruit")
local ok, reason = P.can_afford(view, memory, {iron=1}, 1, "tank")
assert(not ok and reason == "first_ship")
assert(P.can_afford(view, memory, {wood=500}, 1, C.space_dock))
step()
assert(#output == 1 and U.state(memory).waiting[corvette] == 1)
built = true
step()
assert(output[2] == corvette and stock.gold == 0 and stock.iron == 0)
assert(U.state(memory).waiting[corvette] == 0 and U.state(memory).waiting.infantry == 3)

for _, name in ipairs({C.space_carrier, capital}) do
    reset(name)
    stock.gold, stock.iron = prices[name].gold, prices[name].iron
    built = true
    step()
    assert(#output == 1 and output[1] == name, "use the actual requested class and price")
end
for _, change in ipairs({
    function() memory.t.space = false end,
    function() memory.t.deathmatch = false end,
    function() view.era = ERA.industrial end,
    function() B.state(memory).q[15] = {} end,
    function() fleet = C.space_carrier end,
    function() paid = capital end,
}) do
    reset(corvette)
    change()
    step()
    assert(#output == 4 and stock.gold == 20, "no reserve here")
end
reset()
step()
assert(#output == 4, "a queued dock alone is insufficient")
-- One fighter, even for a ten-slot group. Keep its price through the
-- switch from a paid carrier to a live one. Release it on payment.
local fighter = "sp15_space_fighter"
prices[fighter] = {gold=175, iron=175}
reset(C.space_carrier)
local um = U.state(memory)
um.waiting[fighter] = 10
stock.gold, stock.iron = 435, 375
step()
assert(#output == 1 and stock.gold == 375, "save for the pair with no dock yet")
assert(view.hull_price.gold == 375 and view.hull_price.iron == 375)
assert(prices[C.space_carrier].gold == 200 and prices[fighter].gold == 175)
built = true
step()
assert(output[2] == C.space_carrier and stock.gold == 175 and stock.iron == 175)
paid = C.space_carrier
step()
assert(#output == 2 and view.hull_price.gold == 175)
paid, fleet = nil, C.space_carrier
um.req[15][#um.req[15]+1] = {class=fighter, n=10}
step()
assert(#output == 3 and output[3] == fighter and um.waiting[fighter] == 9)
paid, stock.gold = fighter, 180
step()
assert(view.hull_price == nil and #output == 6 and stock.gold == 0)
reset(C.space_carrier)
U.state(memory).waiting[fighter] = 10
fleet = capital
step()
assert(#output == 4 and view.hull_price == nil, "a live combat ship is sufficient")
reset()
U.state(memory).waiting[fighter] = 10
step()
assert(#output == 4 and view.hull_price == nil, "no carrier and none requested")
-- Standard starts must be near the requested price before they
-- hold metal back from a land order. A dock in the queue is not ready.
local ready, outdated, queue
-- Obsolete requests release the catalog price from the needs ledger.
function ai.class(name) return {cost=prices[name]} end
function U.class_tech(_, name)
    return {epoch=14, producible=name ~= corvette or ready, obsolete=name == corvette and outdated}
end
function U.producers(_, name)
    if name == "infantry" then return {{id=1, queue=0}} end
    if built then return {{id=9, queue=queue}} end
    return {}
end
local function standard()
    reset(corvette)
    memory.t.deathmatch = false
    built, ready, outdated, queue = true, true, false, 0
    stock.iron = 110
    view.income = {iron=30}
end
standard()
step()
assert(view.hull_price == prices[corvette] and #output == 1 and stock.gold == 200)
stock.iron = 200
step()
assert(output[2] == corvette and stock.gold == 0 and stock.iron == 0)
step()
assert(not view.hull_price)

for _, change in ipairs({
    function() built = false end,
    function() ready = false end,
    function() outdated = true end,
    function() queue = 1 end,
    function() view.income.iron = 0 end,
    function() view.income.iron = 29 end,
    function() memory.dispatch = {time=view.time, alert=view.time+10000} end,
}) do
    standard()
    change()
    step()
    assert(not view.hull_price and #output == 4, "do not lock gold without a near-term ship")
end

standard()
view.population = view.population_cap
step()
assert(not view.hull_price and #output == 0)

standard()
step()
memory.dispatch = {time=view.time, alert=view.time+4000}
step()
assert(not view.hull_price and #output == 4, "a new home alarm releases a live reserve")
print("space purchases ok")
