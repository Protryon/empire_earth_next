-- Use the normal reserve, production and receipt checks for an attacked
-- town that is trying to advance. No free units or forced producer slots.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local function find(parent, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return value end
    end
end
local relief = find(P.train_units, "relief")
local troop, archer = "inf04_phalanx", "arch03_simple_bowman"
local memory, view, um, order, paid, trained, busy, people, share, used, legal
local goal = {food=1000, iron=500, gold=500}
local class = {speed=5, attack=11, category="soldier", domain="land", epoch=3}
ai = {}
function ai.used() return used, 1000 end
function ai.class() return class end
function R.class_of() return class end
function P.reserve_share() return share, goal end
function U.workers() return people end
function U.cost(name)
    if name == C.citizen then return {food=50} end
    if name == archer then return {food=20, wood=40} end
    assert(name == troop)
    return {food=30,iron=50}
end
U.ledger_cost = U.cost
function U.military_in_production_now(_, domain) assert(domain=="land"); return paid end
function U.class_tech(_, name) return {id=name==troop and 4029 or 3018, producible=true} end
function U.producers(_, name)
    if name == troop then return {{id=11, queue=busy}} end
    return {{id=12,queue=0}}
end
function U.retired() return false end
function ai.techs(q) return {{id=q.id, producible=legal, affordable=true}} end
function ai.train(id, name, n)
    assert(n==1 and trained==nil)
    assert(id==11 and name==troop and busy==0 or id==12 and name==archer)
    trained = name
    return "ok","none",1
end
local function reset()
    view = {epoch=3, era=ERA.bronze, army_count=16, threat_strength=250, army_strength=150,
        stock={food=1000,wood=200,stone=0,iron=500,gold=100},
        income={food=180,wood=100,stone=0,iron=100,gold=100},
        receipts={}, costs={}, time=90000, boats=0}
    memory = {me=1, t={personality={demand_split=true},epoch_count=15,cheats={}},
        civ={advancing=true}, dispatch={time=view.time, alert=view.time+1}}
    R.begin_step(view)
    um = U.state(memory)
    order = {class=troop, n=2}
    um.req[4][1], um.waiting[troop] = order, 2
    paid,trained,busy,people,share,used,legal = 0,nil,0,80,1000,300,true
end
local function check(expected)
    local ok = relief(view,memory,um)
    assert((not not ok)==(expected~=nil) and trained==expected)
    local left = expected==troop and 1 or 2
    assert(order.n==left and um.waiting[troop]==left)
    assert(view.receipts.emergency==(expected and 1 or nil))
end

-- Enough time for both food and iron before the limiting gold.
reset()
assert(P.reserve_deadline(view,goal)==240)
check(troop)
reset(); paid=7; used=720; people=12; check(troop)
reset(); paid=8; check(nil)
reset(); view.army_count=24; check(nil)
reset(); view.threat_strength=150; check(nil)
reset(); memory.dispatch.alert=view.time; check(nil)
reset(); memory.civ.advancing=false; check(nil)
reset(); memory.t.island=true; check(nil)
-- Game nine. Yellow's Middle Age guard collapsed while reserving the
-- Renaissance price. All the metal was available for a first defender.
local function landing()
    reset()
    memory.spears, memory.t.island = {}, true
    view.epoch, view.era, view.army_count = 5, ERA.middle, 3
    view.stock = {food=7859,wood=13325,stone=94,gold=1328,iron=1395}
    goal = {food=4356,gold=2178,iron=2178}
    view.income.gold, view.income.iron = 0, 0
end
local previous = goal
landing(); check(troop)
landing(); paid = 9; check(nil)
landing(); busy = 1; check(nil)
landing(); view.stock.iron = 20; check(nil)
landing(); memory.dispatch.alert = nil; check(nil)
landing(); view.threat_strength = 0; check(nil)
landing(); memory.t.planets = true; check(nil)
landing(); memory.t.deathmatch = true; check(nil)
goal = previous
reset(); used=721; check(nil)
reset(); people=11; check(nil)
reset(); view.era=ERA.industrial; check(troop)
reset(); view.era=ERA.atomic_ww1; check(nil)
reset(); share=750; check(nil)
reset(); legal=false; check(nil)
reset(); busy=1; check(nil)
-- Try an idle archery range, with one minute of slack.
reset(); busy=1; view.costs={{type=archer,military=true}}; check(archer)
assert(R.state(memory).needs.wood==40)
reset(); busy=1; view.stock.gold=410; view.income.food=35
view.costs={{type=archer,military=true}}; check(nil)
-- A larger guard may only spend money it can restore before the
-- bottleneck. A stronger enemy at home can justify up to twelve,
-- including recruits that have already been paid for.
reset(); view.income.iron=0; check(nil)
reset(); view.income.iron=0; view.army_count=5; check(troop)
reset(); view.income.iron=0; view.army_count=5; paid=1; check(troop)
reset(); view.income.iron=0; view.army_count=9; paid=2; check(troop)
reset(); view.income.iron=0; view.army_count=9; paid=3; check(nil)
reset(); view.income.iron=0; view.army_count=12; check(nil)
reset(); view.income.iron=0; view.army_count=9; memory.dispatch.alert=nil; check(nil)
reset(); view.income.iron=0; view.army_count=9; view.threat_strength=view.army_strength; check(nil)
reset(); view.income.iron=0; view.army_count=9; view.stock.food=129; check(nil)
reset(); view.income.iron=0; view.army_count=9; view.line_cost={iron=500}; check(nil)
reset(); view.income.iron=0; view.army_count=9; busy=1; check(nil)
reset(); view.army_count=5; view.stock.food=129; check(nil)
reset(); view.army_count=5; view.line_cost={iron=500}; check(nil)
print("Classic defense during age funding checks passed")
