-- Exercise Classic's siege purchase. Pass a pilot module to check the same rules there.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local U = dofile(arg and arg[1] or "data/ai/classic_lua/units.lua")
package.loaded["classic_lua.units"] = U
local P = require("classic_lua.purchasing")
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
function P.reserve_share() return share, goal end
function P.can_afford() return spend end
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
    P.train_units(v,m)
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
    function() m.t.island=true m.spears={} m.t.deathmatch=true end,
    function() m.t.island=true m.spears={} m.t.planets=true end,
    function() available=false end, function() factory=nil end, function() factory.queue=1 end,
    function() factory.producing=4028 end, function() factory.queued={4028} end,
    function() state.prepay_at=v.time+1 end, function() tech[CAT].producible=false end
}) do
    battery()
    change()
    update()
    assert(calls==0 and not state.prepaid and state.waiting[CAT]==2)
end
-- A requested land battery may use the same paid slot on a Standard
-- island. Do not count a refused train order or adopt mainland jobs.
battery()
m.t.island, m.spears = true, {}
assert(U.island_opening(m) and not U.hire_for_jobs(m))
accept=false
update()
assert(calls==1 and not state.prepaid and state.waiting[CAT]==2)
accept=true
update()
assert(calls==2 and state.prepaid==1 and state.waiting[CAT]==1 and state.req[4][1].n==1)
assert(logs[1]:find("fort.prepaid"))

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
-- A second formed column may need guns while the first pair is still in the field.
local units, get = ai.units, ai.get
local live, g, roster
function ai.units(q)
    if q.type ~= CAT then return units(q) end
    local ids = {}
    for i=1,math.min(q.limit or live, live) do ids[i]=100+i end
    return ids
end
function ai.get(ids, fields)
    if ids ~= g.units then return get(ids, fields) end
    assert(table.concat(fields, " ")=="id player type inside")
    return roster
end
local function column()
    battery()
    live, v.army_count, m.me = 2, 32, 1
    state.prepay_epoch, state.prepaid = v.epoch, 2
    g = {id=5, role="army", phase="wait", mission=2, deadline=600000,
        slots={{asked=true, c=CAT}, {asked=true, c=CAT}}, units={}}
    m.army = {groups={[5]=g}}
    roster = {id={}, player={}, type={}, inside={}}
    for i=1,8 do
        g.units[i], roster.id[i], roster.player[i], roster.type[i] = i, i, m.me, "spear"
    end
end
for _, change in ipairs({
    function() live=1 end, function() live=4 end, function() v.army_count=31 end,
    function() m.army=nil end, function() g.role="guard" end, function() g.phase="go" end,
    function() g.mission=1 end, function() g.air=true end, function() g.sea=true end,
    function() g.spaceship=true end, function() g.units[8]=nil end, function() g.slots=nil end,
    function() g.slots={{c=CAT}} end, function() g.slots={{asked=true,c=TREB}} end,
    function() roster.id[8]=nil end, function() roster.id[8]=roster.id[1] end,
    function() roster.player[1]=2 end, function() roster.inside[1]=88 end,
    function() roster.type[3]=TREB end, function() state.prepaid=4 end,
    function() factory.queued={4028} end, function() workers=11 end,
    function() v.population_cap=57 end, function() costs.food=1 end,
}) do
    column()
    change()
    update()
    assert(calls==0 and not g.gun_collect_until and state.waiting[CAT]==2)
