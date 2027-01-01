-- Real land queue accounting and role choices, including previous epochs.
package.path = "data/ai/?.lua;" .. package.path
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local P = require("classic_lua.purchasing")
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local pike, horse, gun = "inf06_pikeman", "cav06_knight", "gun_siege06_trebuchet"
local older = "gun_siege04_catapult"
local classes = {}
local function add(name, family, range, category, domain)
    classes[name] = {family=family, range=range, category=category or "soldier", attack=20, domain=domain or "land"}
end
add(gun,31,800)
add(older,31,700)
add("spear",40,60)
add(pike,40,60)
add("ram",30,70)
add("musket",12,500)
add("ballista",39,600)
add(horse,41,60)
add("lancer",15,60)
add("carabineer",19,400)
add("archer",14,500)
add("citizen",1,0,"citizen")
add("trireme",9,500,"ship","sea")
R.class_of = function(name) return assert(classes[name],name) end
local codes = {"citizen","trireme",horse,pike,older,"lancer","ram"}
local tree = {byId={}}
for id, name in ipairs(codes) do tree.byId[id]={makes=name} end
U.tree = function() return tree end
ai = {
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1]=k end
        table.sort(keys)
        return keys
    end,
    units=function(q) assert(q.category=="building" and q.built); return {11,12} end,
    get=function()
        return {producing={3,5}, queued={{4,4,3},{2,1,6,7}}}
    end,
}
local paid = {}
assert(U.military_in_production_now({},"land",paid)==7)
assert(paid[horse]==2 and paid.lancer==1 and paid[older]==1 and paid[pike]==2 and paid.ram==1)
assert(not paid.citizen and not paid.trireme)
assert(U.military_in_production_now({})==8)

local function check(army, queue, goals, expected, totals)
    local order, have = P.replacement_order(army,queue,goals)
    assert(table.concat(order)==expected,table.concat(order))
    assert(table.concat(have,",")==totals,table.concat(have,","))
end
local screen = {{type="spear",count=12},{type="musket",count=2},{type="ballista",count=7},
                {type="ram",count=4},{type="archer",count=5},{type="carabineer",count=4}}
check(screen,paid,{32,8,4},"321","16,3,1")
check(screen,{}, {32,8,4},"231","14,0,0")
check(screen,{[older]=1,[gun]=2}, {32,8,4},"213","14,0,3")
check({{type="spear",count=11}}, {}, {32,8,4},"123","11,0,0")
check(screen,{[horse]=4,[older]=2}, {28,8,4},"123","14,4,2")
check(screen,{}, {28,0,4},"312","14,0,0")
check(screen,{}, {0,0,0},"123","14,0,0")

-- Old and paid foot archers cover the bow role. Mounted archers
-- do not count. After the switch to guns the foot line reunites.
local bow, longbow = "arch05_composite_bow", "arch06_long_bow"
add(bow,29,600)
add(longbow,29,600)
local troops = {{type="spear",count=16},{type=bow,count=2},{type="archer",count=6}}
local queued = {[longbow]=1, [older]=2, [horse]=2}
check(troops, queued, {16,8,4,8}, "2431", "16,2,2,3")
check(troops, queued, {24,8,4}, "231", "19,2,2")

-- Give all three classes an idle factory. With a screen in place,
-- the older cavalry and missing artillery should change the order.
local function buy(alert, pressure, unavailable, range)
    local stock={food=800,gold=800,wood=800,iron=800,stone=800}
    local m={t={personality={demand_split=true},epoch_count=15},dispatch=alert and {time=12000,alert=60000} or nil}
    local v={era=ERA.middle,epoch=5,army_count=22,population=145,population_cap=540,time=12000,
             income=stock,stock=stock,threat_strength=pressure,receipts={refused=0},
             soldiers={{type="spear",count=16},{type="lancer",count=6}}}
    local tech, producers, order = {}, {}
    local names = {pike, horse, gun}
    if range then
        names[4], names[5] = bow, longbow
        if range == "flaming" or range == "composite" or range == "simple" then
            names[4] = (range == "simple" and "arch03_simple_bowman" or bow).."_flaming"
            names[5] = range == "flaming" and longbow.."_flaming" or nil
        elseif range == "gun" then
            v.era, v.epoch = ERA.renaissance, 6
            names[1] = "inf07_arquebus"
        elseif range == "opening" then
            v.army_count = 7
            v.soldiers = {{type="spear", count=7}}
        end
    end
    for id,name in ipairs(names) do
        tech[name]={id=id,producible=true,affordable=true}
        producers[name]={id=id,queue=0}
    end
    if unavailable then producers[gun].queue=1 end
    if range == "busy" then producers[longbow].queue = 1 end
    if range == "older" then tech[longbow].obsolete = true end
    U.military_in_production_now=function() return 0 end
    U.workers=function() return 70 end
    U.producers=function(_,name) return {producers[name]} end
    U.class_tech=function(_,name) return tech[name] end
    U.cost=function(name) return name==C.citizen and {food=50} or {gold=80} end
    U.ledger_cost=U.cost
    U.count=function() return 0 end
    P.add_costs=function() end
    R.touch=function() end
    ai.stock=function() return stock end
    ai.units=function() return {} end
    ai.techs=function(q) return {{producible=true,affordable=true,id=q.id}} end
    ai.train=function(_,name,n)
        assert(not order and n==1)
        order=name
        return "ok", nil, 1
    end
    P.train_units(v,m)
    assert(v.receipts.standing==1)
    return order
end
assert(buy(false,0)==gun)
assert(buy(false,0,true)==pike, "do not stall on a busy artillery workshop")
assert(buy(false,1)==pike)
assert(buy(true,0)==pike)
assert(buy(false,1,false,"ready")==longbow)
assert(buy(false,1,false,"flaming")==longbow.."_flaming")
assert(buy(false,1,false,"composite")==bow.."_flaming")
assert(buy(false,1,false,"simple")=="arch03_simple_bowman_flaming")
assert(buy(false,1,false,"older")==bow)
assert(buy(false,1,false,"busy")==pike)
assert(buy(false,1,false,"opening")==pike)
assert(buy(false,1,false,"gun")=="inf07_arquebus")
print("Classic line replacement checks passed")
