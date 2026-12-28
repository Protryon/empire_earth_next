-- Exercise purchases beyond the normal headcount through the shared queue.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local P = require("classic_lua.purchasing")
local gun, old = "gun_siege06_trebuchet", "gun_siege04_catapult"
local view, memory, seen, paid, factory, stock, trained, living, reserve, reject, charged, notes
local output = print
print = function(s) notes[#notes+1] = s end
local tech = {[gun]={id=601,producible=true,affordable=true}, [old]={id=402,obsolete=true}}
local price = {gold=120,wood=120}
ai = {
    keys = function(guns) assert(guns[gun] and guns[old]); return {old,gun} end,
    units = function(q) return living[q.type] or {} end,
    get = function() return {} end,
    memory = function(q)
        assert(q.buildings)
        if q.player and q.player ~= 2 then return {} end
        return seen
    end,
    stock = function() return stock end,
    techs = function(q) assert(q.id == tech[gun].id); return {tech[gun]} end,
    train = function(id, name, n)
        assert(id == 18 and name == gun and n == 1)
        if reject then return "busy" end
        trained = trained + n
        factory.producing, factory.queue = tech[gun].id, 1
        return "ok", nil, n
    end,
}
R.touch = function() end
U.class_tech = function(_, name) return tech[name] end
U.cost = function(name) return name == C.citizen and {food=50} or price end
U.ledger_cost = U.cost
U.count = function(name) return #(living[name] or {}) end
U.workers = function() return 70 end
U.producers = function() return {factory} end
U.military_in_production_now = function(_, domain) assert(domain=="land"); return paid end
P.can_afford = function(_, _, cost, n, name)
    assert(cost == price and n == 1 and name == gun)
    return not reserve
end
P.add_costs = function(_, cost, n) assert(cost == price); charged = charged + n end

local function reset()
    memory = {t={personality={demand_split=true},epoch_count=15}}
    stock = {food=800,gold=800,wood=800,iron=800,stone=100}
    view = {era=ERA.middle,epoch=5,army_count=44,threat_strength=0,time=12000,stock=stock,
            population=160,population_cap=540,income={gold=240,wood=240},receipts={refused=0}}
    seen, factory = {{type="b_guard_tower_04"}}, {id=18,queue=0}
    trained, paid, living, reserve, reject, charged, notes = 0, 0, {}, false, false, 0, {}
    return U.state(memory)
end
local function step()
    P.train_units(view, memory)
    view.time = view.time + 5000
    return trained
end

reset()
assert(R.known_fortification(2) and not R.known_fortification(3))
assert(step()==1 and charged==1 and view.receipts.standing==1)
assert(notes[1]:find("gun.extra") and notes[1]:find("have=0 want=2"))
assert(step()==1, "a gun is training")
factory.queue, factory.producing, living[gun] = 0, nil, {1}
assert(step()==2 and charged==2)
factory.queue, factory.producing, living[gun] = 0, nil, {1,2}
assert(step()==2, "a full force needs at most a pair")

reset()
view.army_count, paid, seen[1].type = 41, 3, "b_wall_04"
living[old] = {4}
assert(step()==1 and notes[1]:find("have=1 want=2"), "one older gun and three paid troops")

reset()
seen[1].type, view.income.gold = "b_gate_04", 20
assert(step()==1 and notes[1]:find("want=1"), "only one gun fits six minutes of gold")

for _, change in ipairs({
    function() living[old], living[gun] = {4},{5} end,
    function() living[old], factory.queued = {4}, {tech[old].id} end,
    function() factory.queued = {tech[gun].id} end,
    function() seen[1].type = "b_house_04" end,
    function() view.threat_strength = 1 end,
    function() view.army_count, paid = 31,13 end,
    function() reserve = true end,
    function() view.income.gold = 19 end,
    function() stock.food = 99 end,
    function() view.population = view.population_cap-2 end,
    function() factory.queue = 1 end,
    function() reject = true end,
}) do
    reset()
    change()
    assert(step()==0 and charged==0 and #notes==0)
end

local um = reset()
um.waiting[gun], um.req[6][1] = 1, {class=gun,n=1}
assert(step()==1 and um.waiting[gun]==0 and #um.req[6]==0 and charged==0)
assert(notes[2]:find("requested=1"), "one receipt consumes one outstanding request")
-- A funded standing army with no siege can set aside one metal for
-- five seconds. Check the actual request buckets and training receipts.
local rival = "arch04_chariot_archer"
local side_price, paid_side, missing
local pay_gun, quote = ai.train, U.cost
tech[rival] = {id=604,producible=true,affordable=true}
U.cost = function(name)
    if name == rival then return side_price end
    return quote(name)
end
P.can_afford = function(_, _, cost, n, name)
    if name == gun and missing then return false, missing end
    return true
end
ai.train = function(id, name, n)
    if name == rival then
        paid_side = paid_side + n
        return "ok", nil, n
    end
    return pay_gun(id, name, n)
end

local function compete(metal, purpose)
    local state = reset()
    paid_side, missing, side_price = 0, metal, {[metal]=30,wood=25}
    price.gold, price.iron = nil, nil
    price[metal], stock[metal], view.income[metal] = 120, 60, 60
    view.deferred = {}
    local q = {class=rival,n=1,purpose=purpose}
    state.waiting[rival], state.req[6][1] = 1, q
    return state, q
end
for _, metal in ipairs({"gold", "iron"}) do
    for _, purpose in ipairs({"routine","raid"}) do
        local state, q = compete(metal, purpose)
        P.train_units(view, memory)
        assert(paid_side==0 and trained==0 and state.waiting[rival]==1)
        assert(view.deferred[q].why=="battery_"..metal)
        view.time = view.time + 1000
        P.train_units(view, memory)
        assert(paid_side==0, "hold until the next standing review")
        view.time, missing, stock[metal] = view.time + 4000, nil, 180
        P.train_units(view, memory)
        assert(trained==1 and paid_side==1 and state.waiting[rival]==0 and not state.first_gun)
    end
    for _, purpose in ipairs({"defense","siege"}) do
        compete(metal, purpose)
        step()
        assert(paid_side==1)
    end
end
for _, change in ipairs({
    function() side_price = {food=20,iron=30} end,
    function() view.income.gold = 59 end,
    function() stock.wood = 119 end,
    function() living[old] = {4} end,
    function() factory.queue = 1 end,
    function() view.threat_strength = 1 end,
    function() memory.dispatch = {alert=13000,time=12000} end,
    function() missing = "epoch" end,
}) do
    compete("gold", "raid")
    change()
    step()
    assert(paid_side==1)
end
for _, change in ipairs({
    function() memory.dispatch = {alert=20000,time=13000} end,
    function() view.threat_strength = 3 end,
    function() factory.producing = tech[gun].id end,
    function() view.epoch = 6 end,
    function() view.time = 17000; factory.queue = 1 end,
}) do
    compete("gold", "routine")
    P.train_units(view, memory)
    assert(paid_side==0)
    view.time = view.time + 1000
    change()
    P.train_units(view, memory)
    assert(paid_side==1, "drop the hold if the situation changes")
end
-- Both earlier ages have a working Catapult producer and the same
-- shortage. They should still pay for the waiting raid unit.
gun, old = old, gun
tech[gun].producible, tech[gun].obsolete = true, false
for _, era in ipairs({ERA.bronze, ERA.dark}) do
    local state, q = compete("gold", "raid")
    state.req[6][1], state.req[era+1][1] = nil, q
    view.era, view.epoch = era, era
    step()
    assert(paid_side==1 and not state.first_gun and not view.deferred[q], "no new hold before Middle")
end
output("Classic full army artillery checks passed")
