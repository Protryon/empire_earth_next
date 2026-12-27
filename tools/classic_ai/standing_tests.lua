-- Exercise the priority purchase inside the real production pass.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local C = require("classic_lua.tune").C
local U = dofile(arg[1] or "data/ai/classic_lua/units.lua")
package.loaded["classic_lua.units"] = U
local P = require("classic_lua.purchasing")
local pike, rider, gun = "inf04_phalanx", "cav04_bronze_spear_cavalry", "gun_siege04_catapult"
local grenadier = "inf09_grenadier"
local v, m, stock, living, paid, workers, tech, producers, charges, orders, log, accept
local say = print
print = function(line) log[#log+1] = line end
local prices = {[pike]={food=30, iron=30}, [rider]={food=60, gold=60},
    [gun]={wood=150,gold=150}, [grenadier]={food=40,iron=40}, [C.citizen]={food=50}}
ai = {
    keys=function() return {gun} end,
    units=function() return {} end, get=function() return {} end,
    stock=function() return stock end,
    techs=function(q)
        for _, t in pairs(tech) do if t.id==q.id then return {t} end end
        return {}
    end,
    train=function(id, name, n)
        assert(n==1 and id==tech[name].id and producers[name].queue==0)
        if not accept then return "busy" end
        orders[#orders+1] = name
        producers[name].queue, producers[name].producing = 1, id
        return "ok"
    end,
}
R.touch = function() end
P.add_costs = function(_,cost,n) assert(n==1) charges[#charges+1]=cost end
function U.workers() return workers end
function U.class_tech(_,name) return tech[name] end
function U.producers(_,name) return {producers[name]} end
function U.cost(name) return assert(prices[name]) end
U.ledger_cost = U.cost
function U.count(name) return living[name] or 0 end
function U.military_in_production_now() return paid end
function P.can_afford() return false end  -- ordinary requests are saving for the epoch

local function reset()
    m = {t={personality={demand_split=true},epoch_count=15}}
    stock = {food=2000,wood=2000,iron=2000,gold=2000,stone=0}
    v = {era=ERA.bronze,epoch=3,population_cap=540,population=154,army_count=20,
         time=11000,stock=stock,income={food=400,iron=300,gold=300,wood=300}}
    workers, paid, accept = 90, 0, true
    living, charges, orders, log, tech, producers = {}, {}, {}, {}, {}, {}
    for id,name in ipairs({pike,rider,gun,grenadier}) do
        tech[name] = {id=id,producible=true,affordable=true}
        producers[name] = {id=id,queue=0,built=true}
    end
    return U.state(m)
end
local function step()
    P.train_units(v,m)
    return #orders
end
reset()
assert(step()==1 and orders[1]==pike and charges[1]==prices[pike])
assert(log[1]:find("want=24 army=20 field=20 target=36 cap=540 requested=0"))
assert(step()==1, "a second pass cannot buy another unit at the same time")
reset()
v.population_cap, v.population, v.army_count = 80, 53, 14
assert(step()==1 and log[1]:find("want=8 army=14 field=14 target=20"))
reset()
v.income.iron, v.army_count = 15, 0
assert(step()==1 and log[1]:find("want=3 "), "the infantry share is bounded by six income windows")
reset()
living[pike], v.army_count = 23,23
producers[pike].queue, producers[pike].queued, paid = 1,{tech[pike].id},1
assert(step()==1 and orders[1]==rider, "paid line troops count toward their class")
reset()
living[pike], living[rider], v.army_count = 24,8,32
assert(step()==1 and orders[1]==gun)
reset()
v.army_count=11
producers[pike],producers[rider] = nil,nil
assert(step()==0, "no priority gun purchase without a screen")

for _,change in ipairs({
    function() v.era=ERA.copper end, function() v.era=ERA.atomic_ww1 end,
    function() m.t.deathmatch=true end, function() m.t.island=true end,
    function() m.t.planets=true end, function() m.t.personality.demand_split=false end,
    function() workers=11 end, function() v.population=v.population_cap-2 end,
    function() paid=16 end, function() stock.food=99 end,
    function() v.income={} end, function() accept=false end,
    function() for _,t in pairs(tech) do t.affordable=false end end,
    function() for _,t in pairs(tech) do t.obsolete=true end end,
    function() for _,t in pairs(producers) do t.queue=1 end end,
}) do
    reset()
    change()
    assert(step()==0 and #charges==0)
end

local u = reset()
u.req[4][1], u.waiting[pike] = {class=pike,n=1},1
accept=false
assert(step()==0 and #u.req[4]==1 and u.waiting[pike]==1 and #charges==0)
v.time,accept = 16000,true
assert(step()==1 and #u.req[4]==0 and u.waiting[pike]==0 and #charges==0 and log[1]:find("requested=1"))

-- Yellow's Industrial income, room and army during its WWI saving gap.
-- Supply an idle barracks and a pending advance to isolate the spending decision.
reset()
m.civ,m.rs = {advancing=true},{pending=9}
v.era,v.epoch,v.population_cap,v.population,v.army_count = ERA.industrial,8,360,237,24
v.time,workers=10050641,158
v.income={food=745,wood=195,stone=19,gold=120,iron=235}
stock={food=3023,wood=220,stone=3480,gold=553,iron=435}
v.stock=stock
assert(step()==1 and orders[1]==grenadier and log[1]:find("want=35 "))
say("Classic standing army checks passed")
