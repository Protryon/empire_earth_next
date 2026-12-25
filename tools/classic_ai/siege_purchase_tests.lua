-- Exercise Classic's siege purchase. Pass a pilot module to check the same rules there.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local U = dofile(arg and arg[1] or "data/ai/classic_lua/units.lua")
local CAT, TREB = "gun_siege04_catapult", "gun_siege06_trebuchet"
local v, m, factory, costs, stock, known, available, own, workers
local share, goal, tech, accept, calls, made, spend, logs
local say = print
print = function(line) logs[#logs+1] = line end
ai = {
    stock=function() return stock end,
    memory=function(query) assert(query.buildings) return known end,
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1]=k end
        table.sort(keys)
        return keys
    end,
    units=function(q)
        if q.type == C.siege_factory then return factory and {factory.id} or {} end
        if q.type and q.type == own then return {15} end
        return {}
    end,
    get=function() return {} end,
    techs=function(q)
        for _, t in pairs(tech) do
            if t.id == q.id then return {{id=t.id, producible=t.producible, affordable=available}} end
        end
        return {}
    end,
    train=function(id, class, count)
        assert(id==factory.id and count==1)
        calls=calls+1
        if not accept then return "busy" end
        made[#made+1]=class
        factory.queue, factory.producing = 1, tech[class].id
        return "ok"
    end,
}
R.touch = function(id) assert(id==factory.id) end
function U.workers() return workers end
function U.cost() return costs end
function U.reserve_share() return share, goal end
function U.can_afford() return spend end
function U.class_tech(_, class) return tech[class] end
function U.producers() return factory and {factory} or {} end
local function start()
    calls, made, logs = 0, {}, {}
    accept, available, spend, own, share, goal, workers = true, true, true, nil, 0, nil, 20
    factory={id=100, queue=0}
    tech={[CAT]={id=4028, epoch=3, makes=CAT, producible=true}}
    costs={wood=150, gold=150}
    stock={food=1000, gold=800, iron=900, stone=200, wood=500}
    known={{id=9, x=10, y=5, type="b_wall_bronze"}}
    v={era=ERA.bronze, epoch=3, time=300000, population=55, population_cap=100, army_count=32,
       income={food=250, wood=150, stone=0, gold=150, iron=100}, stock=stock}
    m={t={personality={demand_split=true}, epoch_count=ERA.space+1}}
    return U.state(m)
end
local function update()
    U.update(v,m)
end
local function save_for_age()
    share, goal, spend = 1000, {food=2000, iron=800, gold=800}, false
    m.rs={pending=4}
end
local function waiting()
    local u=U.state(m)
    u.req[4][1]={class=CAT, n=2}
    u.waiting[CAT]=2
end

-- Keep normal hiring and recovery ahead of the purchase.
for _, change in ipairs({
    function() v.era=ERA.copper end, function() v.army_count=31 end,
    function() m.t.personality.demand_split=false end, function() v.time=301050 end,
    function() v.population_cap=57 end, function() workers=11 end,
    function() m.t.deathmatch=true end, function() m.t.island=true end, function() m.t.planets=true end,
    function() known={} end, function() known[1].type="b_guard_tower_bronze" end,
    function() factory=nil end, function() factory.queue=1 end, function() own=CAT end,
    function() factory.producing=4028 end, function() factory.queued={4028} end,
    function() tech[CAT].obsolete=true end, function() tech[CAT].producible=false end,
    function() available=false end, function() stock.wood=149 end, function() spend=false end,
    function() save_for_age() m.rs=nil end, function() save_for_age() goal.food=1500 end,
    function() save_for_age() share=900 end, function() save_for_age() v.income.gold=149 end,
    function() save_for_age() m.um.gun_age=4 end
}) do
    start()
    change()
    update()
    assert(calls==0 and not m.um.gun_next and not next(logs))
end

local state=start()
update()
assert(#made==1 and made[1]==CAT and state.gun_next==600000)
assert(not state.gun_age and #logs==1 and logs[1]:find("fort.battery") and logs[1]:find("pending=0 req=0"))
factory.queue, factory.producing=0, nil
v.time=585000
update()
assert(calls==1)
v.time=600000
known[1].type="b_gate_bronze"
tech[TREB]={id=6029, epoch=5, makes=TREB, producible=true}
v.epoch=5
update()
assert(#made==2 and made[2]==TREB)

-- Keep the older weapon in service even after the factory can make a newer one.
state=start()
v.epoch=5
tech[TREB]={id=6029, epoch=5, makes=TREB, producible=true}
tech[CAT].obsolete=true
own=CAT
update()
assert(calls==0 and not state.gun_next)

-- The advance becomes distant just beyond two windows. A payment can
-- consume exactly one window of the newly reserved gold.
state=start()
save_for_age()
goal.food=1501
workers=12
v.population_cap=58
v.time=301049
update()
assert(calls==1 and made[1]==CAT and state.gun_age==4)

-- Once the priority allowance is used up, the older wall response
-- still works. Rejected orders leave the queue and advance untouched.
state=start()
state.prepay_epoch, state.prepaid = v.epoch, 2
save_for_age()
waiting()
accept=false
update()
assert(calls==1 and #made==0 and not state.gun_age and not state.gun_next)
assert(state.req[4][1].n==2 and state.waiting[CAT]==2 and not next(logs))
accept=true
update()
assert(calls==2 and #made==1 and state.gun_age==4 and state.gun_next==600000)
assert(state.req[4][1].n==1 and state.waiting[CAT]==1 and logs[1]:find("pending=4 req=1"))
factory.queue, factory.producing=0, nil
v.time=600000
update()
assert(calls==2)
m.rs.pending=5
update()
assert(calls==3 and #state.req[4]==0 and state.waiting[CAT]==0)
-- Before the army is large enough for a discretionary wall purchase,
-- let a requested battery compete for funding, even during an advance.
local function battery()
    state = start()
    v.army_count, known = 12, {}
    save_for_age()
    waiting()
end
for _, change in ipairs({
    function() v.era=ERA.copper end, function() v.era=ERA.renaissance end, function() v.army_count=11 end,
    function() workers=11 end, function() v.population_cap=57 end, function() costs.food=1 end,
    function() m.t.deathmatch=true end, function() m.t.planets=true end, function() m.t.island=true end,
    function() available=false end, function() factory=nil end, function() factory.queue=1 end,
    function() factory.producing=4028 end, function() factory.queued={4028} end,
    function() state.prepay_at=v.time+1 end, function() tech[CAT].producible=false end
}) do
    battery()
    change()
    update()
    assert(calls==0 and not state.prepaid and state.waiting[CAT]==2)
end
battery()
accept=false
update()
assert(calls==1 and not state.prepaid and not state.prepay_at and not state.gun_next)
assert(state.req[4][1].n==2 and state.waiting[CAT]==2)
accept=true
update()
assert(calls==2 and state.prepaid==1 and state.waiting[CAT]==1 and state.req[4][1].n==1)
assert(state.prepay_epoch==3 and state.gun_next==480000 and logs[1]:find("fort.prepaid"))
factory.queue, factory.producing, own=0,nil,CAT
v.time=339999
update()
assert(calls==2)
v.time=340000
update()
assert(calls==3 and state.prepaid==2 and state.waiting[CAT]==0 and #state.req[4]==0)
factory.queue, factory.producing, own=0,nil,nil
waiting()
v.time=400000
update()
assert(calls==3 and state.waiting[CAT]==2, "losses must not reset the allowance")
v.epoch, v.era=4,ERA.dark
update()
assert(calls==4 and state.waiting[CAT]==1 and state.prepaid==1 and state.prepay_epoch==4)
say("Classic siege purchases and advance checks passed")