end
column()
accept=false
update()
assert(calls==1 and state.prepaid==2 and not g.gun_collect_until and state.waiting[CAT]==2)
accept=true
update()
assert(calls==2 and made[1]==CAT and state.prepaid==3 and g.gun_collect_until==360000)
assert(logs[1]:find("fort.next id=5 n=8 name="..CAT.." have=2 paid=3"))
assert(state.req[4][1].n==1 and state.waiting[CAT]==1)
v.time=340000
update()
assert(calls==2 and state.prepaid==3 and g.gun_collect_until==360000)
factory.queue, factory.producing, live=0,nil,3
update()
assert(calls==3 and made[2]==CAT and state.prepaid==4 and g.gun_collect_until==400000)
assert(#state.req[4]==0 and state.waiting[CAT]==0)
column()
-- An escort of eight can fund two more open siege requests for
-- the same attack. Existing guns do not count as escorts.
g.units[9], roster.id[9], roster.player[9], roster.type[9]=101,101,1,CAT
g.units[10], roster.id[10], roster.player[10], roster.type[10]=102,102,1,CAT
m.dispatch={time=v.time,alert=v.time+10000}
update()
assert(calls==0 and state.prepaid==2)
m.dispatch.alert = v.time
accept = false
update()
assert(calls==1 and state.prepaid==2 and state.waiting[CAT]==2 and not g.gun_collect_until)
accept = true
update()
assert(calls==2 and state.prepaid==3 and state.waiting[CAT]==1 and made[1]==CAT)
assert(logs[1]:find("n=8 name="..CAT.." have=2 paid=3 in_group=2") and logs[2]:find("fort.prepaid"))
factory.queue, factory.producing, live, v.time = 0, nil, 3, 340000
g.units[11], roster.id[11], roster.player[11], roster.type[11]=103,103,1,CAT
update()
assert(calls==3 and state.prepaid==4 and state.waiting[CAT]==0 and #state.req[4]==0)
assert(logs[3]:find("have=3 paid=4 in_group=3") and logs[4]:find("fort.prepaid"))

-- On a single factory the order of paid guns matters. A promoted
-- ordinary job keeps its original ledger and the siege reason.
local T = require("classic_lua.tune")
local fast, long = T.bombard_partner[ERA.imperial], T.BOMBARD
-- A later army can use the same factory but has a narrower claim
-- on the age reserve. Only a group ready to march can make it.
local budget, reason = P.can_afford
local function assembled()
    column()
    live, v.epoch, v.era, v.threat_strength = 0, 6, ERA.renaissance, 0
    state.req[4], state.waiting[CAT] = {}, nil
    state.req[7][1], state.waiting[fast] = {class=fast,n=2,purpose="siege"}, 2
    tech[fast] = {id=7000,epoch=6,makes=fast,producible=true}
    g.slots={{c=fast,asked=true}}
    for i=9,12 do
        g.units[i],roster.id[i],roster.player[i],roster.type[i]=i,i,m.me,"foot"
    end
    costs,reason = {wood=170,iron=170},"reserve_iron"
    function P.can_afford() return false, reason end
end
for _, change in ipairs({
    function() v.era=ERA.atomic_ww1 end, function() v.army_count=31 end,
    function() v.threat_strength=1 end, function() m.dispatch={time=v.time,alert=v.time+10000} end,
    function() roster.inside[12]=41 end, function() roster.id[12]=roster.id[1] end,
    function() roster.type[1]=TREB end, function() live=4 end, function() g.slots[1].asked=false end,
    function() g.units[13],roster.id[13],roster.player[13],roster.type[13]=13,13,1,TREB end,
    function() state.prepay_epoch,state.prepaid=v.epoch,2 end, function() reason="line" end,
    function() reason="iron" end, function() reason="granary" end, function() factory.queue=1 end,
}) do
    assembled()
    change()
    update()
    assert(calls==0 and not g.gun_collect_until and state.waiting[fast]==2)
end
assembled()
accept=false
update()
assert(calls==1 and not g.gun_collect_until and state.waiting[fast]==2)
accept=true
update()
assert(calls==2 and made[1]==fast and state.prepaid==1 and g.gun_collect_until==360000)
assert(logs[1]:find("fort.next id=5 n=12 name="..fast.." have=0 paid=1"))
assert(state.waiting[fast]==1 and state.req[7][1].n==1)
P.can_afford=budget
local function mix(room)
    local u = start()
    v.epoch, v.era, v.population_cap = 7, ERA.imperial, v.population + room
    v.threat_strength = 0
    m.t.personality.demand_split = false
    tech[fast] = {id=7000, epoch=6, makes=fast, producible=true}
    tech[long] = {id=8033, epoch=7, makes=long, producible=true}
    u.req[7][1] = {class=fast, n=3}
    u.req[8][1] = {class=long, n=2, purpose="siege"}
    u.waiting[fast], u.waiting[long] = 3, 2
    v.coverage = {[fast]={siege=3}}
    v.receipts = {refused=0}
    return u
end
state=mix(4)
update()
assert(table.concat(made) == fast..long..fast..long)
assert(state.waiting[fast]==1 and state.waiting[long]==0 and v.receipts.siege==4)
assert(#state.req[8]==0 and state.req[7][1].n==1 and not state.req[7][1].purpose)
state=mix(5)
spend=false
update()
assert(calls==0 and state.waiting[fast]==3 and state.waiting[long]==2)
state=mix(5)
accept=false
update()
assert(#made==0 and state.waiting[fast]==3 and state.waiting[long]==2)
local a, b, c = {order={class=fast}, n=2}, {order={class=long}, n=1}, {order={class=CAT}, n=2}
local jobs = {a, c, b}
assert(P.battery_queue(ERA.imperial, jobs)==jobs)
jobs = {c, b, a}
assert(P.battery_queue(ERA.bronze, jobs)==jobs)
local paid = P.battery_queue(ERA.imperial, jobs)
assert(#paid==4 and paid[1]==c and paid[2].order==a.order and paid[3].order==b.order)
assert(paid[4].order==a.order and a.n==2 and b.n==1)

-- Protect one gun from smaller iron payments only while the next
-- minute's deliveries cover the missing iron and the factory can work.
local cannon = "gun_siege07_basilisk_cannon"
local function reserve_gun()
    start()
    v.epoch, v.era, v.threat_strength = 6, ERA.renaissance, 0
    tech[cannon] = {id=7001, epoch=6, makes=cannon, producible=true}
    costs, stock.iron = {wood=120, iron=150}, 50
    return {{order={class=cannon, n=1}, n=1}}
end
local order = reserve_gun()
assert(P.battery_iron(v, m, order, 3, workers)==cannon)
assert(not P.battery_iron(v, m, {}, 3, workers))
assert(not P.battery_iron(v, m, order, 2, workers))
assert(not P.battery_iron(v, m, order, 3, 11))
for _, change in ipairs({
    function() v.era=ERA.middle end, function() v.era=ERA.atomic_ww1 end,
    function() stock.wood=119 end, function() stock.iron=150 end, function() v.income.iron=99 end,
    function() v.army_count=23 end, function() v.threat_strength=1 end,
    function() m.dispatch={time=v.time, alert=v.time+1000} end,
    function() m.t.deathmatch=true end, function() tech[cannon].obsolete=true end,
    function() tech[cannon].producible=false end, function() factory=nil end,
    function() factory.queue=1 end, function() order[1].order.n=0 end,
}) do
    order=reserve_gun()
    change()
    assert(not P.battery_iron(v, m, order, 3, workers))
end

-- With one opening, a shared request for artillery used to take the
-- last slot ahead of the routine infantry needed during a home alarm.
local foot = "inf08_musketeer"
local scans, visible, wall, enemy = 0, {}, nil, nil
ai.get = get
function ai.units(q)
    if q.category == "building" and q.near then
        assert(q.built and q.near[1]==17 and q.near[2]==14 and q.near[3]==9)
        return wall and {42} or {}
    end
    return units(q)
end
function R.unit(id)
    if id == 41 then return enemy end
    if id == 42 then return wall end
    error("unexpected unit")
end
function ai.seen(q)
    assert(q.enemy and q.armed and q.near[1]==10 and q.near[2]==12)
    local found = false
    for _, name in ipairs(q.type) do if name == CAT then found = true end end
    assert(found)
    scans = scans+1
    return visible
end
local function alarm(room)
    scans = 0
    state = mix(room)
    v.town_x, v.town_y = 10, 12
    tech[foot] = {id=8094, epoch=7, makes=foot, producible=true}
    state.req[8][2] = {class=foot, n=1}
    state.waiting[foot] = 1
    m.dispatch = {time=v.time, alert=v.time+24000}
end
alarm(1)
update()
assert(scans==1 and #made==1 and made[1]==foot and state.waiting[foot]==0)
assert(state.waiting[fast]==3 and state.waiting[long]==2)
v.time = v.time+24000
v.population_cap = v.population+2
-- The next planning pass refreshes the dispatch clock and shared orders.
m.dispatch.time = v.time
v.coverage = {[fast]={siege=3}}
update()
assert(scans==1 and made[2]==fast and made[3]==long)
assert(v.receipts.siege==2 and state.waiting[fast]==2 and state.waiting[long]==1)

-- Plenty of room. The three covered requests still count as siege.
alarm(6)
update()
assert(table.concat(made) == foot..fast..long..fast..long..fast)
assert(scans==1 and v.receipts.siege==5 and v.coverage[fast].siege==0)
assert(state.waiting[fast]==0 and state.waiting[long]==0 and state.waiting[foot]==0)
alarm(1)
m.dispatch.alert = v.time
v.threat_strength = 15
update()
assert(made[1]==fast and scans==0, "a distant threat alone is not a home alert")

-- A visible gun in range of a finished gate or wall can demand
-- counterfire. A nearby tower or a carried gun cannot.
visible, enemy = {41}, {x=17, y=14, range=800, type=CAT}
for _, name in ipairs({"b_guard_tower_bronze", "b_wall_bronze", "b_gate_bronze"}) do
    alarm(1)
    wall = {type=name}
    update()
    assert(scans==1 and made[1]==(name=="b_guard_tower_bronze" and foot or fast))
end
alarm(1)
enemy.inside = 7
update()
assert(made[1]==foot)
visible, wall, enemy = {}, nil, nil

-- The strategy pass pauses the attack before training. An ordinary
-- Basilisk can still be filling a real defense slot during an alarm.
function U.ledger_cost() return costs end
local siege = require("lib.tactics").SIEGE
for _, room in ipairs({1, 4}) do
    alarm(room)
    local post = {mission=1, slots={{c=fast}, {c=fast}}}
    local push = {mission=2, slots={{c=long}, {c=long}}}
    P.reconcile(v, m, {post, push}, siege, true)
    assert(v.paused==2 and v.coverage[fast].defense==2)
    assert(state.waiting[long]==0 and state.waiting[fast]==3)
    update()
    assert(scans==1 and #made==room and made[1]==foot)
    assert(state.waiting[fast]==4-room and state.waiting[foot]==0)
    if room == 4 then
        assert(v.receipts.defense==2 and v.receipts.ordinary==2)
    end
end
alarm(1)
local defense = {mission=1, slots={{c=foot}, {c=fast}}}
P.reconcile(v, m, {defense}, siege, true)
update()
assert(made[1]==foot and v.receipts.defense==1)

-- The factory may still use an affordable advance after other orders.
battery()
v.town_x, v.town_y = 10, 12
m.dispatch = {time=v.time, alert=v.time+24000}
update()
assert(calls==1 and state.prepaid==1 and state.waiting[CAT]==1)

say("Classic siege purchases and advance checks passed")
